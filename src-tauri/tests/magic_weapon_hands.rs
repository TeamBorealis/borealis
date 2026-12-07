//! GitHub #101: a magic weapon that names one base weapon is listed in the inventory as that
//! weapon. It offers the hand and "Add to attacks" buttons (`isWeapon`), shows the base's damage
//! and properties, and can be held in both hands for its Versatile damage. One naming a group of
//! weapons has no base of its own and stays as it was. Checked against the TS contract.

mod contract_support;
use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use borealis_lib::dto::{
    AbilityMethodDto, CharacterSnapshot, InventoryItem, NewCharacterRequest, OptionsPatch, Ruleset,
};
use borealis_lib::dto_ext::EquipRequest;
use borealis_lib::state::{AppPaths, AppState};
use contract_support::Contract;
use std::path::PathBuf;

/// An SRD magic weapon whose `weapon` setter names the Longsword.
const SUN_BLADE: &str = "ID_WOTC_DMG_MAGIC_ITEM_SUN_BLADE";
/// An SRD magic weapon made from any sword.
const FLAME_TONGUE: &str = "ID_WOTC_DMG_MAGIC_ITEM_FLAME_TONGUE";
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

fn hero(app: &AppState) -> String {
    let request = NewCharacterRequest {
        name: "Wielder".into(),
        ruleset: Ruleset::Dnd2014,
        starting_level: 1,
        gender: String::new(),
        ability_method: AbilityMethodDto::Manual,
        options: OptionsPatch::default(),
        portrait: None,
        group: None,
    };
    app.create_character(Ruleset::Dnd2014, &request)
        .expect("create")
        .id
}

fn line<'s>(s: &'s CharacterSnapshot, uid: &str) -> &'s InventoryItem {
    s.inventory
        .items
        .iter()
        .find(|i| i.id == uid)
        .unwrap_or_else(|| panic!("line {uid}"))
}

fn add(app: &AppState, id: &str, item: &str) -> String {
    let s = app.add_item(id, item, 1, false, None).expect("item");
    s.inventory.items.last().expect("line").id.clone()
}

#[test]
fn a_magic_weapon_naming_one_base_is_listed_and_held_as_that_weapon() {
    let (_d, app) = app();
    let contract = Contract::load();
    let id = hero(&app);
    let uid = add(&app, &id, SUN_BLADE);
    let s = app.get_snapshot(&id).expect("snap");
    let errors = contract.response("get_snapshot", &serde_json::to_value(&s).expect("json"));
    assert!(errors.is_empty(), "{errors:?}");
    let blade = line(&s, &uid);
    assert_eq!(blade.name, "Sun Blade", "the magic item keeps its name");
    assert!(blade.requires_attunement, "and its attunement");
    assert!(blade.is_weapon);
    let weapon = blade.weapon.as_ref().expect("the longsword's facts");
    assert_eq!(
        (weapon.damage.as_str(), weapon.damage_type.as_str()),
        ("1d8", "slashing")
    );
    assert!(
        weapon.properties.contains("Versatile (1d10)"),
        "{}",
        weapon.properties
    );

    let s = app
        .equip_item(&id, &uid, EquipRequest::Versatile)
        .expect("held in both hands");
    assert_eq!(line(&s, &uid).equipped.as_deref(), Some("two-handed"));
    let s = app.unequip_item(&id, &uid).expect("unequip");
    assert!(line(&s, &uid).equipped.is_none());
    let s = app
        .equip_item(&id, &uid, EquipRequest::Secondary)
        .expect("off hand");
    assert_eq!(line(&s, &uid).equipped.as_deref(), Some("secondary"));
    let s = app.add_to_attacks(&id, &uid).expect("add to attacks");
    assert!(s.attacks.iter().any(|a| a.id == uid));
}

#[test]
fn a_magic_weapon_naming_a_group_of_weapons_is_unchanged() {
    let (_d, app) = app();
    let id = hero(&app);
    // a weapon made from any sword is added on a base the user picks
    assert!(app.add_item(&id, FLAME_TONGUE, 1, false, None).is_err());
    let s = app
        .add_item(&id, FLAME_TONGUE, 1, false, Some(LONGSWORD))
        .expect("on a longsword");
    let flame = s.inventory.items.last().expect("line");
    assert!(flame.is_weapon, "an adorned longsword was a weapon already");
    assert_eq!(
        flame.weapon.as_ref().map(|w| w.damage.as_str()),
        Some("1d8")
    );

    // one on its own (as an imported character can hold it) has no base to be used as
    let id = hero(&app);
    add(&app, &id, SUN_BLADE);
    let file = app.export_character(&id).expect("export");
    let json = STANDARD
        .decode(file.data_base64.expect("data"))
        .expect("base64");
    let json = String::from_utf8(json)
        .expect("utf-8")
        .replace(SUN_BLADE, FLAME_TONGUE);
    let report = app
        .import_character("flame.borealis.json", &STANDARD.encode(json))
        .expect("import");
    let s = app.load_character(&report.summary.id).expect("open");
    let flame = s
        .inventory
        .items
        .iter()
        .find(|i| i.item_id == FLAME_TONGUE)
        .expect("the flame tongue line");
    assert!(!flame.is_weapon);
    assert!(flame.weapon.is_none());
}
