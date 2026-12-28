//! Sankasi OS menu bar. The top bar of the desktop shows the focused app's menu, so the app draws no menu row of
//! its own. This backend lowers the platform-free [`MenuBar`] to the app-menu file of the Sankasi protocol
//! (BL2965) and turns the commands the top bar sends back into the driver's [`Event`]s, like the macOS backend
//! in `mac.rs` does for AppKit.
//!
//! - model: `$XDG_RUNTIME_DIR/sankasi/app-menus/<app-id>.json`, rewritten (temp file and rename) when its content
//!   changes: `{"version":2,"app":..,"menu":[{"title":..,"items":[{"label","command","shortcut","enabled","checked",
//!   "radio","submenu":[..]} | {"separator":true}]}]}`;
//! - commands: the FIFO `$XDG_RUNTIME_DIR/sankasi/app-commands/<app-id>`, one id per line. A thread holds it open
//!   (read and write, so it never sees end of file) and wakes egui for each line.
//! - the app id is the one the app gives (`sankasi-pdf`): the app id of its window and the name of its `.desktop` file.
//!
//! [`install`] returns `None` when this is not a Sankasi session (`XDG_CURRENT_DESKTOP` does not name sankasi, no
//! `XDG_RUNTIME_DIR`): the app then keeps its in-window menu row.

use std::collections::HashMap;
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};

use craft_keymap::{Chord, CommandRef, Key, Mods};
use craft_ui::runtime::windows::{WindowAction, WindowHost};
use serde_json::{Value, json};

use crate::driver::{Backend, Dispatch, Event, NativeMenu};
use crate::model::{Builtin, ItemKind, Menu, MenuBar, Node, native_id};

/// Whether this process runs in a Sankasi session.
pub fn in_sankasi_session() -> bool {
    let names_sankasi = |v: std::ffi::OsString| v.to_string_lossy().to_ascii_lowercase().contains("sankasi");
    (std::env::var_os("XDG_CURRENT_DESKTOP").is_some_and(names_sankasi)
        || std::env::var_os("XDG_SESSION_DESKTOP").is_some_and(names_sankasi))
        && std::env::var_os("XDG_RUNTIME_DIR").is_some_and(|v| !v.is_empty())
}

/// Install the Sankasi menu for `bar`. `None` off Sankasi or when the files cannot be made.
pub fn install(ctx: &egui::Context, bar: &MenuBar, app_id: &str) -> Option<NativeMenu> {
    if !in_sankasi_session() {
        return None;
    }
    let app_id = app_id.to_owned();
    let runtime = PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?);
    let model = runtime.join("sankasi/app-menus").join(format!("{app_id}.json"));
    let inbox = runtime.join("sankasi/app-commands").join(&app_id);
    fs::create_dir_all(model.parent()?).ok()?;
    fs::create_dir_all(inbox.parent()?).ok()?;
    if !inbox.exists() {
        // std has no mkfifo and the workspace forbids unsafe code: the coreutils program makes it.
        let made = std::process::Command::new("mkfifo").arg(&inbox).status().ok()?;
        if !made.success() {
            return None;
        }
    }
    let (tx, rx) = channel();
    let fifo = fs::OpenOptions::new().read(true).write(true).open(&inbox).ok()?;
    let wake = ctx.clone();
    std::thread::Builder::new()
        .name("sankasi-menu-commands".into())
        .spawn(move || {
            for line in BufReader::new(fifo).lines() {
                let Ok(line) = line else { break };
                let line = line.trim().to_owned();
                if !line.is_empty() && tx.send(line).is_err() {
                    break;
                }
                wake.request_repaint();
            }
        })
        .ok()?;
    let mut backend = Sankasi { app_id, model, targets: HashMap::new(), written: String::new(), rx, dispatch: None, ctx: ctx.clone() };
    backend.sync(bar);
    Some(NativeMenu::new(Box::new(backend)))
}

/// What choosing an item reports.
#[derive(Clone)]
enum Target {
    Command { command: CommandRef, chord: Option<Chord>, layout_shortcut: bool },
    /// A standard text item (Undo, Copy…): the key it stands for, as a tap.
    Tap(Chord),
    /// Window › Close Window: ask the root window to close, so the app's unsaved-changes check runs.
    CloseWindow,
    /// Window › Minimize: minimize the root window.
    Minimize,
}

struct Sankasi {
    app_id: String,
    model: PathBuf,
    targets: HashMap<String, Target>,
    /// The JSON last written.
    written: String,
    rx: Receiver<String>,
    dispatch: Option<Dispatch>,
    ctx: egui::Context,
}

