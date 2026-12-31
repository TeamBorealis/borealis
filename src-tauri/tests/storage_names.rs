//! GitHub #126 in the app: renaming the two storage containers on a character whose save names
//! more than two (an Aurora file can) renames the first two and leaves the others, and the items
//! in them, where they were.

use borealis_lib::dto::{
    AbilityMethodDto, CharacterSnapshot, NewCharacterRequest, OptionsPatch, Ruleset,
};
use borealis_lib::error::ErrorCode;
use borealis_lib::state::{AppPaths, AppState};
use serde_json::{json, Value};
use std::path::PathBuf;

const SHIELD: &str = "ID_WOTC_GEAR_SHIELD";
const LONGSWORD: &str = "ID_WOTC_PHB_WEAPON_LONGSWORD";
const DAGGER: &str = "ID_WOTC_PHB_WEAPON_DAGGER";

fn app() -> (tempfile::TempDir, AppState) {
    borealis_engine::invariants::enable_for_thread();
    let dir = tempfile::tempdir().expect("temp dir");
    let paths = AppPaths {
        content_root: PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../content"),
        data: dir.path().to_path_buf(),
    };
    (dir, AppState::new(paths).expect("state"))
}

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

/// Reopen the character with three saved containers, Backpack, Horse and Cart, and each line in
/// `stored` put in the container named beside it, as an imported Aurora file can have them.
fn reopen_with_three_containers(app: &AppState, id: &str, stored: &[(&str, &str)]) {
    app.save_character(id).expect("save");
    app.close_character(id, false).expect("close");
    let path = app.character_path(id).expect("path");
    let mut file: Value =
        serde_json::from_str(&std::fs::read_to_string(&path).expect("read")).expect("json");
    let inventory = &mut file["build"]["inventory"];
    inventory["storages"] = json!(["Backpack", "Horse", "Cart"]);
    for line in inventory["items"].as_array_mut().expect("items") {
        if let Some((_, container)) = stored.iter().find(|(uid, _)| line["uid"] == *uid) {
            line["storage"] = json!(container);
        }
    }
    std::fs::write(&path, file.to_string()).expect("write");
    app.load_character(id).expect("load");
}

fn saved_storages(app: &AppState, id: &str) -> Value {
    app.save_character(id).expect("save");
    let file: Value = serde_json::from_str(
        &std::fs::read_to_string(app.character_path(id).expect("path")).expect("read"),
    )
    .expect("json");
    file["build"]["inventory"]["storages"].clone()
}

#[test]
fn renaming_keeps_a_third_container_and_what_is_stored_in_it() {
    let (_dir, app) = app();
    let id = new_character(&app);
    let shield = add(&app, &id, SHIELD);
    let sword = add(&app, &id, LONGSWORD);
    let dagger = add(&app, &id, DAGGER);
    reopen_with_three_containers(
        &app,
        &id,
        &[(&shield, "Backpack"), (&sword, "Horse"), (&dagger, "Cart")],
    );

    let snap = app
        .set_storage_names(&id, ["Pack".into(), "Mule".into()])
        .expect("rename");
    assert_eq!(snap.inventory.storage_names, ["Pack", "Mule"]);
    assert_eq!(storage_of(&snap, &shield), 1);
    assert_eq!(storage_of(&snap, &sword), 2);
    assert_eq!(storage_of(&snap, &dagger), 3);
    assert_eq!(saved_storages(&app, &id), json!(["Pack", "Mule", "Cart"]));
}

#[test]
fn a_new_name_cannot_be_the_name_of_a_third_container() {
    let (_dir, app) = app();
    let id = new_character(&app);
    let dagger = add(&app, &id, DAGGER);
    reopen_with_three_containers(&app, &id, &[(&dagger, "Cart")]);

    let refused = app
        .set_storage_names(&id, ["cart".into(), "Mule".into()])
        .expect_err("a clash with the third container");
    assert_eq!(refused.code, ErrorCode::InvalidArgument);
    let snap = app.get_snapshot(&id).expect("snapshot");
    assert_eq!(snap.inventory.storage_names, ["Backpack", "Horse"]);
    assert_eq!(storage_of(&snap, &dagger), 3);
}
