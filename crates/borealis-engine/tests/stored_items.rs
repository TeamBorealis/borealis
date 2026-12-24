//! GitHub #128: an item in storage is not on the character. Storing it lets go of it (unequipped,
//! unattuned, out of both hands), equipping or attuning it takes it back out of storage, and
//! nothing of it applies while it stays there, as in Aurora, where storing an item deactivates it.
//! Bundled core + SRD 5.1 packs plus synthetic gear.

use borealis_content::{ContentFile, ContentStoreBuilder, PackOrigin, Ruleset};
use borealis_engine::commands;
use borealis_engine::snapshot::ResourceSnapshot;
use borealis_engine::state::{CharacterState, EquipSlot, InventoryItem};
use borealis_engine::{CharacterSnapshot, Engine};
use serde_json::json;
use std::path::Path;

const SHIELD: &str = "ID_WOTC_GEAR_SHIELD";
const LONGSWORD: &str = "ID_WOTC_PHB_WEAPON_LONGSWORD";
const GEAR: &str = "ID_T_STORED_REMOTE";
const GEAR_CHARGES: &str = "ID_T_STORED_REMOTE_CHARGES";
const BOUND_GEAR: &str = "ID_T_STORED_INCENSE";
const BOUND_CHARGES: &str = "ID_T_STORED_INCENSE_CHARGES";
const CHEST: &str = "Chest";

fn gear(id: &str, charges: &str, attunement: bool) -> serde_json::Value {
    let mut setters = vec![json!({"name": "category", "value": "Adventuring Gear"})];
    if attunement {
        setters.push(json!({"name": "attunement", "value": "true"}));
    }
    json!({"id": id, "name": id, "type": "Item", "source": "Test", "setters": setters,
           "rules": [{"kind": "resource", "id": charges, "name": format!("{id} charges"),
                      "max": {"type": "fixed", "value": 3}, "recharge": ["long_rest"]}]})
}

fn engine() -> Engine {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let file: ContentFile = serde_json::from_value(json!({
        "format": "borealis-content/1", "ruleset": "dnd2014",
        "elements": [gear(GEAR, GEAR_CHARGES, false), gear(BOUND_GEAR, BOUND_CHARGES, true)]}))
    .expect("synthetic content");
    let store = ContentStoreBuilder::new()
        .add_pack_dir(&root.join("core"))
        .and_then(|b| b.add_pack_dir(&root.join("srd-5.1")))
        .expect("bundled packs")
        .add_file("stored.json", PackOrigin::Custom, file)
        .build();
    Engine::new(&store)
}

/// A character with Dexterity 14 (AC 12 unarmored) and a container named "Chest".
fn hero(e: &Engine) -> CharacterState {
    borealis_engine::invariants::enable_for_thread();
    let s = commands::new_character(e, Ruleset::Dnd2014);
    let mut s = commands::set_base_scores(e, &s, [14, 14, 14, 10, 12, 8])
        .unwrap()
        .state;
    s.inventory.storages.push(CHEST.into());
    s
}

fn carry(e: &Engine, s: &CharacterState, item: &str) -> (CharacterState, String) {
    let s = commands::add_item(e, s, item, 1).unwrap().state;
    let uid = s.inventory.items.last().unwrap().uid.clone();
    (s, uid)
}

fn store(s: &CharacterState, uid: &str) -> CharacterState {
    commands::move_to_storage(s, uid, Some(CHEST))
        .unwrap()
        .state
}

fn line<'a>(s: &'a CharacterState, uid: &str) -> &'a InventoryItem {
    s.inventory.items.iter().find(|i| i.uid == uid).unwrap()
}

fn resource<'a>(snap: &'a CharacterSnapshot, id: &str) -> Option<&'a ResourceSnapshot> {
    snap.resources.iter().find(|r| r.id == id)
}

