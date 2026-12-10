//! GitHub #102 (reported by 2Much): a new level 2 character had no starting equipment to choose
//! on Gear. A character made at level 2 gets its levels before its class is picked (the new
//! character dialog levels the empty build up first), and the class picked afterwards is still
//! the first class, so its starting equipment (and the background's) is offered.

use borealis_content::{ContentStoreBuilder, Ruleset};
use borealis_engine::commands::{self, slot_key};
use borealis_engine::state::{CharacterState, Choice};
use borealis_engine::Engine;
use std::path::Path;

fn engine() -> Engine {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let store = ContentStoreBuilder::new()
        .add_pack_dir(&root.join("core"))
        .and_then(|b| b.add_pack_dir(&root.join("srd-5.2.1")))
        .expect("packs")
        .build();
    Engine::new(&store)
}

fn pick(e: &Engine, s: &CharacterState, name: &str, id: &str) -> CharacterState {
    let snap = e.derive(s);
    let key = slot_key(&snap, "ID_LEVEL_1", name, 1).unwrap_or_else(|| panic!("slot {name}"));
    commands::select(e, s, &key, Choice::Element(id.into()))
        .unwrap_or_else(|err| panic!("select {id}: {err:?}"))
        .state
}

#[test]
fn a_wizard_made_at_level_2_is_offered_its_starting_equipment() {
    let e = engine();
    let mut s = commands::new_character(&e, Ruleset::Dnd2024);
    s = commands::level_up_main(&e, &s, None)
        .expect("level 2")
        .state;
    s = pick(&e, &s, "Race", "ID_2024_SPECIES_HUMAN");
    s = pick(&e, &s, "Class", "ID_2024_CLASS_WIZARD");
    s = pick(&e, &s, "Background", "ID_2024_BACKGROUND_SAGE");
    let snap = e.derive(&s);
    assert_eq!(snap.level, 2);
    let owners: Vec<&str> = snap
        .equipment_packages
        .iter()
        .map(|p| p.owner.as_str())
        .collect();
    assert_eq!(owners, ["Wizard", "Sage"], "{:?}", snap.equipment_packages);
    let wizard = &snap.equipment_packages[0];
    assert!(wizard.options[0]
        .items
        .iter()
        .any(|i| i.name == "Spellbook"));
}
