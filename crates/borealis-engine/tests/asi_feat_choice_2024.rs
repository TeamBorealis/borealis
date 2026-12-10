//! GitHub #97 (reported by Jack walljumper): a 2024 druid had no feat choice at level 4. The SRD
//! 5.2.1 Ability Score Improvement feature reads "You gain the Ability Score Improvement feat or
//! another feat of your choice for which you qualify", and the Epic Boon feature "an Epic Boon
//! feat or another feat of your choice for which you qualify". The slots offered General feats
//! only: the bundled General feats are the ASI feat and Grappler (Strength or Dexterity 13), so a
//! character without 13 in either had one option, the ASI feat, which is the slot's default; the
//! slot was locked (E31 SO-3) and hidden. Origin feats have no prerequisite, so every character
//! qualifies for them: the slots offer them too, and stay open.

use borealis_content::{ContentStoreBuilder, Ruleset};
use borealis_engine::commands::{self, slot_key};
use borealis_engine::snapshot::SlotSnapshot;
use borealis_engine::state::{CharacterState, Choice};
use borealis_engine::Engine;
use std::path::Path;
use std::sync::OnceLock;

const LEVEL1: &str = "ID_LEVEL_1";
const ASI_FEAT: &str = "ID_2024_FEAT_ABILITY_SCORE_IMPROVEMENT";
const ALERT: &str = "ID_2024_FEAT_ALERT";
const CLASSES: [&str; 12] = [
    "Barbarian",
    "Bard",
    "Cleric",
    "Druid",
    "Fighter",
    "Monk",
    "Paladin",
    "Ranger",
    "Rogue",
    "Sorcerer",
    "Warlock",
    "Wizard",
];

fn engine() -> &'static Engine {
    static E: OnceLock<Engine> = OnceLock::new();
    E.get_or_init(|| {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
        let store = ContentStoreBuilder::new()
            .add_pack_dir(&root.join("core"))
            .and_then(|b| b.add_pack_dir(&root.join("srd-5.2.1")))
            .expect("packs load")
            .build();
        Engine::new(&store)
    })
}

fn select(s: &CharacterState, owner: &str, name: &str, id: &str) -> CharacterState {
    let e = engine();
    let snap = e.derive(s);
    let key = slot_key(&snap, owner, name, 1).unwrap_or_else(|| panic!("{owner}/{name}"));
    commands::select(e, s, &key, Choice::Element(id.into()))
        .unwrap_or_else(|err| panic!("select {id}: {err}"))
        .state
}

/// A 2024 human of `class` at `level`, Acolyte, with Strength 8 and Dexterity 10: no General feat
/// but the ASI feat qualifies (Grappler needs Strength or Dexterity 13).
fn hero(class: &str, level: u32) -> CharacterState {
    let e = engine();
    let mut s = commands::new_character(e, Ruleset::Dnd2024);
    s = select(&s, LEVEL1, "Race", "ID_2024_SPECIES_HUMAN");
    s = select(
        &s,
        LEVEL1,
        "Class",
        &format!("ID_2024_CLASS_{}", class.to_uppercase()),
    );
    s = select(&s, LEVEL1, "Background", "ID_2024_BACKGROUND_ACOLYTE");
    s.abilities.base = [8, 10, 14, 12, 15, 13];
    while s.level() < level {
        s = commands::level_up_main(e, &s, None)
            .expect("level up")
            .state;
    }
    // every open slot takes its rule `default`, as the app does when the slot appears (SO-2)
    commands::apply_defaults(e, &s)
}

fn slot<'a>(
    snap: &'a borealis_engine::snapshot::CharacterSnapshot,
    name: &str,
) -> &'a SlotSnapshot {
    snap.slots
        .iter()
        .find(|x| x.name == name)
        .unwrap_or_else(|| panic!("slot {name}"))
}

fn offers(slot: &SlotSnapshot, id: &str) -> bool {
    slot.options.iter().any(|o| o.id == id)
}

#[test]
fn druid_level_4_chooses_the_asi_feat_or_an_origin_feat() {
    let s = hero("Druid", 4);
    let snap = engine().derive(&s);
    let asi = slot(&snap, "Ability Score Improvement (Druid 4)");
    assert_eq!(asi.chosen.as_ref().map(|c| c.id.as_str()), Some(ASI_FEAT));
    assert!(!asi.locked, "the feat choice is open, not locked");
    assert!(offers(asi, ASI_FEAT));
    assert!(offers(asi, ALERT), "Alert (an Origin feat) qualifies");
    assert!(
        !offers(asi, "ID_2024_FEAT_GRAPPLER"),
        "Grappler needs Strength or Dexterity 13"
    );
    assert!(
        asi.options.iter().all(|o| !o.id.contains("BOON_OF")),
        "Epic Boons need level 19"
    );
    assert!(
        !offers(asi, "ID_2024_FEAT_ARCHERY"),
        "Fighting Style feats need the Fighting Style feature"
    );

    let owner = "ID_2024_CLASS_FEATURE_DRUID_ABILITY_SCORE_IMPROVEMENT";
    let s = select(&s, owner, "Ability Score Improvement (Druid 4)", ALERT);
    let snap = engine().derive(&s);
    assert!(snap.has_element(ALERT));
    assert!(!snap.has_element(ASI_FEAT));
}

#[test]
fn every_2024_class_keeps_its_level_4_feat_choice_open() {
    for class in CLASSES {
        let snap = engine().derive(&hero(class, 4));
        let asi = slot(&snap, &format!("Ability Score Improvement ({class} 4)"));
        assert!(!asi.locked, "{class}: the level 4 feat choice is locked");
        assert!(
            offers(asi, ASI_FEAT) && offers(asi, ALERT),
            "{class}: {:?}",
            asi.options.iter().map(|o| &o.id).collect::<Vec<_>>()
        );
    }
}

#[test]
fn the_epic_boon_choice_also_offers_general_and_origin_feats() {
    let snap = engine().derive(&hero("Druid", 19));
    let boon = slot(&snap, "Epic Boon (Druid)");
    assert!(offers(boon, "ID_2024_FEAT_BOON_OF_DIMENSIONAL_TRAVEL"));
    assert!(offers(boon, ASI_FEAT), "another feat of your choice");
    assert!(offers(boon, ALERT));
}