impl Backend for Sankasi {
    fn sync(&mut self, bar: &MenuBar) {
        let mut targets = HashMap::new();
        let mut headings = 0;
        let menus: Vec<Value> = bar.menus.iter().filter_map(|m| lower_menu(m, &mut targets, &mut headings)).collect();
        self.targets = targets;
        let text = json!({"version": 2, "app": self.app_id, "menu": menus}).to_string();
        if text != self.written {
            let tmp = self.model.with_extension("json.tmp");
            if fs::write(&tmp, &text).is_ok() && fs::rename(&tmp, &self.model).is_ok() {
                self.written = text;
            }
        }
    }

    fn drain(&mut self) -> Vec<Event> {
        let mut out = Vec::new();
        // Command+Q (Ctrl+Q on Linux, where egui's COMMAND is Super): the keymap binds it only on macOS,
        // where the app menu owns Quit, so on Sankasi nothing answered it. Ask the root window to close
        // the way the Quit row does, so the app's unsaved-changes check runs first. Consumed only on a
        // press, so a held key does not quit twice. Both Ctrl and Super count: the journey presses
        // Ctrl+Q (dirtyquit) and Super+Q (superquit), and COMMAND alone only ever matched Super.
        if self.ctx.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::Q) || i.consume_key(egui::Modifiers::COMMAND, egui::Key::Q)) {
            out.push(Event::Click(Builtin::Quit.command()));
        }
        while let Ok(id) = self.rx.try_recv() {
            // A command with no menu row (e.g. ui.saveas.pick, a UI-only command the journey drives by id):
            // run it as itself, not drop it.
            let Some(target) = self.targets.get(&id).cloned() else {
                out.push(Event::Click(CommandRef::new(id)));
                continue;
            };
            match target {
                Target::Tap(chord) => out.push(Event::Tap(chord)),
                Target::CloseWindow => {
                    self.ctx.send_viewport_cmd_to(egui::ViewportId::ROOT, egui::ViewportCommand::Close);
                }
                Target::Minimize => {
                    WindowHost::of(&self.ctx).act(egui::ViewportId::ROOT, WindowAction::Minimize);
                }
                Target::Command { command, chord, layout_shortcut } => {
                    if matches!(Builtin::of(&command), Some(Builtin::Hide | Builtin::HideOthers)) {
                        continue;
                    }
                    // Quit (the row, whatever the app made of it): the root window's close request, so the app's unsaved-changes
                    // question runs and the app ends, also while a dialog window is open. Apps need no Quit code of their own.
                    if matches!(Builtin::of(&command), Some(Builtin::Quit)) || command.id == "window.quit" {
                        self.ctx.send_viewport_cmd_to(egui::ViewportId::ROOT, egui::ViewportCommand::Close);
                        continue;
                    }
                    let event = match &self.dispatch {
                        Some(d) => d.chosen(&command, chord.as_ref(), layout_shortcut, false, Mods::NONE, None),
                        None => Event::Click(command),
                    };
                    out.push(event);
                }
            }
        }
        if !out.is_empty() {
            self.ctx.request_repaint();
        }
        out
    }

    fn attach(&mut self, dispatch: Dispatch) {
        self.dispatch = Some(dispatch);
    }
}

impl Drop for Sankasi {
    fn drop(&mut self) {
        // An app that ends takes its menu with it; the FIFO has no reader then and the bar's write fails quietly.
        let _ = fs::remove_file(&self.model);
    }
}

fn lower_menu(m: &Menu, targets: &mut HashMap<String, Target>, headings: &mut usize) -> Option<Value> {
    // The desktop's own Window, Hide and Services handling replaces these macOS-only menus' standard rows.
    let items = lower_nodes(&m.children, targets, headings);
    if items.is_empty() {
        return None;
    }
    Some(json!({"title": m.title, "items": items}))
}

