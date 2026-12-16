//! A 2024 species from an Aurora-format legacy content pack (GitHub #115, #117), in the shape such
//! packs write it: the species grants Common and a two-language choice itself, keeps a racial
//! ability score choice for when no background gives the increase
//! (`!ID_INTERNAL_GRANTS_BACKGROUND_ASI`), has a customized-language branch behind an `Option`, and
//! its lineage grants a level 3 spell as a plain `<grant type="Spell" level="3"/>` whose
//! "once per Long Rest" use lives only in the trait's text. Synthetic content with invented names.

use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use borealis_lib::content_dto::ImportPackRequest;
use borealis_lib::content_packs::NullSink;
use borealis_lib::dto::{
    AbilityMethodDto, CharacterSnapshot, NewCharacterRequest, OptionsPatch, Ruleset,
};
use borealis_lib::state::{AppPaths, AppState};
use std::path::PathBuf;

const PACK_XML: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<elements>
  <info><name>Test Legacy Origins</name>
    <update version="1.0.0"><file name="test-legacy-origins.xml" url="https://example.invalid/test-legacy-origins.xml"/></update>
  </info>
  <element name="Test Legacy Origins" type="Source" source="Core" id="ID_TEST_SOURCE_LEGACY_ORIGINS">
    <setters>
      <set name="abbreviation">TLO</set>
      <set name="url">https://example.invalid</set>
      <set name="information">D&amp;D 5.5e. Invented test content.</set>
    </setters>
  </element>
  <element name="Custom Tongues" type="Option" source="Test Legacy Origins" id="ID_TEST_OPTION_CUSTOM_TONGUES">
    <description><p>Replace the languages of your species with others.</p></description>
  </element>
  <element name="Race Glimmerfolk" type="Grants" source="Internal" id="ID_TEST_INTERNAL_GRANT_RACE_GLIMMERFOLK" />
  <element name="Glimmerfolk" type="Race" source="Test Legacy Origins" id="ID_TEST_RACE_GLIMMERFOLK">
    <description><p>A folk of the glimmering woods.</p></description>
    <sheet display="false" />
    <rules>
      <grant type="Grants" id="ID_TEST_INTERNAL_GRANT_RACE_GLIMMERFOLK" />
      <select type="Ability Score Improvement" name="Ability Score Improvement Option (Glimmerfolk)" supports="Custom Ability Score Improvement Option" requirements="!ID_INTERNAL_GRANTS_BACKGROUND_ASI" />
      <grant type="Size" id="ID_SIZE_MEDIUM" />
      <stat name="innate speed" value="30" bonus="base" />
      <grant type="Language" id="ID_LANGUAGE_COMMON" requirements="!ID_TEST_OPTION_CUSTOM_TONGUES" />
      <select type="Language" name="Language (Glimmerfolk)" supports="Standard" number="2" requirements="!ID_TEST_OPTION_CUSTOM_TONGUES" />
      <select type="Language" name="Customized Language (Glimmerfolk)" supports="Standard" number="3" requirements="ID_TEST_OPTION_CUSTOM_TONGUES" />
      <grant type="Racial Trait" id="ID_TEST_RACIAL_TRAIT_GLIMMER_LINEAGE" />
    </rules>
  </element>
  <element name="Glimmer Lineage" type="Racial Trait" source="Test Legacy Origins" id="ID_TEST_RACIAL_TRAIT_GLIMMER_LINEAGE">
    <description><p>Choose a lineage. At level 3 you learn a spell you can cast once without a spell slot, regaining that use when you finish a Long Rest.</p></description>
    <sheet display="false" />
    <rules>
      <select type="Racial Trait" name="Glimmer Lineage" supports="Glimmer Lineage Test" />
    </rules>
  </element>
  <element name="Moss Glimmer" type="Racial Trait" source="Test Legacy Origins" id="ID_TEST_RACIAL_TRAIT_MOSS_GLIMMER">
    <supports>Glimmer Lineage Test</supports>
    <description><p>You learn the Druidcraft cantrip, and the Longstrider spell at level 3.</p></description>
    <sheet display="false" />
    <rules>
      <select type="Racial Trait" name="Spellcasting Ability (Glimmer Lineage)" supports="ID_TEST_RACIAL_TRAIT_MOSS_GLIMMER_WISDOM" />
    </rules>
  </element>
  <element name="Wisdom" type="Racial Trait" source="Test Legacy Origins" id="ID_TEST_RACIAL_TRAIT_MOSS_GLIMMER_WISDOM">
    <description><p>Wisdom is your spellcasting ability for the spells you cast with this trait.</p></description>
    <sheet alt="Glimmer Lineage (Moss)">
      <description>You know the Druidcraft cantrip. Wisdom is your spellcasting ability for it.</description>
      <description level="3">You know the Druidcraft cantrip, and you can cast the Longstrider spell once per Long Rest. Wisdom is your spellcasting ability for the spells you cast with this trait. You can also cast this spell using any spell slots you have of the appropriate level.</description>
    </sheet>
    <rules>
      <grant type="Spell" id="ID_2024_SPELL_DRUIDCRAFT" />
      <grant type="Spell" id="ID_2024_SPELL_LONGSTRIDER" level="3" />
    </rules>
  </element>
