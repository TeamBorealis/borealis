//! A background's `List` picks as Aurora's Personality fields read them (SRD 5.1 Acolyte):
//! `Personality Trait` 1 and 2 one per line, then `Ideal`, `Bond` and `Flaw`.
use borealis_content::{ContentStoreBuilder, Ruleset};
use borealis_engine::characteristics::{background_characteristics, Characteristics};
use borealis_engine::commands::{self, slot_key};
use borealis_engine::state::CharacterState;
use borealis_engine::{Choice, Engine};
use std::path::Path;
use std::sync::OnceLock;

const LEVEL1: &str = "ID_LEVEL_1";
const ACOLYTE: &str = "ID_BACKGROUND_ACOLYTE";

fn engine() -> &'static Engine {
    static ENGINE: OnceLock<Engine> = OnceLock::new();
    ENGINE.get_or_init(|| {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
        let store = ContentStoreBuilder::new()
            .add_pack_dir(&root.join("core"))
            .and_then(|b| b.add_pack_dir(&root.join("srd-5.1")))
            .expect("packs load")
            .build();
        Engine::new(&store)
    })
}

fn select(s: &CharacterState, owner: &str, rule: &str, ordinal: u32, c: Choice) -> CharacterState {
    let key = slot_key(&engine().derive(s), owner, rule, ordinal)
        .unwrap_or_else(|| panic!("no {rule} slot {ordinal}"));
    commands::select(engine(), s, &key, c)
        .unwrap_or_else(|e| panic!("select {rule}: {e}"))
        .state
}

fn acolyte() -> CharacterState {
    let s = commands::new_character(engine(), Ruleset::Dnd2014);
    select(&s, LEVEL1, "Background", 1, Choice::Element(ACOLYTE.into()))
}

fn item_text(s: &CharacterState, rule: &str, item: i64) -> String {
    let snap = engine().derive(s);
    let slot = snap
        .slots
        .iter()
        .find(|x| x.owner.id == ACOLYTE && x.name == rule)
        .expect("list slot");
    slot.list_items
        .iter()
        .find(|(id, _)| *id == item)
        .map(|(_, t)| t.trim().to_string())
        .expect("list item")
}

#[test]
fn no_picks_no_characteristics() {
    let snap = engine().derive(&acolyte());
    assert_eq!(
        background_characteristics(&snap),
        Characteristics::default()
    );
}

#[test]
fn picks_fill_the_four_characteristics() {
    let mut s = acolyte();
    for (rule, ordinal, item) in [
        ("Personality Trait", 2, 4),
        ("Personality Trait", 1, 1),
        ("Ideal", 1, 2),
        ("Bond", 1, 3),
        ("Flaw", 1, 5),
    ] {
        s = select(&s, ACOLYTE, rule, ordinal, Choice::ListItem(item));
    }
    let got = background_characteristics(&engine().derive(&s));
    let want = Characteristics {
        traits: format!(
            "{}\n{}",
            item_text(&s, "Personality Trait", 1),
            item_text(&s, "Personality Trait", 4)
        ),
        ideals: item_text(&s, "Ideal", 2),
        bonds: item_text(&s, "Bond", 3),
        flaws: item_text(&s, "Flaw", 5),
    };
    assert_eq!(got, want);
    assert!(got.traits.starts_with("I idolize a particular hero"));
    assert_eq!(
        got.traits.lines().nth(1),
        Some("Nothing can shake my optimistic attitude.")
    );
}

#[test]
fn one_trait_picked_is_one_line() {
    let s = select(
        &acolyte(),
        ACOLYTE,
        "Personality Trait",
        2,
        Choice::ListItem(4),
    );
    let got = background_characteristics(&engine().derive(&s));
    assert_eq!(got.traits, "Nothing can shake my optimistic attitude.");
    assert!(got.ideals.is_empty() && got.bonds.is_empty() && got.flaws.is_empty());
}
