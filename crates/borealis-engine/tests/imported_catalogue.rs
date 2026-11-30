//! #80: Aurora content that redefines the bundled catalogue (skills, tools, armor, weapons,
//! languages) under the bundled ids, for both editions at once, keeps that catalogue usable by
//! 2014 and 2024 characters. Aurora's current core content ships such a book: its elements
//! replace Aurora's own skill, tool, armor, weapon and language elements so that both the 2014
//! and the 2024 books use them. Imported, the book was tagged 2014, so a 2024 character lost its
//! "Additional Proficiency" and "Additional Language" proxies, and the skills dropped out of its
//! new picks.

use borealis_content::{ContentStoreBuilder, PackOrigin, Ruleset};
use borealis_engine::Engine;
use borealis_migrate::{convert_xml, Document};
use std::path::Path;

/// A synthetic book in the shape of Aurora's: a `Source` and two catalogue elements that replace
/// the bundled ones (same ids), imported as 2014 content (what the importer tagged it).
const XML: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<elements>
  <element name="Shared Basics" type="Source" source="Core" id="ID_SOURCE_SHARED_BASICS">
    <description><p>Shared elements.</p></description>
    <setters><set name="abbreviation">SB</set></setters>
  </element>
  <element name="Stealth" type="Proficiency" source="Shared Basics" id="ID_PROFICIENCY_SKILL_STEALTH">
    <supports>Skill,Dexterity,ID_PROFICIENCY_SKILL</supports>
    <description><p>Synthetic.</p></description>
    <rules><stat name="stealth:proficiency" value="proficiency" bonus="proficiency" /></rules>
  </element>
  <element name="Common" type="Language" source="Shared Basics" id="ID_LANGUAGE_COMMON">
    <supports>Standard</supports>
    <description><p>Synthetic.</p></description>
  </element>
</elements>"#;

fn engine() -> Engine {
    let conv = convert_xml(XML, "shared.xml");
    let Some(Document::Content(mut file)) = conv.document else {
        panic!("converted: {:?}", conv.issues)
    };
    file.ruleset = Some(Ruleset::Dnd2014);
    let core = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/core");
    let store = ContentStoreBuilder::new()
        .add_pack_dir(&core)
        .expect("core pack")
        .add_file("shared.json", PackOrigin::Custom, file)
        .build();
    Engine::new(&store)
}

#[test]
fn a_2024_character_lists_the_catalogue_proxies_an_import_replaced() {
    let engine = engine();
    for ruleset in [Ruleset::Dnd2014, Ruleset::Dnd2024] {
        let uni = engine.universe(ruleset);
        for (category, id) in [
            (
                "Additional Proficiency",
                "ID_SB_INTERNAL_ITEM_PROFICIENCY_PROXY_PROFICIENCY_SKILL_STEALTH",
            ),
            (
                "Additional Language",
                "ID_SB_INTERNAL_ITEM_LANGUAGE_PROXY_LANGUAGE_COMMON",
            ),
        ] {
            let proxy = uni
                .proxies()
                .in_category(category)
                .find(|p| p.id == id)
                .unwrap_or_else(|| panic!("{id} listed for {ruleset:?}"));
            // the equipment screen admits a proxy whose target's ruleset fits the character's
            assert!(
                proxy.ruleset.is_none_or(|r| r.compatible_with(ruleset)),
                "{id} for {ruleset:?}: {:?}",
                proxy.ruleset
            );
            assert_eq!(proxy.source, "Shared Basics");
        }
    }
}

#[test]
fn a_replaced_catalogue_element_stays_native_to_both_editions() {
    let engine = engine();
    for ruleset in [Ruleset::Dnd2014, Ruleset::Dnd2024] {
        let uni = engine.universe(ruleset);
        for id in ["ID_PROFICIENCY_SKILL_STEALTH", "ID_LANGUAGE_COMMON"] {
            let el = uni.get(id).unwrap_or_else(|| panic!("{id}"));
            assert_eq!(
                el.el.source, "Shared Basics",
                "{id}: the import's definition"
            );
            assert!(
                !el.edition.is_foreign(),
                "{id} is offered to {ruleset:?} characters"
            );
        }
    }
}
