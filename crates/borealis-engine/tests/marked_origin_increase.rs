//! GitHub #135: a background or species the engine adds an origin marker to
//! (`universe/origin_markers.rs`) keeps the scores its list choice raises.

use borealis_content::file::{ContentFile, PackOrigin};
use borealis_content::{ContentStoreBuilder, Ruleset};
use borealis_engine::commands::{self, slot_key};
use borealis_engine::snapshot::CharacterSnapshot;
use borealis_engine::state::CharacterState;
use borealis_engine::{Choice, Engine};
use serde_json::json;
use std::path::Path;

const LEVEL1: &str = "ID_LEVEL_1";
const BACKGROUND: &str = "ID_T_I135_BACKGROUND";
const SPECIES: &str = "ID_T_I135_SPECIES";

/// A background whose increase is not the built-in three-ability shape, and a species that states
/// its languages and raises a score of the player's choice: both keep one list of allocations.
fn engine() -> Engine {
    let file: ContentFile = serde_json::from_value(json!({
        "format": "borealis-content/1",
        "elements": [
            {"id": BACKGROUND, "name": "Wanderer", "type": "Background", "source": "Test",
             "ruleset": "dnd2024", "rules": [
                {"kind": "ability_distribution", "name": "Scores",
                 "pool": ["strength", "dexterity", "constitution", "intelligence", "wisdom", "charisma"],
                 "options": [[2, 1], [1, 1, 1]], "cap": 20}]},
            {"id": SPECIES, "name": "Roadfolk", "type": "Species", "source": "Test",
             "ruleset": "dnd2024", "rules": [
                {"kind": "grant", "type": "Language", "id": "ID_LANGUAGE_COMMON"},
                {"kind": "ability_increase", "name": "Gift",
                 "options": [{"abilities": 1, "amount": 1}], "cap": 20}]}
        ]
    }))
    .expect("content file");
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let store = ContentStoreBuilder::new()
        .add_pack_dir(&root.join("core"))
        .and_then(|b| b.add_pack_dir(&root.join("srd-5.2.1")))
        .expect("packs load")
        .add_file("i135.json", PackOrigin::Custom, file)
        .build();
    Engine::new(&store)
}

fn pick(e: &Engine, s: &CharacterState, owner: &str, name: &str, choice: Choice) -> CharacterState {
    let key = slot_key(&e.derive(s), owner, name, 1)
        .unwrap_or_else(|| panic!("no open slot {owner}/{name}"));
    commands::select(e, s, &key, choice)
        .unwrap_or_else(|err| panic!("select {owner}/{name}: {err}"))
        .state
}

/// The list entry of `owner`/`name` whose text names every one of `words`.
fn entry(e: &Engine, s: &CharacterState, owner: &str, name: &str, words: &[&str]) -> Choice {
    let snap = e.derive(s);
    let slot = snap
        .slots
        .iter()
        .find(|sl| sl.owner.id == owner && sl.name == name)
        .unwrap_or_else(|| panic!("no slot {owner}/{name}"));
    let item = slot
        .list_items
        .iter()
        .find(|(_, text)| words.iter().all(|w| text.contains(w)))
        .unwrap_or_else(|| panic!("no entry {words:?} in {:?}", slot.list_items));
    Choice::ListItem(item.0)
}

fn score(snap: &CharacterSnapshot, ability: &str) -> i32 {
    snap.abilities
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case(ability))
        .map_or(0, |a| a.score)
}

fn base(e: &Engine) -> CharacterState {
    let s = commands::new_character(e, Ruleset::Dnd2024);
    commands::set_base_scores(e, &s, [10; 6]).map_or(s, |o| o.state)
}

#[test]
fn a_background_list_choice_raises_the_scores() {
    let e = engine();
    let s = pick(
        &e,
        &base(&e),
        LEVEL1,
        "Background",
        Choice::Element(BACKGROUND.into()),
    );
    let choice = entry(
        &e,
        &s,
        BACKGROUND,
        "Scores",
        &["Strength +2", "Constitution +1"],
    );
    let snap = e.derive(&pick(&e, &s, BACKGROUND, "Scores", choice));
    assert_eq!(
        (score(&snap, "strength"), score(&snap, "constitution")),
        (12, 11)
    );
}

#[test]
fn a_species_that_states_its_languages_keeps_its_list_increase() {
    let e = engine();
    let s = pick(
        &e,
        &base(&e),
        LEVEL1,
        "Race",
        Choice::Element(SPECIES.into()),
    );
    let choice = entry(&e, &s, SPECIES, "Gift", &["Wisdom +1"]);
    let snap = e.derive(&pick(&e, &s, SPECIES, "Gift", choice));
    assert_eq!(score(&snap, "wisdom"), 11);
}
//! GitHub #135: a background or species the engine adds an origin marker to
//! (`universe/origin_markers.rs`) keeps the scores its list choice raises.

