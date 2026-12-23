//! GitHub #126 in the app: storing an item in Storage 1 or 2 works on a character whose save
//! names fewer containers than that (every new character, and imports with fewer than two). The
//! missing container is created under the name the app already shows for it.

use borealis_lib::dto::{
    AbilityMethodDto, CharacterSnapshot, NewCharacterRequest, OptionsPatch, Ruleset,
};
use borealis_lib::state::{AppPaths, AppState};
use serde_json::{json, Value};
use std::path::PathBuf;

const SHIELD: &str = "ID_WOTC_GEAR_SHIELD";
const LONGSWORD: &str = "ID_WOTC_PHB_WEAPON_LONGSWORD";

fn app() -> (tempfile::TempDir, AppState) {
    borealis_engine::invariants::enable_for_thread();
    let dir = tempfile::tempdir().expect("temp dir");
    let paths = AppPaths {
        content_root: PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../content"),
        data: dir.path().to_path_buf(),
    };
    (dir, AppState::new(paths).expect("state"))
}

/// A new character with no named containers.
fn new_character(app: &AppState) -> String {
    let request = NewCharacterRequest {
        name: "Test Hero".into(),
        ruleset: Ruleset::Dnd2014,
        starting_level: 1,
        gender: "f".into(),
        ability_method: AbilityMethodDto::PointBuy,
        options: OptionsPatch::default(),
        portrait: None,
        group: None,
    };
    app.create_character(Ruleset::Dnd2014, &request)
        .expect("create")
        .id
}

/// Add `item` and return its inventory line uid.
fn add(app: &AppState, id: &str, item: &str) -> String {
    app.add_item(id, item, 1, false, None)
        .expect("add item")
        .inventory
        .items
        .iter()
        .find(|i| i.item_id == item)
        .expect("added line")
        .id
        .clone()
}

fn storage_of(snap: &CharacterSnapshot, uid: &str) -> u8 {
    snap.inventory
        .items
        .iter()
        .find(|i| i.id == uid)
        .expect("line")
        .storage
}

/// Save, close and open the character again.
fn reopen(app: &AppState, id: &str) -> CharacterSnapshot {
    app.save_character(id).expect("save");
    app.close_character(id, false).expect("close");
    app.load_character(id).expect("load")
}

/// Reopen the character with its saved containers set to `storages`, as an imported save has.
fn reopen_with_storages(app: &AppState, id: &str, storages: &[&str]) -> CharacterSnapshot {
    app.save_character(id).expect("save");
    app.close_character(id, false).expect("close");
    let path = app.character_path(id).expect("path");
    let mut file: Value =
        serde_json::from_str(&std::fs::read_to_string(&path).expect("read")).expect("json");
    file["build"]["inventory"]["storages"] = json!(storages);
    std::fs::write(&path, file.to_string()).expect("write");
    app.load_character(id).expect("load")
}

#[test]
fn a_new_character_stores_in_either_container_under_the_names_it_shows() {
    let (_dir, app) = app();
    let id = new_character(&app);
    let shield = add(&app, &id, SHIELD);
    let sword = add(&app, &id, LONGSWORD);
    let shown = app
        .get_snapshot(&id)
        .expect("snapshot")
        .inventory
        .storage_names;
    assert_eq!(shown, ["Storage 1", "Storage 2"]);

    let snap = app.store_item(&id, &shield, 2).expect("store in 2");
    assert_eq!(storage_of(&snap, &shield), 2);
    let snap = app.store_item(&id, &sword, 1).expect("store in 1");
    assert_eq!(storage_of(&snap, &sword), 1);
    assert_eq!(storage_of(&snap, &shield), 2);
    assert_eq!(snap.inventory.storage_names, shown);

    let snap = app.store_item(&id, &shield, 0).expect("carry again");
    assert_eq!(storage_of(&snap, &shield), 0);
}

#[test]
fn storing_in_the_second_container_keeps_the_first_and_its_contents() {
    let (_dir, app) = app();
    let id = new_character(&app);
    let shield = add(&app, &id, SHIELD);
    let sword = add(&app, &id, LONGSWORD);
    reopen_with_storages(&app, &id, &["Backpack"]);
    app.store_item(&id, &sword, 1)
        .expect("store in the backpack");

    let snap = app.store_item(&id, &shield, 2).expect("store in 2");
    assert_eq!(snap.inventory.storage_names, ["Backpack", "Storage 2"]);
    assert_eq!(storage_of(&snap, &shield), 2);
    assert_eq!(storage_of(&snap, &sword), 1);
}

#[test]
fn a_created_container_never_takes_the_name_of_the_other() {
    let (_dir, app) = app();
    let id = new_character(&app);
    let shield = add(&app, &id, SHIELD);
    let shown = reopen_with_storages(&app, &id, &["storage 2"])
        .inventory
        .storage_names;
    assert_eq!(shown, ["storage 2", "Storage 2 (2)"]);

    let snap = app.store_item(&id, &shield, 2).expect("store in 2");
    assert_eq!(snap.inventory.storage_names, shown);
    assert_eq!(storage_of(&snap, &shield), 2);
}

#[test]
fn created_containers_are_saved_as_plain_names() {
    let (_dir, app) = app();
    let id = new_character(&app);
    let shield = add(&app, &id, SHIELD);
    app.store_item(&id, &shield, 2).expect("store in 2");

    let reopened = reopen(&app, &id);
    assert_eq!(reopened.inventory.storage_names, ["Storage 1", "Storage 2"]);
    assert_eq!(storage_of(&reopened, &shield), 2);
    let file: Value = serde_json::from_str(
        &std::fs::read_to_string(app.character_path(&id).expect("path")).expect("read"),
    )
    .expect("json");
    assert_eq!(
        file["build"]["inventory"]["storages"],
        json!(["Storage 1", "Storage 2"])
    );
}
