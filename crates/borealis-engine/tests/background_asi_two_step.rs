//! GitHub #69: a built-in 2024 background's ability score increase is two steps, the same as an
//! Aurora-format 2024 background's: first "+2, +1" or "+1, +1, +1", then the abilities (two or
//! three picks among the background's three). Characters saved with the former single list of
//! every combination keep their scores ([`distribution_picks::migrate`]).

use borealis_content::{ContentStore, ContentStoreBuilder, Ruleset};
use borealis_engine::commands::{self, slot_key};
use borealis_engine::distribution_picks;
use borealis_engine::snapshot::CharacterSnapshot;
use borealis_engine::state::{CharacterState, Selection};
use borealis_engine::{Choice, Engine, SlotKey};
use std::path::Path;
use std::sync::OnceLock;

const LEVEL1: &str = "ID_LEVEL_1";
const ACOLYTE: &str = "ID_2024_BACKGROUND_ACOLYTE";
const SCORES: &str = "Ability Scores (Acolyte)";
const COMBO: &str = "ID_INTERNAL_ABILITY_SCORE_IMPROVEMENT_COMBINATION_INT_WIS_CHA";
const PLUS_2: &str = "Background Ability Score +2";
const PLUS_1: &str = "Background Ability Score +1";

fn store() -> &'static ContentStore {
    static STORE: OnceLock<ContentStore> = OnceLock::new();
    STORE.get_or_init(|| {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
        ContentStoreBuilder::new()
            .add_pack_dir(&root.join("core"))
            .and_then(|b| b.add_pack_dir(&root.join("srd-5.2.1")))
            .expect("packs load")
            .build()
    })
}

fn engine() -> &'static Engine {
    static ENGINE: OnceLock<Engine> = OnceLock::new();
    ENGINE.get_or_init(|| Engine::new(store()))
}

fn asi(ability: &str, n: u32) -> String {
    format!(
        "ID_WOTC_TCOE_OPTION_CUSTOMIZED_ASI_{}_INCREASE_{n}",
        ability.to_uppercase()
    )
}

fn pick(s: &CharacterState, owner: &str, name: &str, id: &str) -> CharacterState {
    let key = slot_key(&engine().derive(s), owner, name, 1)
        .unwrap_or_else(|| panic!("no open slot {owner}/{name}"));
    commands::select(engine(), s, &key, Choice::Element(id.into()))
        .unwrap_or_else(|e| panic!("select {id}: {e}"))
        .state
}

/// A level 1 2024 fighter with the Acolyte background, every base score 10.
fn acolyte() -> CharacterState {
    let s = commands::new_character(engine(), Ruleset::Dnd2024);
    let s = commands::set_base_scores(engine(), &s, [10; 6]).map_or(s, |o| o.state);
    let s = pick(&s, LEVEL1, "Class", "ID_2024_CLASS_FIGHTER");
    pick(&s, LEVEL1, "Background", ACOLYTE)
}

fn options(snap: &CharacterSnapshot, owner: &str, name: &str) -> Vec<String> {
    let slot = snap
        .slots
        .iter()
        .find(|s| s.owner.id == owner && s.name == name)
        .unwrap_or_else(|| panic!("no slot {owner}/{name}"));
    assert!(slot.list_items.is_empty(), "{name} is no longer a list");
    let mut ids: Vec<String> = slot.options.iter().map(|o| o.id.clone()).collect();
    ids.sort();
    ids
}

/// (INT, WIS, CHA).
fn mental(snap: &CharacterSnapshot) -> (i32, i32, i32) {
    let score = |n: &str| {
        snap.abilities
            .iter()
            .find(|a| a.name.eq_ignore_ascii_case(n))
            .map_or(0, |a| a.score)
    };
    (score("intelligence"), score("wisdom"), score("charisma"))
}

fn open_required(snap: &CharacterSnapshot) -> Vec<String> {
    snap.slots
        .iter()
        .filter(|s| s.requires_selection && s.chosen.is_none() && s.list_choice.is_none())
        .filter(|s| s.owner.id == ACOLYTE || s.owner.id.starts_with(COMBO))
        .map(|s| s.name.clone())
        .collect()
}

#[test]
fn builtin_background_first_offers_the_two_patterns() {
    let snap = engine().derive(&acolyte());
    assert_eq!(
        options(&snap, ACOLYTE, SCORES),
        [format!("{COMBO}_1"), format!("{COMBO}_2")]
    );
}

#[test]
fn plus_two_plus_one_then_two_picks_among_the_three_abilities() {
    let s = pick(&acolyte(), ACOLYTE, SCORES, &format!("{COMBO}_1"));
    let snap = engine().derive(&s);
    let three = |n| {
        let mut v: Vec<String> = ["charisma", "intelligence", "wisdom"]
            .iter()
            .map(|a| asi(a, n))
            .collect();
        v.sort();
        v
    };
    assert_eq!(options(&snap, &format!("{COMBO}_1"), PLUS_2), three(2));
    assert_eq!(options(&snap, &format!("{COMBO}_1"), PLUS_1), three(1));
    let s = pick(&s, &format!("{COMBO}_1"), PLUS_2, &asi("wisdom", 2));
    let snap = engine().derive(&s);
    // the +1 goes to a different ability
    let plus_one = options(&snap, &format!("{COMBO}_1"), PLUS_1);
    assert!(!plus_one.contains(&asi("wisdom", 1)), "{plus_one:?}");
    let s = pick(&s, &format!("{COMBO}_1"), PLUS_1, &asi("charisma", 1));
    let snap = engine().derive(&s);
    assert_eq!(mental(&snap), (10, 12, 11));
    assert!(
        open_required(&snap).is_empty(),
        "{:?}",
        open_required(&snap)
    );
}

#[test]
fn plus_one_three_times_needs_no_further_pick() {
    let s = pick(&acolyte(), ACOLYTE, SCORES, &format!("{COMBO}_2"));
    let snap = engine().derive(&s);
    assert_eq!(mental(&snap), (11, 11, 11));
    assert!(
        open_required(&snap).is_empty(),
        "{:?}",
        open_required(&snap)
    );
}

/// A character saved before the change holds the index of the single list's entry. The list
/// enumerated the +2/+1 assignments over the pool in order (Intelligence, Wisdom, Charisma),
/// then the +1/+1/+1 triple.
#[test]
fn saved_single_list_choices_keep_their_scores() {
    let legacy = [
        (1, (12, 11, 10)),
        (2, (12, 10, 11)),
        (3, (11, 12, 10)),
        (4, (10, 12, 11)),
        (5, (11, 10, 12)),
        (6, (10, 11, 12)),
        (7, (11, 11, 11)),
    ];
    let base = acolyte();
    let rule = engine()
        .derive(&base)
        .slots
        .iter()
        .find(|s| s.owner.id == ACOLYTE && s.name == SCORES)
        .expect("scores slot")
        .key
        .rule;
    for (item, want) in legacy {
        let mut s = base.clone();
        s.selections.push(Selection {
            slot: SlotKey::new(ACOLYTE, rule, 1),
            choice: Choice::ListItem(item),
            replace_level: None,
        });
        let changed = distribution_picks::migrate(&mut s, store());
        assert!(changed > 0, "entry {item} migrated");
        let snap = engine().derive(&s);
        assert_eq!(mental(&snap), want, "entry {item}");
        assert!(
            open_required(&snap).is_empty(),
            "entry {item}: {:?}",
            open_required(&snap)
        );
        // a second pass changes nothing
        let again = s.clone();
        assert_eq!(distribution_picks::migrate(&mut s, store()), 0);
        assert_eq!(s, again);
    }
}
