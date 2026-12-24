//! GitHub #128 in the app: the reporter's two repros. A stored shield pressed Equip leaves
//! storage, so its AC and weight both count; a longsword held two-handed and then stored comes
//! back as a one-handed weapon, so it no longer pushes a shield out of the off hand.

use borealis_lib::dto::{
    AbilityMethodDto, CharacterSnapshot, InventoryItem, NewCharacterRequest, OptionsPatch, Ruleset,
};
use borealis_lib::dto_ext::EquipRequest;
use borealis_lib::state::{AppPaths, AppState};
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

/// A new character with two named containers.
fn hero(app: &AppState) -> String {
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
    let id = app
        .create_character(Ruleset::Dnd2014, &request)
        .expect("create")
        .id;
    app.set_storage_names(&id, ["Backpack".into(), "Horse".into()])
        .expect("storage names");
    id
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

fn row<'a>(snap: &'a CharacterSnapshot, uid: &str) -> &'a InventoryItem {
    snap.inventory
        .items
        .iter()
        .find(|i| i.id == uid)
        .expect("line")
}

#[test]
fn equipping_a_stored_shield_retrieves_it() {
    let (_dir, app) = app();
    let id = hero(&app);
    let shield = add(&app, &id, SHIELD);
    let carried = app.load_character(&id).expect("snapshot");
    let stored = app.store_item(&id, &shield, 1).expect("store");
    assert_eq!(row(&stored, &shield).storage, 1);
    let equipped = app
        .equip_item(&id, &shield, EquipRequest::Auto)
        .expect("equip");
    let line = row(&equipped, &shield);
    assert!(line.equipped.is_some(), "equipped");
    assert_eq!(line.storage, 0, "and no longer stored");
    assert_eq!(
        equipped.stats.armor_class,
        carried.stats.armor_class + 2,
        "its AC applies"
    );
    assert!(
        (equipped.inventory.carried_weight - carried.inventory.carried_weight).abs() < 1e-9,
        "and its weight is carried"
    );
}

#[test]
fn a_longsword_stored_two_handed_comes_back_one_handed() {
    let (_dir, app) = app();
    let id = hero(&app);
    let sword = add(&app, &id, LONGSWORD);
    app.equip_item(&id, &sword, EquipRequest::Versatile)
        .expect("hold two-handed");
    app.store_item(&id, &sword, 1).expect("store");
    let retrieved = app.store_item(&id, &sword, 0).expect("retrieve");
    assert!(row(&retrieved, &sword).equipped.is_none());
    let shield = add(&app, &id, SHIELD);
    app.equip_item(&id, &shield, EquipRequest::Auto)
        .expect("equip shield");
    let held = app
        .equip_item(&id, &sword, EquipRequest::Primary)
        .expect("primary hand");
    assert!(
        row(&held, &shield).equipped.is_some(),
        "the shield stays in the off hand"
    );
    assert_eq!(
        row(&held, &sword).equipped.as_deref(),
        Some("primary"),
        "held in one hand"
    );
}