#[test]
fn equipping_a_stored_item_takes_it_out_of_storage() {
    let e = engine();
    let (s, shield) = carry(&e, &hero(&e), SHIELD);
    let unarmored = e.derive(&s).armor_class;
    let carried = e.derive(&s).inventory.weight;
    let s = store(&s, &shield);
    assert!(
        e.derive(&s).inventory.weight < carried,
        "stored weight is left out"
    );
    let s = commands::equip(&e, &s, &shield, None).unwrap().state;
    let it = line(&s, &shield);
    assert_eq!(
        (it.equipped, it.storage.as_deref()),
        (Some(EquipSlot::SecondaryHand), None),
        "equipped and no longer stored"
    );
    let snap = e.derive(&s);
    assert_eq!(snap.armor_class, unarmored + 2, "the shield's AC applies");
    assert!(
        (snap.inventory.weight - carried).abs() < f64::EPSILON,
        "and its weight is carried again"
    );
}

#[test]
fn attuning_stored_gear_takes_it_out_of_storage() {
    let e = engine();
    let (s, uid) = carry(&e, &hero(&e), BOUND_GEAR);
    let s = store(&s, &uid);
    let s = commands::attune(&e, &s, &uid)
        .expect("gear without an equip slot attunes while carried")
        .state;
    let it = line(&s, &uid);
    assert!(
        it.attuned && it.storage.is_none(),
        "attuned and carried again"
    );
    assert_eq!(resource(&e.derive(&s), BOUND_CHARGES).unwrap().max, 3);
}

#[test]
fn a_stored_versatile_weapon_lets_go_of_both_hands() {
    let e = engine();
    let (s, sword) = carry(&e, &hero(&e), LONGSWORD);
    let mut s = commands::equip(&e, &s, &sword, Some(EquipSlot::PrimaryHand))
        .unwrap()
        .state;
    // held in both hands, as the app's "Equip as versatile" leaves the line
    s.inventory
        .items
        .iter_mut()
        .for_each(|i| i.versatile = true);
    let s = store(&s, &sword);
    let it = line(&s, &sword);
    assert!(
        it.equipped.is_none() && !it.attuned && !it.versatile,
        "storing unequips the weapon from both hands: {it:?}"
    );
    let s = commands::move_to_storage(&s, &sword, None).unwrap().state;
    let (s, shield) = carry(&e, &s, SHIELD);
    let s = commands::equip(&e, &s, &shield, None).unwrap().state;
    let s = commands::equip(&e, &s, &sword, Some(EquipSlot::PrimaryHand))
        .unwrap()
        .state;
    assert_eq!(
        line(&s, &shield).equipped,
        Some(EquipSlot::SecondaryHand),
        "the retrieved sword is held in one hand and the shield stays"
    );
    assert!(!line(&s, &sword).versatile);
}

#[test]
fn stored_gear_does_not_run_its_charges() {
    let e = engine();
    let (s, uid) = carry(&e, &hero(&e), GEAR);
    assert_eq!(resource(&e.derive(&s), GEAR_CHARGES).unwrap().max, 3);
    let stored = store(&s, &uid);
    assert!(
        resource(&e.derive(&stored), GEAR_CHARGES).is_none(),
        "gear in storage is not on the character"
    );
    let back = commands::move_to_storage(&stored, &uid, None)
        .unwrap()
        .state;
    assert_eq!(resource(&e.derive(&back), GEAR_CHARGES).unwrap().max, 3);
}

#[test]
fn an_item_saved_as_both_equipped_and_stored_applies_nothing() {
    let e = engine();
    let (s, shield) = carry(&e, &hero(&e), SHIELD);
    let unarmored = e.derive(&s).armor_class;
    let s = commands::equip(&e, &s, &shield, None).unwrap().state;
    let (s, sword) = carry(&e, &s, LONGSWORD);
    let mut s = commands::equip(&e, &s, &sword, None).unwrap().state;
    let snap = e.derive(&s);
    assert_eq!(snap.armor_class, unarmored + 2);
    assert!(snap.attacks.iter().any(|a| a.name == "Longsword"));
    // a save written before the fix: the line kept its slot when equipped from storage
    s.inventory
        .items
        .iter_mut()
        .for_each(|i| i.storage = Some(CHEST.into()));
    let snap = e.derive(&s);
    assert_eq!(snap.armor_class, unarmored, "a stored shield gives no AC");
    assert!(
        !snap.attacks.iter().any(|a| a.name == "Longsword"),
        "a stored sword is not in hand"
    );
}