use borealis_content::file::{ContentFile, PackOrigin};
use borealis_content::{ContentStoreBuilder, Ruleset};
use borealis_engine::commands::{self, slot_key};
use borealis_engine::snapshot::CharacterSnapshot;
use borealis_engine::state::CharacterState;
use borealis_engine::{Choice, Engine};
use serde_json::json;
use std::path::Path;

const LEVEL1: &str = "ID_LEVEL_1";
const BACKGROUND: &str = "ID_T_I135_BACKGROUND";
const SPECIES: &str = "ID_T_I135_SPECIES";

/// A background whose increase is not the built-in three-ability shape, and a species that states
/// its languages and raises a score of the player's choice: both keep one list of allocations.
fn engine() -> Engine {
    let file: ContentFile = serde_json::from_value(json!({
        "format": "borealis-content/1",
        "elements": [
            {"id": BACKGROUND, "name": "Wanderer", "type": "Background", "source": "Test",
             "ruleset": "dnd2024", "rules": [
                {"kind": "ability_distribution", "name": "Scores",
                 "pool": ["strength", "dexterity", "constitution", "intelligence", "wisdom", "charisma"],
                 "options": [[2, 1], [1, 1, 1]], "cap": 20}]},
            {"id": SPECIES, "name": "Roadfolk", "type": "Species", "source": "Test",
             "ruleset": "dnd2024", "rules": [
                {"kind": "grant", "type": "Language", "id": "ID_LANGUAGE_COMMON"},
                {"kind": "ability_increase", "name": "Gift",
                 "options": [{"abilities": 1, "amount": 1}], "cap": 20}]}
        ]
    }))
    .expect("content file");
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let store = ContentStoreBuilder::new()
        .add_pack_dir(&root.join("core"))
        .and_then(|b| b.add_pack_dir(&root.join("srd-5.2.1")))
        .expect("packs load")
        .add_file("i135.json", PackOrigin::Custom, file)
        .build();
    Engine::new(&store)
}

fn pick(e: &Engine, s: &CharacterState, owner: &str, name: &str, choice: Choice) -> CharacterState {
    let key = slot_key(&e.derive(s), owner, name, 1)
        .unwrap_or_else(|| panic!("no open slot {owner}/{name}"));
    commands::select(e, s, &key, choice)
        .unwrap_or_else(|err| panic!("select {owner}/{name}: {err}"))
        .state
}

/// The list entry of `owner`/`name` whose text names every one of `words`.
fn entry(e: &Engine, s: &CharacterState, owner: &str, name: &str, words: &[&str]) -> Choice {
    let snap = e.derive(s);
    let slot = snap
        .slots
        .iter()
        .find(|sl| sl.owner.id == owner && sl.name == name)
        .unwrap_or_else(|| panic!("no slot {owner}/{name}"));
    let item = slot
        .list_items
        .iter()
        .find(|(_, text)| words.iter().all(|w| text.contains(w)))
        .unwrap_or_else(|| panic!("no entry {words:?} in {:?}", slot.list_items));
    Choice::ListItem(item.0)
}

fn score(snap: &CharacterSnapshot, ability: &str) -> i32 {
    snap.abilities
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case(ability))
        .map_or(0, |a| a.score)
}

fn base(e: &Engine) -> CharacterState {
    let s = commands::new_character(e, Ruleset::Dnd2024);
    commands::set_base_scores(e, &s, [10; 6]).map_or(s, |o| o.state)
}

#[test]
fn a_background_list_choice_raises_the_scores() {
    let e = engine();
    let s = pick(
        &e,
        &base(&e),
        LEVEL1,
        "Background",
        Choice::Element(BACKGROUND.into()),
    );
    let choice = entry(
        &e,
        &s,
        BACKGROUND,
        "Scores",
        &["Strength +2", "Constitution +1"],
    );
    let snap = e.derive(&pick(&e, &s, BACKGROUND, "Scores", choice));
    assert_eq!(
        (score(&snap, "strength"), score(&snap, "constitution")),
        (12, 11)
    );
}

#[test]
fn a_species_that_states_its_languages_keeps_its_list_increase() {
    let e = engine();
    let s = pick(
        &e,
        &base(&e),
        LEVEL1,
        "Race",
        Choice::Element(SPECIES.into()),
    );
    let choice = entry(&e, &s, SPECIES, "Gift", &["Wisdom +1"]);
    let snap = e.derive(&pick(&e, &s, SPECIES, "Gift", choice));
    assert_eq!(score(&snap, "wisdom"), 11);
}
