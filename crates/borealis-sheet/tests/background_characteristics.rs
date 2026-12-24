//! A background's personality trait, ideal, bond and flaw picks print in the sheet's Personality
//! block, as Aurora prints them: a field the user typed shows the typed text, a blank one the
//! picks (Aurora's fillable fields). SRD 5.1 Acolyte.

mod common;

use borealis_character::Character;
use borealis_engine::commands::{self, slot_key};
use borealis_engine::state::CharacterState;
use borealis_engine::{CharacterSnapshot, Choice, Engine};
use borealis_sheet::model_types::{SpellFactsMap, StoryData};
use borealis_sheet::{render_html, render_pdf, sheet_data, SheetOptions};

const ACOLYTE: &str = "ID_BACKGROUND_ACOLYTE";
const TRAIT_1: &str =
    "I idolize a particular hero of my faith, and constantly refer to that person’s deeds and example.";
const TRAIT_4: &str = "Nothing can shake my optimistic attitude.";

fn select(
    e: &Engine,
    s: &CharacterState,
    owner: &str,
    rule: &str,
    n: u32,
    c: Choice,
) -> CharacterState {
    let key = slot_key(&e.derive(s), owner, rule, n).unwrap_or_else(|| panic!("no {rule} {n}"));
    commands::select(e, s, &key, c).expect("select").state
}

/// A level 1 human fighter acolyte; `picks` are (rule, slot, item) list choices.
fn acolyte(
    picks: &[(&str, u32, i64)],
    personality: impl Fn(&mut Character),
) -> (Character, CharacterSnapshot) {
    let st = common::store("srd-5.1");
    let e = Engine::new(&st);
    let mut s = commands::new_character(&e, borealis_content::Ruleset::Dnd2014);
    for (rule, id) in [
        ("Race", "ID_RACE_HUMAN"),
        ("Class", "ID_WOTC_PHB_CLASS_FIGHTER"),
        ("Background", ACOLYTE),
    ] {
        s = select(&e, &s, "ID_LEVEL_1", rule, 1, Choice::Element(id.into()));
    }
    for (rule, n, item) in picks {
        s = select(&e, &s, ACOLYTE, rule, *n, Choice::ListItem(*item));
    }
    let snap = e.derive(&s);
    let mut c = Character::new("Brother Aldo");
    c.build = s;
    personality(&mut c);
    (c, snap)
}

fn story(c: &Character, snap: &CharacterSnapshot) -> StoryData {
    sheet_data(c, snap, &SpellFactsMap::new()).story
}

const ALL: &[(&str, u32, i64)] = &[
    ("Personality Trait", 1, 1),
    ("Personality Trait", 2, 4),
    ("Ideal", 1, 1),
    ("Bond", 1, 1),
    ("Flaw", 1, 1),
];

#[test]
fn picks_fill_a_blank_personality_block() {
    let (c, snap) = acolyte(ALL, |_| {});
    let s = story(&c, &snap);
    assert_eq!(s.traits, format!("{TRAIT_1}\n{TRAIT_4}"));
    assert!(s.ideals.starts_with("Tradition."), "{}", s.ideals);
    assert!(s.bonds.starts_with("I would die to recover"), "{}", s.bonds);
    assert!(s.flaws.starts_with("I judge others harshly"), "{}", s.flaws);
    let html = render_html(&c, &snap, &SheetOptions::default()).unwrap();
    assert!(html.contains("Nothing can shake my optimistic attitude."));
}

#[test]
fn typed_text_is_kept_and_wins_over_its_pick() {
    let (c, snap) = acolyte(ALL, |c| {
        c.details.personality.bonds = "My sister, lost at sea.".into();
        c.details.personality.trinket = "A tiny bell.".into();
    });
    let s = story(&c, &snap);
    assert_eq!(s.bonds, "My sister, lost at sea.");
    assert_eq!(s.trinket, "A tiny bell.");
    assert_eq!(s.traits, format!("{TRAIT_1}\n{TRAIT_4}"));
    assert!(s.flaws.starts_with("I judge others harshly"));
    assert_eq!(c.details.personality.bonds, "My sister, lost at sea.");
}

#[test]
fn without_picks_the_typed_text_prints_as_before() {
    let (c, snap) = acolyte(&[], |c| c.details.personality.traits = "  Quiet.  ".into());
    let s = story(&c, &snap);
    assert_eq!(s.traits, "Quiet.");
    assert!(s.ideals.is_empty() && s.bonds.is_empty() && s.flaws.is_empty());
}

fn page_count(c: &Character, snap: &CharacterSnapshot) -> usize {
    let pdf = render_pdf(c, snap, &SheetOptions::default()).expect("renders");
    lopdf::Document::load_mem(&pdf)
        .expect("parses")
        .get_pages()
        .len()
}

/// All four picks fit the built-in 2014 layout's Personality blocks (page 1, then page 2): the
/// chain prints smaller rather than putting Bonds and Flaws alone on a continuation page.
#[test]
fn all_picks_add_no_continuation_page() {
    let (blank, blank_snap) = acolyte(&[], |_| {});
    let (full, full_snap) = acolyte(ALL, |_| {});
    assert_eq!(
        page_count(&full, &full_snap),
        page_count(&blank, &blank_snap)
    );
}
