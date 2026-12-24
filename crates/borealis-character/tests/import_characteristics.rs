//! An Aurora file saves the Personality fields as shown: a field the user never typed into holds
//! the background's list picks. Aurora drops that text again on load (it is not the user's), so
//! the import keeps only text the user wrote and the field follows the picks.
mod common;
use borealis_character::import_dnd5e;
use borealis_engine::characteristics::background_characteristics;

const EXAMPLE: &str = include_str!("data/example.dnd5e");
const BACKGROUND: &str = r#"<element type="Background" name="Background" requiredLevel="1" checksum="6a621392" registered="ID_BACKGROUND_ACOLYTE" />"#;
const TRAIT_1: &str = "I idolize a particular hero of my faith, and constantly refer to that person’s deeds and example.";
const TRAIT_4: &str = "Nothing can shake my optimistic attitude.";
const IDEAL_1: &str =
    "Tradition. The ancient traditions of worship and sacrifice must be preserved and upheld. (Lawful)";

/// The example file with the Acolyte's list picks and the given saved Personality texts.
fn file(traits: &str, ideals: &str) -> String {
    let picks = r#"<element type="Background" name="Background" requiredLevel="1" checksum="6a621392" registered="ID_BACKGROUND_ACOLYTE">
        <element type="List" name="Personality Trait" requiredLevel="1" number="1" isList="true" registered="1" />
        <element type="List" name="Personality Trait" requiredLevel="1" number="2" isList="true" registered="4" />
        <element type="List" name="Ideal" requiredLevel="1" isList="true" registered="1" />
      </element>"#;
    assert!(EXAMPLE.contains(BACKGROUND));
    EXAMPLE
        .replace(BACKGROUND, picks)
        .replace(
            "<background-traits>I always have a plan.</background-traits>",
            &format!("<background-traits>{traits}</background-traits>"),
        )
        .replace(
            "<background-ideals>Tradition.</background-ideals>",
            &format!("<background-ideals>{ideals}</background-ideals>"),
        )
}

#[test]
fn saved_text_that_repeats_the_picks_is_not_kept() {
    let Some(engine) = common::engine() else {
        eprintln!("SKIPPED: fixtures/aurora-xml not found");
        return;
    };
    let xml = file(&format!("{TRAIT_1}\r\n{TRAIT_4}"), IDEAL_1);
    let c = import_dnd5e(engine, &xml).expect("import").character;
    let p = &c.details.personality;
    assert_eq!((p.traits.as_str(), p.ideals.as_str()), ("", ""));
    assert_eq!(p.bonds, "I owe my mentor.");
    assert_eq!(p.trinket, "A lucky coin.");
    let shown = p.shown(&background_characteristics(&engine.derive(&c.build)));
    assert_eq!(shown.traits, format!("{TRAIT_1}\n{TRAIT_4}"));
    assert_eq!(shown.ideals, IDEAL_1);
}

#[test]
fn text_the_user_wrote_is_kept() {
    let Some(engine) = common::engine() else {
        eprintln!("SKIPPED: fixtures/aurora-xml not found");
        return;
    };
    let c = import_dnd5e(engine, &file("I always have a plan.", "Tradition, mostly."))
        .expect("import")
        .character;
    let p = &c.details.personality;
    assert_eq!(p.traits, "I always have a plan.");
    assert_eq!(p.ideals, "Tradition, mostly.");
}
