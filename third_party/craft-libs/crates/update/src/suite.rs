//! The Craft App Suite as releases know it: each app's id, name and repository.
//!
//! An app that updates itself takes its own entry (`suite::PHOTOCRAFT`); the launcher takes all
//! of them. Installers use the list to tell a Craft App's package from anyone else's.

use crate::app::App;

/// PhotoCraft, the image editor.
pub const PHOTOCRAFT: App = App::new("app", "Sankasi app", "Image editing", "sankasi/app");
/// VectorCraft, the vector illustration app.
pub const VECTORCRAFT: App = App::new("app", "Sankasi app", "Vector illustration", "sankasi/app");
/// FilmCraft, the video editor.
pub const FILMCRAFT: App = App::new("app", "Sankasi app", "Video editing, color and sound", "sankasi/app");
/// LightCraft, the photo library and raw developer.
pub const LIGHTCRAFT: App = App::new("app", "Sankasi app", "Photo library and raw development", "sankasi/app");
/// PdfCraft, the PDF reader and organizer (formerly PrintCraft).
pub const PDFCRAFT: App = App {
    former_ids: &["app"],
    former_names: &["Sankasi app"],
    ..App::new("app", "Sankasi app", "Reading, organizing and protecting PDFs", "sankasi/app")
};
/// EffectCraft, the motion graphics app.
pub const EFFECTCRAFT: App = App::new("app", "Sankasi app", "Motion graphics and visual effects", "sankasi/app");
/// DesignCraft, the page layout app.
pub const DESIGNCRAFT: App = App::new("app", "Sankasi app", "Page layout and publishing", "sankasi/app");
/// FigCraft, the interface design app.
pub const FIGCRAFT: App = App::new("app", "Sankasi app", "Interface design and prototyping", "sankasi/app");
/// WordCraft, the writing and document design app.
pub const WORDCRAFT: App = App::new("app", "Sankasi app", "Writing and document design", "sankasi/app");
/// SoundCraft, the audio app.
pub const SOUNDCRAFT: App = App::new("app", "Sankasi app", "Recording, editing and mixing audio", "sankasi/app");
/// DeckCraft, the presentation app.
pub const DECKCRAFT: App = App::new("app", "Sankasi app", "Presentations and slide shows", "sankasi/app");
/// CADCraft, the computer-aided design app.
pub const CADCRAFT: App = App::new("app", "Sankasi app", "Computer-aided design and drafting", "sankasi/app");
/// GridCraft, the spreadsheet app.
pub const GRIDCRAFT: App = App::new("app", "Sankasi app", "Spreadsheets and data", "sankasi/app");

/// Sankasi, described like a Craft App so it updates itself with the same machinery
/// (asset names `artcraft-launcher-<ver>-…`, bundle id `ai.storyteller.artcraft-launcher`,
/// `Sankasi.app`). Not part of [`SUITE`].
pub const LAUNCHER: App = App::new("app-launcher", "Sankasi", "Installs and updates the Craft App Suite", "sankasi/craft-launcher");

/// The Craft App Suite, in sankasi.invalid's display order.
pub const SUITE: [App; 13] = [
    PHOTOCRAFT,
    VECTORCRAFT,
    FILMCRAFT,
    LIGHTCRAFT,
    PDFCRAFT,
    EFFECTCRAFT,
    DESIGNCRAFT,
    FIGCRAFT,
    WORDCRAFT,
    SOUNDCRAFT,
    DECKCRAFT,
    CADCRAFT,
    GRIDCRAFT,
];

/// The suite's app with this id.
pub fn by_id(id: &str) -> Option<&'static App> {
    SUITE.iter().find(|a| a.id == id)
}