fn lower_nodes(nodes: &[Node], targets: &mut HashMap<String, Target>, headings: &mut usize) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    for n in nodes {
        match n {
            Node::Separator => {
                if !matches!(out.last(), Some(v) if v.get("separator").is_some()) && !out.is_empty() {
                    out.push(json!({"separator": true}));
                }
            }
            Node::Submenu { label, children, enabled, .. } => {
                let sub = if *enabled { lower_nodes(children, targets, headings) } else { Vec::new() };
                if !sub.is_empty() {
                    out.push(json!({"label": label, "submenu": sub}));
                }
            }
            Node::Heading(label) => {
                let id = format!("heading#{headings}");
                *headings += 1;
                out.push(json!({"label": label, "command": id, "enabled": false}));
            }
            Node::Standard { kind, label } => {
                // By English name, not by variant: older craft-libs revisions have fewer `Standard` variants.
                let chord = match kind.english() {
                    "Undo" => Some(Chord::new(Mods::CMD, Key::Z)),
                    "Redo" => Some(Chord::new(Mods { shift: true, ..Mods::CMD }, Key::Z)),
                    "Cut" => Some(Chord::new(Mods::CMD, Key::X)),
                    "Copy" => Some(Chord::new(Mods::CMD, Key::C)),
                    "Paste" => Some(Chord::new(Mods::CMD, Key::V)),
                    "Select All" => Some(Chord::new(Mods::CMD, Key::A)),
                    // Delete is a plain key on the Mac panel too (no modifier): the field or the
                    // canvas deletes the selection. Without this arm the row vanished from Edit.
                    "Delete" => Some(Chord::new(Mods::NONE, Key::Delete)),
                    _ => None,
                };
                if let Some(chord) = chord {
                    let id = format!("standard#{}", kind.english());
                    out.push(json!({"label": label, "command": id, "shortcut": shortcut_text(&chord)}));
                    targets.insert(id, Target::Tap(chord));
                } else if kind.english() == "Close Window" {
                    // Window › Close Window: the root window's close, so the save question runs.
                    let id = format!("standard#{}", kind.english());
                    out.push(json!({"label": label, "command": id, "shortcut": "Cmd+W"}));
                    targets.insert(id, Target::CloseWindow);
                } else if kind.english() == "Minimize" {
                    let id = format!("standard#{}", kind.english());
                    out.push(json!({"label": label, "command": id}));
                    targets.insert(id, Target::Minimize);
                }
                // Services, Show All, Zoom and Bring All to Front are AppKit system-panel items
                // with no Sankasi equivalent: they stay out of the top bar.
            }
            Node::Item(it) => {
                if matches!(Builtin::of(&it.command), Some(Builtin::Hide | Builtin::HideOthers)) {
                    continue;
                }
                if denied_row(&it.command.id, &it.label) {
                    continue;
                }
                let id = native_id(&it.command, |id| targets.contains_key(id));
                let mut item = json!({"label": it.label, "command": id, "enabled": it.enabled});
                if let Some(chord) = &it.shortcut {
                    item["shortcut"] = json!(shortcut_text(chord));
                }
                match it.kind {
                    ItemKind::Plain => {}
                    ItemKind::Check(on) => item["checked"] = json!(on),
                    ItemKind::Radio(on) => {
                        item["radio"] = json!(true);
                        item["checked"] = json!(on);
                    }
                    // Newer revisions have ItemKind::Mixed, which reads as checked; older ones have no such variant.
                    #[allow(unreachable_patterns)]
                    _ => item["checked"] = json!(true),
                }
                targets.insert(id, Target::Command { command: it.command.clone(), chord: it.shortcut, layout_shortcut: it.layout_shortcut });
                out.push(item);
            }
        }
    }
    while matches!(out.last(), Some(v) if v.get("separator").is_some()) {
        out.pop();
    }
    out
}

