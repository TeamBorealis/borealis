//! #87, user decision 2026-12-13: with the sheet layouts switch on, only characters built in Borealis start on the Auto
//! design. Imported characters keep the general look: an Aurora `.dnd5e` file has no design, and a Borealis file keeps the
//! one it has. Every app import path (desktop, phone, "Open with", share) goes through `AppState::import_character`; the
//! MCP and CLI drivers have no character import, and their `create_character` builds in Borealis. Starting over in the
//! other edition is the same character, so it keeps its look too.
//!
//! The switch is read once per process: this test binary turns it on before anything reads it.

use base64::Engine as _;
use borealis_lib::dto::{
    AbilityMethodDto, CharacterSnapshot, NewCharacterRequest, OptionsPatch, Ruleset,
};
use borealis_lib::sheet_features::{sheet_layouts, SHEET_LAYOUTS_ENV};
use borealis_lib::state::{AppPaths, AppState};
use std::path::PathBuf;
use std::sync::Once;

/// The stored value of the general look in the snapshot (a file without a design).
const GENERAL: &str = "borealis";

fn switch_on() {
    static ON: Once = Once::new();
    ON.call_once(|| std::env::set_var(SHEET_LAYOUTS_ENV, "1"));
    assert!(sheet_layouts(), "the switch is on in this test binary");
}

fn app() -> (AppState, tempfile::TempDir) {
    switch_on();
    let dir = tempfile::tempdir().expect("temp dir");
    let state = AppState::new(AppPaths {
        content_root: PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../content"),
        data: dir.path().join("data"),
    })
    .expect("state");
    (state, dir)
}

fn built(app: &AppState, ruleset: Ruleset) -> CharacterSnapshot {
    let request = NewCharacterRequest {
        name: "Built Here".into(),
        ruleset,
        starting_level: 1,
        gender: String::new(),
        ability_method: AbilityMethodDto::Manual,
        options: OptionsPatch::default(),
        portrait: None,
        group: None,
    };
    app.create_character(ruleset, &request).expect("create")
}

fn import(app: &AppState, file_name: &str, text: &str) -> CharacterSnapshot {
    let b64 = base64::engine::general_purpose::STANDARD.encode(text);
    let report = app.import_character(file_name, &b64).expect("import");
    app.load_character(&report.summary.id)
        .expect("open the imported character")
}

fn aurora_example() -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../crates/borealis-character/tests/data/example.dnd5e");
    std::fs::read_to_string(path).expect("example.dnd5e")
}

#[test]
fn a_character_built_in_borealis_starts_on_auto() {
    let (app, _dir) = app();
    for ruleset in [Ruleset::Dnd2014, Ruleset::Dnd2024] {
        assert_eq!(built(&app, ruleset).details.sheet_design, "auto");
    }
}

#[test]
fn an_aurora_import_keeps_the_general_look() {
    let (app, _dir) = app();
    let snap = import(&app, "Imported.dnd5e", &aurora_example());
    assert_eq!(snap.details.sheet_design, GENERAL);
    assert_eq!(snap.details.sheet_art, None);
}

#[test]
fn a_borealis_file_import_keeps_its_own_look() {
    let (app, _dir) = app();
    let snap = built(&app, Ruleset::Dnd2024);
    app.save_character(&snap.id).expect("save");
    let text = std::fs::read_to_string(app.character_path(&snap.id).expect("path")).expect("file");
    let mut v: serde_json::Value = serde_json::from_str(&text).expect("json");
    let details = v
        .pointer_mut("/details")
        .and_then(|d| d.as_object_mut())
        .expect("details");
    details.remove("sheetDesign");
    details.remove("sheetArt");
    let without = import(&app, "Older.json", &v.to_string());
    assert_eq!(
        without.details.sheet_design, GENERAL,
        "a file from before #87 stays on the general look"
    );

    app.set_character_design(&snap.id, "class.wizard")
        .expect("design");
    app.set_character_art(&snap.id, Some(30)).expect("art");
    app.save_character(&snap.id).expect("save");
    let text = std::fs::read_to_string(app.character_path(&snap.id).expect("path")).expect("file");
    let with = import(&app, "Mine.json", &text);
    assert_eq!(with.details.sheet_design, "class.wizard");
    assert_eq!(with.details.sheet_art, Some(30));
}

#[test]
fn starting_over_keeps_the_characters_look() {
    let (app, _dir) = app();
    let imported = import(&app, "Imported.dnd5e", &aurora_example());
    let other = if imported.ruleset == Ruleset::Dnd2014 {
        Ruleset::Dnd2024
    } else {
        Ruleset::Dnd2014
    };
    let fresh = app
        .start_over_in_edition(&imported.id, other)
        .expect("start over");
    assert_eq!(
        fresh.details.sheet_design, GENERAL,
        "an imported character does not move to Auto"
    );

    let mine = built(&app, Ruleset::Dnd2024);
    app.set_character_design(&mine.id, "class.wizard")
        .expect("design");
    app.set_character_art(&mine.id, Some(70)).expect("art");
    let fresh = app
        .start_over_in_edition(&mine.id, Ruleset::Dnd2014)
        .expect("start over");
    assert_eq!(fresh.details.sheet_design, "class.wizard");
    assert_eq!(fresh.details.sheet_art, Some(70));
}
