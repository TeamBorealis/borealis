//! GitHub #124: feats from Aurora-format content in the SRD 5.2.1 feat choices, and the other way
//! round. Aurora-format 2024 feats are tagged `Origin`, `General`, `Epic Boon` and `Fighting
//! Style`, the SRD choices look for `Origin Feat`, `General Feat`, ...; each name now stands for
//! the other. Decision (user, 2026-12-21; R4, ruleset-profile-design §7): a feat tagged Origin
//! fills Origin feat choices (the Human's Versatile, a background's feat), a feat tagged General
//! fills General feat choices (Ability Score Improvement, level 4 and up), and a 2014 feat in a
//! 2024 character is a General feat (level 4+ added to its prerequisites), never an Origin one.
//! The XML is a synthetic fixture (invented names and text), converted as an import is.

use borealis_content::{ContentFile, ContentStoreBuilder, PackOrigin, Ruleset};
use borealis_engine::commands::{self, slot_key};
use borealis_engine::snapshot::{CharacterSnapshot, SlotSnapshot};
use borealis_engine::state::{CharacterState, Choice};
use borealis_engine::Engine;
use borealis_migrate::{convert_xml, Document};
use std::path::Path;
use std::sync::OnceLock;

const LEVEL1: &str = "ID_LEVEL_1";
const SRD_ORIGIN: &str = "ID_2024_FEAT_ALERT";
const SRD_ASI: &str = "ID_2024_FEAT_ABILITY_SCORE_IMPROVEMENT";
const ORIGIN_24: &str = "ID_T_124_FEAT_LUCKY_STAR";
const GENERAL_24: &str = "ID_T_124_FEAT_IRON_GRIP";
const BOON_24: &str = "ID_T_124_FEAT_BOON_OF_ECHOES";
const STYLE_24: &str = "ID_T_124_FEAT_SPINNING_GUARD";
const BACKGROUND_24: &str = "ID_T_124_BACKGROUND_WANDERER";
const PLAIN_14: &str = "ID_T_124_FEAT_QUICK_HANDS";
const STRONG_14: &str = "ID_T_124_FEAT_HEAVY_SWING";
const LEVELED_14: &str = "ID_T_124_FEAT_LATE_BLOOM";

fn converted(xml: &str, name: &str, ruleset: Ruleset) -> ContentFile {
    let conv = convert_xml(xml, name);
    let Some(Document::Content(mut file)) = conv.document else {
        panic!("converted: {:?}", conv.issues)
    };
    file.ruleset = Some(ruleset);
    file
}

/// 2024 feats tagged the Aurora way, and a background whose choices name those tags.
fn aurora_2024() -> ContentFile {
    let xml = format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<elements>
  <element name="Lucky Star" type="Feat" source="Test Handbook 2024" id="{ORIGIN_24}">
    <supports>Origin</supports>
    <description><p>Synthetic.</p></description>
  </element>
  <element name="Iron Grip" type="Feat" source="Test Handbook 2024" id="{GENERAL_24}">
    <supports>General</supports>
    <prerequisite>Level 4+</prerequisite>
    <requirements>[level:4]</requirements>
    <description><p>Synthetic.</p></description>
  </element>
  <element name="Boon of Echoes" type="Feat" source="Test Handbook 2024" id="{BOON_24}">
    <supports>Epic Boon</supports>
    <prerequisite>Level 19+</prerequisite>
    <requirements>[level:19]</requirements>
    <description><p>Synthetic.</p></description>
  </element>
  <element name="Spinning Guard" type="Feat" source="Test Handbook 2024" id="{STYLE_24}">
    <supports>Fighting Style</supports>
    <description><p>Synthetic.</p></description>
  </element>
  <element name="Wanderer" type="Background" source="Test Handbook 2024" id="{BACKGROUND_24}">
    <description><p>Synthetic.</p></description>
    <rules>
      <select type="Feat" name="Wanderer Origin Feat" supports="Origin" />
      <select type="Feat" name="Wanderer General Feat" supports="General" />
    </rules>
  </element>
</elements>"#
    );
    converted(&xml, "aurora-2024.xml", Ruleset::Dnd2024)
}

/// 2014 feats: no category tag; one with an ability prerequisite, one with its own level.
fn aurora_2014() -> ContentFile {
    let xml = format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<elements>
  <element name="Quick Hands" type="Feat" source="Test Handbook" id="{PLAIN_14}">
    <description><p>Synthetic.</p></description>
  </element>
  <element name="Heavy Swing" type="Feat" source="Test Handbook" id="{STRONG_14}">
    <prerequisite>Strength 13 or higher</prerequisite>
    <requirements>[str:13]</requirements>
    <description><p>Synthetic.</p></description>
  </element>
  <element name="Late Bloom" type="Feat" source="Test Handbook" id="{LEVELED_14}">
    <prerequisite>8th level</prerequisite>
    <requirements>[level:8]</requirements>
    <description><p>Synthetic.</p></description>
  </element>
</elements>"#
    );
    converted(&xml, "aurora-2014.xml", Ruleset::Dnd2014)
}

fn engine() -> &'static Engine {
    static E: OnceLock<Engine> = OnceLock::new();
    E.get_or_init(|| {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
        let mut b = ContentStoreBuilder::new();
        for pack in ["core", "srd-5.1", "srd-5.2.1"] {
            b = b.add_pack_dir(&root.join(pack)).expect("bundled pack");
        }
        b = b.add_file("aurora-2014.json", PackOrigin::Custom, aurora_2014());
        b = b.add_file("aurora-2024.json", PackOrigin::Custom, aurora_2024());
        Engine::new(&b.build())
    })
}

