//! Which edition an imported Aurora `.dnd5e` character is built in. Aurora's file names no
//! edition, so the character's defining choices decide: its class first, then its subclass,
//! species and background. The many shared proficiency, language and item elements a character
//! registers never decide, whatever edition their book is tagged with.
//! Bundled core + SRD 5.1 + SRD 5.2.1 packs; synthetic characters (not user files).

use borealis_character::import_dnd5e;
use borealis_content::{ContentStoreBuilder, Ruleset};
use borealis_engine::Engine;
use std::path::Path;
use std::sync::OnceLock;

const PALADIN_24: &str = "ID_2024_CLASS_PALADIN";
const GOLIATH_24: &str = "ID_2024_SPECIES_GOLIATH";
const SOLDIER_24: &str = "ID_2024_BACKGROUND_SOLDIER";
const FIGHTER_14: &str = "ID_WOTC_PHB_CLASS_FIGHTER";
const HUMAN_14: &str = "ID_RACE_HUMAN";
const ACOLYTE_14: &str = "ID_BACKGROUND_ACOLYTE";
/// Elements of a 2014 book registered alongside the defining choices: they outnumber them, as
/// the shared catalogue elements of a book tagged 2014 do in a real character.
const OTHER_14: [&str; 4] = [
    "ID_PHB_FEAT_GRAPPLER",
    "ID_BACKGROUND_FEATURE_SHELTER_OF_THE_FAITHFUL",
    "ID_WOTC_PHB_MULTICLASS_PALADIN",
    "ID_WOTC_PHB_MULTICLASS_FIGHTER",
];

fn engine() -> &'static Engine {
    static ENGINE: OnceLock<Engine> = OnceLock::new();
    ENGINE.get_or_init(|| {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
        let store = ContentStoreBuilder::new()
            .add_pack_dir(&root.join("core"))
            .and_then(|b| b.add_pack_dir(&root.join("srd-5.1")))
            .and_then(|b| b.add_pack_dir(&root.join("srd-5.2.1")))
            .expect("bundled packs")
            .build();
        Engine::new(&store)
    })
}

/// A level 1 character file with the given species, class and background (empty = not chosen).
fn character_file(species: &str, class: &str, background: &str) -> String {
    let slot = |ty: &str, id: &str| {
        if id.is_empty() {
            String::new()
        } else {
            format!(r#"<element type="{ty}" name="{ty}" requiredLevel="1" registered="{id}" />"#)
        }
    };
    let sum: String = [
        ("Race", species),
        ("Class", class),
        ("Background", background),
    ]
    .into_iter()
    .filter(|(_, id)| !id.is_empty())
    .chain(OTHER_14.iter().map(|id| ("Feat", *id)))
    .chain([
        ("Proficiency", "ID_PROFICIENCY_SKILL_ATHLETICS"),
        ("Language", "ID_LANGUAGE_COMMON"),
    ])
    .map(|(ty, id)| format!(r#"<element type="{ty}" id="{id}" />"#))
    .collect();
    format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<character version="1.0.3" preview="false">
  <display-properties><name>Edition Test</name><level>1</level></display-properties>
  <build>
    <abilities><strength>15</strength><dexterity>10</dexterity><constitution>14</constitution><intelligence>8</intelligence><wisdom>12</wisdom><charisma>13</charisma></abilities>
    <elements>
      <element type="Option" name="Feats" id="ID_INTERNAL_OPTION_ALLOW_FEATS" />
      <element type="Level" name="1" id="ID_LEVEL_1">
        {}
        {}
        {}
      </element>
    </elements>
    <sum>{sum}</sum>
  </build>
</character>"#,
        slot("Race", species),
        slot("Class", class),
        slot("Background", background),
    )
}

fn import(species: &str, class: &str, background: &str) -> borealis_character::ImportOutcome {
    import_dnd5e(engine(), &character_file(species, class, background)).expect("import")
}

#[test]
fn a_2024_class_species_and_background_import_as_a_2024_character() {
    let out = import(GOLIATH_24, PALADIN_24, SOLDIER_24);
    assert_eq!(out.character.ruleset(), Ruleset::Dnd2024);
    let snap = engine().derive(&out.character.build);
    assert_eq!(snap.ruleset, Ruleset::Dnd2024);
    assert!(
        snap.classes
            .iter()
            .any(|c| c.class.as_ref().is_some_and(|e| e.id == PALADIN_24)),
        "the 2024 class is the character's class: {:?}",
        snap.classes
    );
    assert!(
        out.report
            .invalid_selections
            .iter()
            .all(|s| !s.contains(PALADIN_24) && !s.contains(GOLIATH_24)),
        "{:?}",
        out.report.invalid_selections
    );
}

#[test]
fn a_2014_class_imports_as_a_2014_character() {
    let out = import(HUMAN_14, FIGHTER_14, ACOLYTE_14);
    assert_eq!(out.character.ruleset(), Ruleset::Dnd2014);
}

#[test]
fn the_class_decides_over_a_species_and_background_of_the_other_edition() {
    // a 2014 character may use a 2024 species and background (IM8), never a 2024 class (R4)
    assert_eq!(
        import(GOLIATH_24, FIGHTER_14, SOLDIER_24)
            .character
            .ruleset(),
        Ruleset::Dnd2014
    );
    assert_eq!(
        import(HUMAN_14, PALADIN_24, ACOLYTE_14).character.ruleset(),
        Ruleset::Dnd2024
    );
}

#[test]
fn without_a_class_the_species_then_the_background_decide() {
    assert_eq!(
        import(GOLIATH_24, "", ACOLYTE_14).character.ruleset(),
        Ruleset::Dnd2024
    );
    assert_eq!(
        import("", "", SOLDIER_24).character.ruleset(),
        Ruleset::Dnd2024
    );
}

#[test]
fn a_character_without_edition_specific_choices_stays_2014() {
    assert_eq!(import("", "", "").character.ruleset(), Ruleset::Dnd2014);
    // an id no installed file defines decides nothing
    assert_eq!(
        import("", "ID_HOMEBREW_CLASS_NOT_INSTALLED", "")
            .character
            .ruleset(),
        Ruleset::Dnd2014
    );
}
