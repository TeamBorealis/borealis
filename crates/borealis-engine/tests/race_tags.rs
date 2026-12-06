//! GitHub #94: a race that grants an Aurora race tag no loaded pack defines
//! (`ID_INTERNAL_GRANT_RACE_<NAME>`) gets the tag without a missing-element warning, and content
//! that requires the tag is available to that race only.

use borealis_content::{ContentFile, ContentStore, ContentStoreBuilder, PackOrigin, Ruleset};
use borealis_engine::commands::{self, slot_key};
use borealis_engine::diag::code;
use borealis_engine::state::{CharacterState, Choice};
use borealis_engine::Engine;
use serde_json::json;
use std::path::Path;

const FIGHTER: &str = "ID_WOTC_PHB_CLASS_FIGHTER";
const TAG: &str = "ID_INTERNAL_GRANT_RACE_GLIMMERFOLK";
const GLIMMER_BACKGROUND: &str = "ID_T_BACKGROUND_GLIMMER_WARD";

fn store() -> ContentStore {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let file: ContentFile = serde_json::from_value(json!({
        "format": "borealis-content/1", "ruleset": "dnd2014", "elements": [
            {"id": "ID_T_RACE_GLIMMERFOLK", "name": "Glimmerfolk", "type": "Race", "source": "Test",
             "setters": [{"name": "names", "value": "A", "attributes": {"type": "male"}}],
             "rules": [{"kind": "grant", "type": "Grants", "id": TAG}]},
            {"id": "ID_T_RACE_PLAINFOLK", "name": "Plainfolk", "type": "Race", "source": "Test",
             "setters": [{"name": "names", "value": "B", "attributes": {"type": "male"}}]},
            {"id": GLIMMER_BACKGROUND, "name": "Glimmer Ward", "type": "Background",
             "source": "Test", "requirements": TAG},
        ]
    }))
    .expect("synthetic content");
    ContentStoreBuilder::new()
        .add_pack_dir(&root.join("core"))
        .expect("core pack")
        .add_pack_dir(&root.join("srd-5.1"))
        .expect("srd pack")
        .add_file("community.json", PackOrigin::Custom, file)
        .build()
}

fn fighter_of(e: &Engine, race: &str) -> CharacterState {
    let s = commands::new_character(e, Ruleset::Dnd2014);
    let key = slot_key(&e.derive(&s), "ID_LEVEL_1", "Class", 1).expect("class slot");
    let s = commands::select(e, &s, &key, Choice::Element(FIGHTER.into()))
        .expect("class")
        .state;
    let snap = e.derive(&s);
    let slot = snap
        .slots
        .iter()
        .find(|x| x.ty == "Race")
        .expect("race slot");
    commands::select(e, &s, &slot.key, Choice::Element(race.into()))
        .expect("race")
        .state
}

fn background_options(e: &Engine, s: &CharacterState) -> Vec<String> {
    e.derive(s)
        .slots
        .iter()
        .find(|x| x.ty == "Background")
        .expect("background slot")
        .options
        .iter()
        .map(|o| o.id.clone())
        .collect()
}

#[test]
fn race_granting_an_undefined_race_tag_gets_it_without_a_warning() {
    let store = store();
    let e = Engine::new(&store);
    let s = fighter_of(&e, "ID_T_RACE_GLIMMERFOLK");
    let snap = e.derive(&s);
    let missing: Vec<&str> = snap
        .diagnostics
        .iter()
        .filter(|d| d.code == code::CONTENT_MISSING_ELEMENT)
        .map(|d| d.message.as_str())
        .collect();
    assert!(missing.is_empty(), "{missing:?}");
    assert!(
        snap.elements.iter().any(|r| r.element.id == TAG),
        "the race tag is on the character"
    );
}

#[test]
fn requirement_on_a_synthesised_race_tag_holds_for_that_race_only() {
    let store = store();
    let e = Engine::new(&store);
    let glimmer = fighter_of(&e, "ID_T_RACE_GLIMMERFOLK");
    assert!(background_options(&e, &glimmer).contains(&GLIMMER_BACKGROUND.to_string()));
    let plain = fighter_of(&e, "ID_T_RACE_PLAINFOLK");
    assert!(!background_options(&e, &plain).contains(&GLIMMER_BACKGROUND.to_string()));

    let snap = e.derive(&glimmer);
    let slot = snap
        .slots
        .iter()
        .find(|x| x.ty == "Background")
        .expect("slot");
    let s = commands::select(
        &e,
        &glimmer,
        &slot.key,
        Choice::Element(GLIMMER_BACKGROUND.into()),
    )
    .expect("background")
    .state;
    assert!(e
        .derive(&s)
        .elements
        .iter()
        .any(|r| r.element.id == GLIMMER_BACKGROUND));
}
