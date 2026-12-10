//! GitHub #107 (reported by RJBPrime): a homebrew `weapon_mastery` rule written with a plain
//! number, `"count": 2`, offered one Weapon Mastery pick. The bundled classes write the count as
//! an object (`{"type": "fixed", "value": 2}` or a class-table column), and only that form was
//! read; a plain number fell back to one. A plain number (or numeric text) now gives that many
//! picks.

use borealis_content::{ContentFile, ContentStoreBuilder, PackOrigin, Ruleset};
use borealis_engine::commands::{self, slot_key};
use borealis_engine::snapshot::CharacterSnapshot;
use borealis_engine::state::CharacterState;
use borealis_engine::{Choice, Engine};
use serde_json::{json, Value};
use std::path::Path;

const TWO: &str = "ID_HB_FEAT_TWIN_MASTERY";
const TEXT: &str = "ID_HB_FEAT_TRIPLE_MASTERY";
const FIXED: &str = "ID_HB_FEAT_FIXED_MASTERY";

fn feat(id: &str, name: &str, count: Value) -> Value {
    json!({
        "id": id, "name": name, "type": "Feat", "source": "My Homebrew", "ruleset": "dnd2024",
        "supports": ["Origin Feat", "Feat"],
        "rules": [{
            "kind": "weapon_mastery", "change_on": "short_rest", "name": format!("{name} Masteries"),
            "count": count,
            "filter": {"weapon_kind": "any", "categories": ["Simple", "Martial"]}
        }]
    })
}

fn engine() -> Engine {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let pack: ContentFile = serde_json::from_value(json!({
        "format": "borealis-content/1", "ruleset": "dnd2024",
        "elements": [
            feat(TWO, "Twin", json!(2)),
            feat(TEXT, "Triple", json!("3")),
            feat(FIXED, "Fixed", json!({"type": "fixed", "value": 2})),
        ]
    }))
    .expect("homebrew JSON");
    let store = ContentStoreBuilder::new()
        .add_pack_dir(&root.join("core"))
        .and_then(|b| b.add_pack_dir(&root.join("srd-5.2.1")))
        .expect("packs")
        .add_file("homebrew.json", PackOrigin::Custom, pack)
        .build();
    Engine::new(&store)
}

fn pick(e: &Engine, s: &CharacterState, owner: &str, name: &str, id: &str) -> CharacterState {
    let snap = e.derive(s);
    let key = slot_key(&snap, owner, name, 1).unwrap_or_else(|| panic!("slot {name}"));
    commands::select(e, s, &key, Choice::Element(id.into()))
        .unwrap_or_else(|err| panic!("select {id}: {err:?}"))
        .state
}

/// A level 1 2024 human wizard who took `feat` with Versatile.
fn with_state(e: &Engine, feat: &str) -> CharacterState {
    let s = commands::new_character(e, Ruleset::Dnd2024);
    let s = pick(e, &s, "ID_LEVEL_1", "Race", "ID_2024_SPECIES_HUMAN");
    let s = pick(e, &s, "ID_LEVEL_1", "Class", "ID_2024_CLASS_WIZARD");
    pick(e, &s, "ID_2024_TRAIT_HUMAN_VERSATILE", "Versatile", feat)
}

fn with_feat(e: &Engine, feat: &str) -> CharacterSnapshot {
    e.derive(&with_state(e, feat))
}

fn mastery_picks(snap: &CharacterSnapshot, owner: &str) -> usize {
    snap.slots
        .iter()
        .filter(|x| x.owner.id == owner && x.ty == "Weapon")
        .count()
}

#[test]
fn a_plain_number_count_gives_that_many_mastery_picks() {
    let e = engine();
    let snap = with_feat(&e, TWO);
    assert!(snap.has_element(TWO));
    assert_eq!(mastery_picks(&snap, TWO), 2);
    let second = slot_key(&snap, TWO, "Twin Masteries", 2).expect("a second pick");
    let s = commands::select(
        &e,
        &with_state(&e, TWO),
        &second,
        Choice::Element("ID_2024_WEAPON_LONGSWORD".into()),
    )
    .expect("the second pick takes a weapon")
    .state;
    assert!(e
        .derive(&s)
        .masteries
        .iter()
        .any(|m| m.weapon == "ID_2024_WEAPON_LONGSWORD"));
}

#[test]
fn numeric_text_and_the_object_form_count_too() {
    let e = engine();
    assert_eq!(mastery_picks(&with_feat(&e, TEXT), TEXT), 3);
    assert_eq!(mastery_picks(&with_feat(&e, FIXED), FIXED), 2);
}
