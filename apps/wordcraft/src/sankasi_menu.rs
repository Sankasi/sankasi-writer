//! Sankasi OS: the whole menu in the desktop's top bar. The ribbon's command catalog
//! (`wordcraft_engine::catalog::CATALOG`, tab|group|feature|id) is lowered to the desktop's
//! app-menu file through craft-menu's Sankasi backend; what a row chooses runs through
//! `WordApp::run`, the same path the ribbon and shortcuts use. `None` off Sankasi: nothing is
//! installed and the ribbon stays the only menu.

use std::cell::RefCell;
use std::time::{Duration, Instant};

use craft::menu::{CommandRef, Gate, ItemRole, LayoutOptions, MenuBar, MenuRole, NativeMenu, Row, Target, from_items, layout, sankasi};
use craft::ui::contract::Tracked;
use serde_json::json;
use wordcraft_ui_egui::WordApp;

const NAME: &str = "Writer";

struct Installed {
    native: NativeMenu,
    model: Tracked<MenuBar>,
    at: Instant,
    disabled: Vec<String>,
}

thread_local! {
    static STATE: RefCell<(bool, Option<Installed>)> = const { RefCell::new((false, None)) };
}

/// The menus as craft-menu's model, from the ribbon catalog: one top-level menu per tab, one
/// submenu per ribbon group, first occurrence of each command id wins. `disabled` lists the
/// command ids that cannot run now.
fn build(disabled: &[String]) -> MenuBar {
    let mut rows: Vec<Row> = Vec::new();
    let mut seen: std::collections::HashSet<(String, String)> = std::collections::HashSet::new();
    for (tab, group, label, id) in wordcraft_engine::catalog::entries() {
        if id == "ui.discord" {
            continue; // the community button is gone on Sankasi
        }
        if !seen.insert((tab.to_owned(), id.to_owned())) {
            continue;
        }
        let row = Row::new(&[tab, group], CommandRef::new(id), label).enabled(!disabled.contains(&id.to_owned()));
        rows.push(row);
    }
    // Quit, last in File, as the macOS menu runs it through `ui.quit`.
    rows.push(Row::new(&["File"], CommandRef::new("ui.quit"), format!("Quit {NAME}")));
    let tops: Vec<&str> = {
        let mut tops: Vec<&str> = Vec::new();
        for (tab, _, _, _) in wordcraft_engine::catalog::entries() {
            if !tops.contains(&tab) {
                tops.push(tab);
            }
        }
        tops
    };
    let mut bar = from_items(&tops, &rows);
    for menu in &mut bar.menus {
        menu.role = match menu.title.as_str() {
            "File" => MenuRole::File,
            "Edit" => MenuRole::Edit,
            "View" => MenuRole::View,
            "Window" => MenuRole::Window,
            "Help" => MenuRole::Help,
            _ => MenuRole::Other,
        };
    }
    bar.tag_item(&CommandRef::new("ui.quit"), ItemRole::Quit);
    bar
}

/// The catalog command ids that cannot run now.
fn disabled_now(app: &WordApp) -> Vec<String> {
    wordcraft_engine::catalog::entries()
        .into_iter()
        .filter(|(_, _, _, id)| !app.command_enabled(id))
        .map(|(_, _, _, id)| id.to_owned())
        .collect()
}

/// Once a frame: installs the menu the first time, keeps the enabled states current, and runs
/// what the top bar sent.
pub fn frame(app: &mut WordApp, ctx: &egui::Context) {
    let options = LayoutOptions::new(NAME);
    let clicks = STATE.with(|cell| {
        let mut cell = cell.borrow_mut();
        if cell.1.is_none() {
            if cell.0 {
                return Vec::new();
            }
            cell.0 = true;
            let disabled = disabled_now(app);
            let model = build(&disabled);
            let Some(native) = sankasi::install(ctx, &layout(&model, Target::Linux, &options).bar, "sankasi-writer") else {
                return Vec::new();
            };
            cell.1 = Some(Installed { native, model: Tracked::new(model), at: Instant::now(), disabled });
        }
        let Some(inst) = cell.1.as_mut() else { return Vec::new() };
        inst.native.poll(ctx);
        inst.native.set_gate(Gate::default());
        let clicks = inst.native.take_clicks(ctx);
        if inst.at.elapsed() >= Duration::from_millis(250) {
            inst.at = Instant::now();
            let disabled = disabled_now(app);
            if disabled != inst.disabled {
                inst.model = Tracked::new(build(&disabled));
                inst.disabled = disabled;
            }
        }
        let shown = &inst.model;
        inst.native.sync_with(shown, || layout(shown, Target::Linux, &options));
        clicks
    });
    for command in clicks {
        // The journey's stop_app quits through the FIFO with `window.quit` then
        // `app.quit`, but Writer's quit is `ui.quit`: both ids ran as unknown
        // commands and the window stayed up (writer 01:16, PC2).
        let id = match command.id.as_str() {
            "window.quit" | "app.quit" => "ui.quit",
            _ => command.id.as_str(),
        };
        let _ = app.run(id, json!({}));
    }
}