/// A shortcut as the Mac-style text the top bar shows: `Cmd+Shift+S`, `F5`, `Cmd+,`.
fn shortcut_text(c: &Chord) -> String {
    let mut parts: Vec<String> = Vec::new();
    if c.mods.ctrl {
        parts.push("Ctrl".into());
    }
    if c.mods.alt {
        parts.push("Alt".into());
    }
    if c.mods.shift {
        parts.push("Shift".into());
    }
    if c.mods.cmd {
        parts.push("Cmd".into());
    }
    let code = c.key.code_name();
    let key = match code {
        "Comma" => ",".to_owned(),
        "Period" => ".".to_owned(),
        "Slash" => "/".to_owned(),
        "Semicolon" => ";".to_owned(),
        "Quote" => "'".to_owned(),
        "BracketLeft" => "[".to_owned(),
        "BracketRight" => "]".to_owned(),
        "Backslash" => "\\".to_owned(),
        "Minus" => "-".to_owned(),
        "Equal" => "=".to_owned(),
        "Backquote" => "`".to_owned(),
        other => other.strip_prefix("Key").or_else(|| other.strip_prefix("Digit")).unwrap_or(other).replace("Arrow", ""),
    };
    parts.push(key);
    parts.join("+")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Menu, Node, Standard};

    fn lower_one(node: Node) -> (Vec<Value>, HashMap<String, Target>) {
        let mut targets = HashMap::new();
        let mut headings = 0;
        let items = lower_nodes(&[node], &mut targets, &mut headings);
        (items, targets)
    }

    #[test]
    fn delete_is_a_tap_of_the_plain_delete_key() {
        let (items, targets) = lower_one(Node::Standard { kind: Standard::Delete, label: "Delete".into() });
        assert_eq!(items.len(), 1, "{items:?}");
        assert_eq!(items[0]["command"], "standard#Delete");
        assert_eq!(items[0]["shortcut"], "Delete");
        assert!(matches!(targets.get("standard#Delete"), Some(Target::Tap(c)) if c.mods == Mods::NONE && c.key == Key::Delete));
    }

    #[test]
    fn close_window_and_minimize_are_their_own_targets() {
        let (items, targets) = lower_one(Node::Standard { kind: Standard::CloseWindow, label: "Close Window".into() });
        assert_eq!(items[0]["shortcut"], "Cmd+W");
        assert!(matches!(targets.get("standard#Close Window"), Some(Target::CloseWindow)));
        let (items, targets) = lower_one(Node::Standard { kind: Standard::Minimize, label: "Minimize".into() });
        assert_eq!(items.len(), 1);
        assert!(items[0].get("shortcut").is_none(), "Minimize shows no shortcut: {items:?}");
        assert!(matches!(targets.get("standard#Minimize"), Some(Target::Minimize)));
    }

    #[test]
    fn copy_paste_undo_keep_their_command_chords() {
        for (kind, english, key) in [
            (Standard::Copy, "Copy", Key::C),
            (Standard::Paste, "Paste", Key::V),
            (Standard::Undo, "Undo", Key::Z),
        ] {
            let (items, targets) = lower_one(Node::Standard { kind, label: english.into() });
            assert_eq!(items[0]["command"], format!("standard#{english}"), "{items:?}");
            assert!(matches!(targets.get(&format!("standard#{english}")), Some(Target::Tap(c)) if c.mods == Mods::CMD && c.key == key));
        }
    }

    #[test]
    fn a_menu_of_only_standard_items_is_not_empty() {
        let menu = Menu {
            title: "Edit".into(),
            english: None,
            role: crate::model::MenuRole::Edit,
            children: vec![Node::Standard { kind: Standard::Delete, label: "Delete".into() }],
            key: None,
        };
        let mut targets = HashMap::new();
        let mut headings = 0;
        let lowered = lower_menu(&menu, &mut targets, &mut headings);
        assert!(lowered.is_some(), "the Edit menu must survive lowering");
    }
}

/// Words of an id or a label, lower case, split at anything that is not a letter or digit and at a lower-to-upper step
/// (`help.checkForUpdates` -> help, check, for, updates).
fn words_of(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut prev_lower = false;
    for c in text.chars() {
        if !c.is_alphanumeric() {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
            prev_lower = false;
            continue;
        }
        if c.is_uppercase() && prev_lower && !cur.is_empty() {
            out.push(std::mem::take(&mut cur));
        }
        prev_lower = c.is_lowercase() || c.is_ascii_digit();
        cur.extend(c.to_lowercase());
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// A row that belongs to the upstream (its community, its sites, its update service, its accounts, its agents): not
/// published to the top bar. Whole words only, so "Command Reference", "Reveal Log Files" or "About Movie" stay.
/// `SANKASI_MENU_KEEP` (comma list of command ids) keeps rows by id.
fn denied_row(id: &str, label: &str) -> bool {
    if let Ok(keep) = std::env::var("SANKASI_MENU_KEEP") {
        if keep.split(',').any(|k| k.trim() == id) {
            return false;
        }
    }
    if id.starts_with("url:") {
        return true;
    }
    const WORDS: [&str; 19] = [
        "discord", "github", "gitlab", "website", "webpage", "community", "feedback", "donate", "sponsor", "patreon", "twitter",
        "youtube", "newsletter", "telemetry", "changelog", "login", "signin", "logout", "signup",
    ];
    let idw = words_of(id);
    let labw = words_of(label);
    let has = |w: &[String], x: &str| w.iter().any(|t| t == x);
    if WORDS.iter().any(|d| has(&idw, d)) || has(&labw, "discord") || has(&labw, "github") {
        return true;
    }
    // Agents (AI), the ArtCraft launcher, update service rows, release notes, bug reports.
    if has(&idw, "agents") || has(&idw, "agent") || has(&idw, "launcher") || has(&idw, "updates") {
        return true;
    }
    if has(&idw, "update") && has(&idw, "check") {
        return true;
    }
    if has(&idw, "release") && has(&idw, "notes") {
        return true;
    }
    if has(&idw, "report") && (has(&idw, "bug") || has(&idw, "issue") || has(&idw, "problem")) {
        return true;
    }
    false
}