</elements>"#;

const SPECIES: &str = "ID_TEST_RACE_GLIMMERFOLK";
const SAGE: &str = "ID_2024_BACKGROUND_SAGE";
const FIGHTER: &str = "ID_2024_CLASS_FIGHTER";

fn app() -> (tempfile::TempDir, AppState) {
    borealis_engine::invariants::enable_for_thread();
    let dir = tempfile::tempdir().expect("temp dir");
    let paths = AppPaths {
        content_root: PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../content"),
        data: dir.path().to_path_buf(),
    };
    let app = AppState::new(paths).expect("state");
    let request = ImportPackRequest {
        file_name: "test-legacy-origins.xml".into(),
        content_base64: STANDARD.encode(PACK_XML),
        format: None,
    };
    app.import_pack(&request, &NullSink).expect("import");
    (dir, app)
}

fn slot_id(s: &CharacterSnapshot, title: &str) -> String {
    s.slots
        .iter()
        .find(|x| x.title == title)
        .unwrap_or_else(|| panic!("no slot {title}"))
        .id
        .clone()
}

fn titles(s: &CharacterSnapshot) -> Vec<String> {
    s.slots.iter().map(|x| x.title.clone()).collect()
}

/// A 2024 Glimmerfolk (Moss, Wisdom) Fighter with the built-in Sage background, at `level`.
fn glimmer_fighter(app: &AppState, level: u32) -> CharacterSnapshot {
    let request = NewCharacterRequest {
        name: "Thistle".into(),
        ruleset: Ruleset::Dnd2024,
        starting_level: 1,
        gender: "f".into(),
        ability_method: AbilityMethodDto::PointBuy,
        options: OptionsPatch::default(),
        portrait: None,
        group: None,
    };
    let s = app
        .create_character(Ruleset::Dnd2024, &request)
        .expect("create");
    let id = s.id.clone();
    let s = app
        .apply_selection(&id, &slot_id(&s, "Race"), SPECIES)
        .expect("species");
    let s = app
        .apply_selection(&id, &slot_id(&s, "Background"), SAGE)
        .expect("background");
    let s = app
        .apply_selection(&id, &slot_id(&s, "Class"), FIGHTER)
        .expect("class");
    let s = app
        .apply_selection(
            &id,
            &slot_id(&s, "Glimmer Lineage"),
            "ID_TEST_RACIAL_TRAIT_MOSS_GLIMMER",
        )
        .expect("lineage");
    let mut s = app
        .apply_selection(
            &id,
            &slot_id(&s, "Spellcasting Ability (Glimmer Lineage)"),
            "ID_TEST_RACIAL_TRAIT_MOSS_GLIMMER_WISDOM",
        )
        .expect("ability");
    for _ in 1..level {
        s = app.level_up(&id, "main").expect("level up");
    }
    s
}

#[test]
fn a_legacy_2024_species_offers_its_own_two_languages_only() {
    // #115: the 2024 creation step (Common + two Standard languages) came on top of the species'
    // own Common + two choices, so the Languages tab asked for four.
    let (_d, app) = app();
    let s = glimmer_fighter(&app, 1);
    let language_slots: Vec<String> = s
        .slots
        .iter()
        .filter(|x| x.element_type == "language")
        .map(|x| x.title.clone())
        .collect();
    assert_eq!(
        language_slots,
        vec!["Language (Glimmerfolk)", "Language (Glimmerfolk)"],
        "{:?}",
        titles(&s)
    );
}

#[test]
fn a_built_in_2024_background_switches_off_the_species_ability_choice() {
    // #115: the built-in 2024 background gives the ability score increase, so the species'
    // racial choice (kept for when no background gives one) does not apply.
    let (_d, app) = app();
    let s = glimmer_fighter(&app, 1);
    let t = titles(&s);
    assert!(t.iter().any(|x| x == "Ability Scores (Sage)"), "{t:?}");
    assert!(
        !t.iter()
            .any(|x| x == "Ability Score Improvement Option (Glimmerfolk)"),
        "{t:?}"
    );
}

#[test]
fn the_species_description_lists_only_what_a_2024_character_gets() {
    // #115: the description's Grants list showed the racial ability score choice and the
    // customized-language branch (an option that is off) next to the 2024 traits.
    let (_d, app) = app();
    let el = app.get_element(SPECIES).expect("species");
    let names: Vec<&str> = el.grants.iter().map(|g| g.name.as_str()).collect();
    assert!(names.contains(&"Common"), "{names:?}");
    assert!(
        names.contains(&"Choose 2: Language (Glimmerfolk)"),
        "{names:?}"
    );
    assert!(names.contains(&"Glimmer Lineage"), "{names:?}");
    for hidden in [
        "Choose 1: Ability Score Improvement Option (Glimmerfolk)",
        "Choose 3: Customized Language (Glimmerfolk)",
        "Race Glimmerfolk",
    ] {
        assert!(!names.contains(&hidden), "{hidden} in {names:?}");
    }
}
