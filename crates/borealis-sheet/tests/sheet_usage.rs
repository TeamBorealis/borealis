//! GitHub #129: a feature's `<sheet usage="...">` (and `action="..."`) prints with the feature,
//! as Aurora prints it: `(Action—Usage)`, or `(Usage)` alone, before the sheet text, with
//! `{{stat}}` placeholders replaced like the text's. A description entry's own usage or action
//! replaces the element's from its level on.
//!
//! The SRD 5.1 Fighter's Second Wind, and made-up content in Aurora's XML shape converted as an
//! import is.

mod common;

use borealis_character::Character;
use borealis_content::{ContentFile, ContentStoreBuilder, PackOrigin, Ruleset};
use borealis_engine::commands::{self, slot_key};
use borealis_engine::state::CharacterState;
use borealis_engine::{CharacterSnapshot, Choice, Engine};
use borealis_migrate::{convert_xml, Document};
use borealis_sheet::model_types::{FeatureData, SpellFactsMap};
use borealis_sheet::{render_html, sheet_data, SheetOptions};
use std::path::Path;

fn content() -> ContentFile {
    let xml = r#"<?xml version="1.0" encoding="utf-8"?>
<elements>
  <element name="Test Book" type="Source" source="Core" id="ID_SOURCE_TEST_BOOK">
    <setters><set name="abbreviation">TB</set></setters>
  </element>
  <element name="Testfolk" type="Race" source="Test Book" id="ID_TB_RACE_TESTFOLK">
    <description><p>Synthetic.</p></description>
    <sheet display="false" />
    <rules>
      <grant type="Racial Trait" id="ID_TB_RACIAL_TRAIT_SPARK" />
      <grant type="Racial Trait" id="ID_TB_RACIAL_TRAIT_KEEN" />
      <grant type="Racial Trait" id="ID_TB_RACIAL_TRAIT_DART" />
      <grant type="Racial Trait" id="ID_TB_RACIAL_TRAIT_PLAIN" />
      <stat name="spark:uses" value="2" />
    </rules>
  </element>
  <element name="Spark" type="Racial Trait" source="Test Book" id="ID_TB_RACIAL_TRAIT_SPARK">
    <description><p>You throw a spark.</p></description>
    <sheet usage="{{spark:uses}}/Long Rest" action="Bonus Action">
      <description>You throw a spark.</description>
      <description level="3" usage="Unlimited">You throw a bright spark.</description>
    </sheet>
  </element>
  <element name="Keen" type="Racial Trait" source="Test Book" id="ID_TB_RACIAL_TRAIT_KEEN">
    <description><p>You notice things.</p></description>
    <sheet usage="1/Short Rest"><description>You notice things.</description></sheet>
  </element>
  <element name="Dart" type="Racial Trait" source="Test Book" id="ID_TB_RACIAL_TRAIT_DART">
    <description><p>You dart away.</p></description>
    <sheet><description action="Reaction">You dart away.</description></sheet>
  </element>
  <element name="Plain" type="Racial Trait" source="Test Book" id="ID_TB_RACIAL_TRAIT_PLAIN">
    <description><p>You blend in.</p></description>
    <sheet><description>You blend in.</description></sheet>
  </element>
</elements>"#;
    let conv = convert_xml(xml, "usage-129.xml");
    let Some(Document::Content(mut file)) = conv.document else {
        panic!("converted: {:?}", conv.issues)
    };
    file.ruleset = Some(Ruleset::Dnd2014);
    file
}

fn engine() -> Engine {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let store = ContentStoreBuilder::new()
        .add_pack_dir(&root.join("core"))
        .and_then(|b| b.add_pack_dir(&root.join("srd-5.1")))
        .expect("bundled packs load")
        .add_file("usage-129.json", PackOrigin::Custom, content())
        .build();
    Engine::new(&store)
}

/// A fighter of `race` at `level`.
fn fighter(race: &str, level: u32) -> (Character, CharacterSnapshot) {
    let e = engine();
    let mut s: CharacterState = commands::new_character(&e, Ruleset::Dnd2014);
    s.abilities.base = [15, 14, 13, 10, 12, 8];
    for (rule, id) in [("Race", race), ("Class", "ID_WOTC_PHB_CLASS_FIGHTER")] {
        let key = slot_key(&e.derive(&s), "ID_LEVEL_1", rule, 1).expect(rule);
        s = commands::select(&e, &s, &key, Choice::Element(id.into()))
            .expect("select")
            .state;
    }
    while s.level() < level {
        s = commands::level_up_main(&e, &s, None).unwrap().state;
    }
    let snap = e.derive(&s);
    let mut c = Character::new("Tess Brand");
    c.build = s;
    (c, snap)
}

fn feature(c: &Character, snap: &CharacterSnapshot, name: &str) -> FeatureData {
    sheet_data(c, snap, &SpellFactsMap::new())
        .features
        .into_iter()
        .find(|f| f.name == name)
        .unwrap_or_else(|| panic!("{name} not on the sheet"))
}

#[test]
fn second_wind_prints_its_action_and_usage() {
    let (c, snap) = fighter("ID_RACE_HUMAN", 1);
    let f = feature(&c, &snap, "Second Wind");
    assert_eq!(
        f.text,
        "(Bonus Action\u{2014}1/Short Rest) You regain 1d10+1 hit points."
    );
    assert!(f.summary.starts_with("(Bonus Action\u{2014}1/Short Rest) "));
    let html = render_html(&c, &snap, &SheetOptions::default()).unwrap();
    assert!(html.contains("Bonus Action\u{2014}1/Short Rest"));
}

#[test]
fn usage_placeholders_are_replaced_like_the_text() {
    let (c, snap) = fighter("ID_TB_RACE_TESTFOLK", 1);
    assert_eq!(
        feature(&c, &snap, "Spark").text,
        "(Bonus Action\u{2014}2/Long Rest) You throw a spark."
    );
}

#[test]
fn a_level_entry_usage_replaces_the_element_usage() {
    let (c, snap) = fighter("ID_TB_RACE_TESTFOLK", 3);
    assert_eq!(
        feature(&c, &snap, "Spark").text,
        "(Bonus Action\u{2014}Unlimited) You throw a bright spark."
    );
}

#[test]
fn usage_or_action_alone_prints_alone() {
    let (c, snap) = fighter("ID_TB_RACE_TESTFOLK", 1);
    assert_eq!(
        feature(&c, &snap, "Keen").text,
        "(1/Short Rest) You notice things."
    );
    assert_eq!(feature(&c, &snap, "Dart").text, "(Reaction) You dart away.");
}

#[test]
fn a_feature_without_usage_or_action_prints_its_text_alone() {
    let (c, snap) = fighter("ID_TB_RACE_TESTFOLK", 1);
    assert_eq!(feature(&c, &snap, "Plain").text, "You blend in.");
}