fn select(s: &CharacterState, owner: &str, name: &str, id: &str) -> CharacterState {
    let e = engine();
    let key = slot_key(&e.derive(s), owner, name, 1).unwrap_or_else(|| panic!("{owner}/{name}"));
    commands::select(e, s, &key, Choice::Element(id.into()))
        .unwrap_or_else(|err| panic!("select {id}: {err}"))
        .state
}

/// A 2024 human fighter with the synthetic background at `level`, Strength `strength`.
fn hero(level: u32, strength: i32) -> CharacterState {
    let e = engine();
    let mut s = commands::new_character(e, Ruleset::Dnd2024);
    s = select(&s, LEVEL1, "Race", "ID_2024_SPECIES_HUMAN");
    s = select(&s, LEVEL1, "Class", "ID_2024_CLASS_FIGHTER");
    s = select(&s, LEVEL1, "Background", BACKGROUND_24);
    s.abilities.base = [strength, 14, 14, 10, 12, 8];
    while s.level() < level {
        s = commands::level_up_main(e, &s, None)
            .expect("level up")
            .state;
    }
    s
}

fn slot<'a>(snap: &'a CharacterSnapshot, name: &str) -> &'a SlotSnapshot {
    snap.slots
        .iter()
        .find(|x| x.name == name)
        .unwrap_or_else(|| panic!("slot {name}"))
}

fn offered(slot: &SlotSnapshot) -> Vec<&str> {
    slot.options.iter().map(|o| o.id.as_str()).collect()
}

#[test]
fn origin_choices_offer_origin_feats_from_either_tag_and_nothing_else() {
    let snap = engine().derive(&hero(1, 10));
    for name in ["Versatile", "Wanderer Origin Feat"] {
        let ids = offered(slot(&snap, name));
        assert!(
            ids.contains(&SRD_ORIGIN),
            "{name}: SRD Origin feat: {ids:?}"
        );
        assert!(
            ids.contains(&ORIGIN_24),
            "{name}: Origin-tagged feat: {ids:?}"
        );
        for not in [GENERAL_24, BOON_24, STYLE_24, PLAIN_14, STRONG_14, SRD_ASI] {
            assert!(!ids.contains(&not), "{name} offers {not}: {ids:?}");
        }
    }
    let ids = offered(slot(&snap, "Fighting Style (Fighter)"));
    assert!(ids.contains(&"ID_2024_FEAT_ARCHERY"), "{ids:?}");
    assert!(
        ids.contains(&STYLE_24),
        "Fighting Style-tagged feat: {ids:?}"
    );
    assert!(!ids.contains(&ORIGIN_24), "{ids:?}");
}

#[test]
fn the_level_4_feat_choice_offers_general_feats_from_either_tag_and_2014_feats() {
    let snap = engine().derive(&hero(4, 14));
    let ids = offered(slot(&snap, "Ability Score Improvement (Fighter 4)"));
    for id in [
        SRD_ASI, SRD_ORIGIN, GENERAL_24, ORIGIN_24, PLAIN_14, STRONG_14,
    ] {
        assert!(ids.contains(&id), "{id}: {ids:?}");
    }
    for not in [BOON_24, STYLE_24, LEVELED_14] {
        assert!(!ids.contains(&not), "{not}: {ids:?}");
    }
    // the Aurora-format General choice offers the SRD General feats too
    let ids = offered(slot(&snap, "Wanderer General Feat"));
    for id in [SRD_ASI, GENERAL_24, PLAIN_14] {
        assert!(ids.contains(&id), "Wanderer General Feat: {id}: {ids:?}");
    }
}

#[test]
fn a_2014_feat_keeps_its_own_prerequisites() {
    let ids_at = |level: u32, strength: i32| -> Vec<String> {
        let snap = engine().derive(&hero(level, strength));
        offered(slot(
            &snap,
            &format!("Ability Score Improvement (Fighter {level})"),
        ))
        .into_iter()
        .map(String::from)
        .collect()
    };
    let weak = ids_at(4, 8);
    assert!(
        !weak.iter().any(|i| i == STRONG_14),
        "Strength 13: {weak:?}"
    );
    assert!(weak.iter().any(|i| i == PLAIN_14));
    let eight = ids_at(8, 14);
    assert!(
        eight.iter().any(|i| i == LEVELED_14),
        "its own 8th level: {eight:?}"
    );
}

#[test]
fn a_2014_feat_is_a_general_feat_from_level_4() {
    // a General choice below level 4 offers no 2014 feat (nor a General feat of either tag)
    let snap = engine().derive(&hero(1, 14));
    let ids = offered(slot(&snap, "Wanderer General Feat"));
    for not in [PLAIN_14, STRONG_14, GENERAL_24, SRD_ASI] {
        assert!(!ids.contains(&not), "level 1 offers {not}: {ids:?}");
    }

    // picked at level 4, the compatibility report says how it was adapted
    let s = select(
        &hero(4, 14),
        "ID_2024_CLASS_FEATURE_FIGHTER_ABILITY_SCORE_IMPROVEMENT",
        "Ability Score Improvement (Fighter 4)",
        PLAIN_14,
    );
    let snap = engine().derive(&s);
    assert!(snap.has_element(PLAIN_14));
    let entry = snap
        .compatibility
        .entries
        .iter()
        .find(|c| c.element.id == PLAIN_14)
        .expect("compatibility entry");
    assert!(entry.converted, "{entry:?}");
    assert!(
        entry.notes.iter().any(|n| n.contains("General feat")),
        "{entry:?}"
    );
}
