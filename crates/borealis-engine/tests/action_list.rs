//! GitHub #123: the features a character uses on a turn, by action type. The SRD 5.2.1 states the
//! type in the text only, the SRD 5.1 on the sheet entry.

mod common;

use borealis_content::{ContentStoreBuilder, Ruleset};
use borealis_engine::commands::{self, slot_key};
use borealis_engine::snapshot::{ActionType, CharacterSnapshot};
use borealis_engine::state::CharacterState;
use borealis_engine::{Choice, Engine};
use common::{class, Hero, Variant, RACE_DWARF, SUBRACE_HILL};
use std::path::Path;
use std::sync::OnceLock;
use ActionType::{Action, BonusAction, Other, Reaction};

fn engine() -> &'static Engine {
    static ENGINE: OnceLock<Engine> = OnceLock::new();
    ENGINE.get_or_init(|| {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
        let store = ContentStoreBuilder::new()
            .add_pack_dir(&root.join("core"))
            .and_then(|b| b.add_pack_dir(&root.join("srd-5.2.1")))
            .expect("packs load")
            .build();
        Engine::new(&store)
    })
}

fn pick(s: &CharacterState, owner: &str, slot: &str, id: &str) -> CharacterState {
    let key =
        slot_key(&engine().derive(s), owner, slot, 1).unwrap_or_else(|| panic!("no {slot} slot"));
    commands::select(engine(), s, &key, Choice::Element(id.into()))
        .unwrap_or_else(|e| panic!("select {id}: {e}"))
        .state
}

fn hero(species: &str, class: &str, level: u32) -> CharacterState {
    borealis_engine::invariants::enable_for_thread();
    let mut s = commands::new_character(engine(), Ruleset::Dnd2024);
    s = pick(&s, "ID_LEVEL_1", "Race", species);
    s = pick(&s, "ID_LEVEL_1", "Class", class);
    while s.level() < level {
        s = commands::level_up_main(engine(), &s, None)
            .expect("level up")
            .state;
    }
    s
}

fn of(snap: &CharacterSnapshot, ty: ActionType) -> Vec<&str> {
    snap.actions
        .iter()
        .filter(|a| a.types.contains(&ty))
        .map(|a| a.name.as_str())
        .collect()
}

#[test]
fn a_2024_fighter_has_second_wind_and_action_surge() {
    let snap = engine().derive(&hero("ID_2024_SPECIES_DWARF", "ID_2024_CLASS_FIGHTER", 2));
    assert_eq!(of(&snap, BonusAction), ["Stonecunning", "Second Wind"]);
    assert_eq!(of(&snap, Other), ["Action Surge"]);
    assert!(of(&snap, Reaction).is_empty());
}

#[test]
fn the_parts_of_monks_focus_are_listed_themselves() {
    let snap = engine().derive(&hero("ID_2024_SPECIES_DWARF", "ID_2024_CLASS_MONK", 4));
    let bonus = of(&snap, BonusAction);
    for name in [
        "Martial Arts",
        "Flurry of Blows",
        "Patient Defense",
        "Step of the Wind",
    ] {
        assert!(bonus.contains(&name), "{name} in {bonus:?}");
    }
    assert!(!snap.actions.iter().any(|a| a.name.ends_with("Focus")));
    assert_eq!(of(&snap, Reaction), ["Deflect Attacks", "Slow Fall"]);
}

#[test]
fn a_giant_ancestry_is_only_the_chosen_one() {
    let s = hero("ID_2024_SPECIES_GOLIATH", "ID_2024_CLASS_WIZARD", 1);
    let snap = engine().derive(&s);
    let slot = snap
        .slots
        .iter()
        .find(|x| x.name.starts_with("Giant Ancestry"))
        .expect("Giant Ancestry slot");
    let stone = slot
        .options
        .iter()
        .find(|o| o.name.contains("Stone Giant"))
        .expect("Stone Giant");
    let snap = engine().derive(&pick(&s, &slot.owner.id, &slot.name, &stone.id));
    let names: Vec<&str> = snap.actions.iter().map(|a| a.name.as_str()).collect();
    assert_eq!(of(&snap, Reaction), [stone.name.as_str()]);
    assert!(!names.contains(&"Giant Ancestry"), "{names:?}");
}

#[test]
fn a_2014_rogue_goes_by_the_sheet_entries() {
    let Some(e) = common::engine(Variant::Bundled) else {
        assert!(!common::on_ci(), "bundled packs missing");
        return;
    };
    let mut h = Hero::new(e, true);
    h.base([12; 6]).race_class(RACE_DWARF, &class("Rogue"));
    h.pick_any("Sub Race", SUBRACE_HILL);
    h.level_to(5);
    let snap = h.snap();
    assert!(of(&snap, BonusAction).contains(&"Cunning Action"));
    assert!(of(&snap, Reaction).contains(&"Uncanny Dodge"));
    assert!(!of(&snap, Action).contains(&"Cunning Action"));
}

#[test]
fn ki_is_only_the_features_that_spend_it() {
    let Some(e) = common::engine(Variant::Bundled) else {
        assert!(!common::on_ci(), "bundled packs missing");
        return;
    };
    let mut h = Hero::new(e, true);
    h.base([12; 6]).race_class(RACE_DWARF, &class("Monk"));
    h.pick_any("Sub Race", SUBRACE_HILL);
    h.level_to(3);
    let snap = h.snap();
    assert!(of(&snap, BonusAction).contains(&"Flurry of Blows"));
    assert!(!snap.actions.iter().any(|a| a.name == "Ki"));
}
