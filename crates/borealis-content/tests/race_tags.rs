//! GitHub #94: Aurora race tags (`ID_INTERNAL_GRANT_RACE_<NAME>`) that no loaded pack defines are
//! synthesised by the store as minimal `Grants` elements, so a race's grant of its tag and other
//! content's requirements on it resolve. A pack that defines the tag keeps its own definition.

use borealis_content::{ContentFile, ContentStore, ContentStoreBuilder, IssueCode, PackOrigin};
use serde_json::{json, Value};

const GLIMMERFOLK: &str = "ID_INTERNAL_GRANT_RACE_GLIMMERFOLK";
const DUSKWING: &str = "ID_INTERNAL_GRANT_RACE_DUSKWING";
const STONE_KIN: &str = "ID_INTERNAL_GRANT_RACE_STONE_KIN";

fn file(elements: Vec<Value>) -> ContentFile {
    serde_json::from_value(
        json!({"format": "borealis-content/1", "ruleset": "dnd2014", "elements": elements}),
    )
    .expect("synthetic content")
}

fn community() -> Vec<Value> {
    vec![
        json!({"id": "ID_T_RACE_GLIMMERFOLK", "name": "Glimmerfolk", "type": "Race", "source": "Test",
               "rules": [{"kind": "grant", "type": "Grants", "id": GLIMMERFOLK}]}),
        json!({"id": "ID_T_SUBRACE_STONE_KIN", "name": "Stone Kin", "type": "Sub Race", "source": "Test",
               "rules": [{"kind": "grant", "type": "Grants", "id": STONE_KIN, "requirements": "[level:1]"}]}),
        json!({"id": "ID_T_FEAT_SHIMMER", "name": "Shimmer", "type": "Feat", "source": "Test",
               "requirements": format!("{DUSKWING}||{GLIMMERFOLK},[level:4]"),
               "rules": [{"kind": "grant", "type": "Grants", "id": "ID_INTERNAL_GRANT_NOT_A_RACE_TAG"}]}),
    ]
}

fn store_with(extra: Option<Vec<Value>>) -> ContentStore {
    let b = ContentStoreBuilder::new().add_file(
        "community.json",
        PackOrigin::Custom,
        file(community()),
    );
    match extra {
        Some(elements) => b.add_file("tags.json", PackOrigin::Custom, file(elements)),
        None => b,
    }
    .build()
}

#[test]
fn undefined_granted_and_required_race_tags_are_synthesised() {
    let store = store_with(None);
    for (id, name) in [
        (GLIMMERFOLK, "Race Glimmerfolk"),
        (DUSKWING, "Race Duskwing"),
        (STONE_KIN, "Race Stone Kin"),
    ] {
        let tag = store
            .element(id)
            .unwrap_or_else(|| panic!("{id} is not synthesised"));
        assert_eq!(tag.name, name);
        assert_eq!(tag.ty, "Grants");
        assert_eq!(tag.source, "Internal");
        assert!(tag.rules.is_empty());
    }
    assert_eq!(
        store.iter().filter(|s| s.element.id == GLIMMERFOLK).count(),
        1
    );
}

#[test]
fn synthesised_race_tags_leave_no_dangling_reference() {
    let store = store_with(None);
    let dangling: Vec<String> = store
        .validate()
        .into_iter()
        .filter(|i| i.code == IssueCode::DanglingReference)
        .map(|i| i.message)
        .filter(|m| m.contains("ID_INTERNAL_GRANT_RACE_"))
        .collect();
    assert!(dangling.is_empty(), "{dangling:?}");
}

#[test]
fn other_undefined_internal_ids_are_not_synthesised() {
    let store = store_with(None);
    assert!(store.element("ID_INTERNAL_GRANT_NOT_A_RACE_TAG").is_none());
}

#[test]
fn a_pack_that_defines_a_race_tag_keeps_its_definition() {
    let store = store_with(Some(vec![json!({
        "id": GLIMMERFOLK, "name": "Glimmerfolk Tag", "type": "Grants", "source": "Tag Book",
        "description": "Our own tag."
    })]));
    let tags: Vec<_> = store
        .iter()
        .filter(|s| s.element.id == GLIMMERFOLK)
        .collect();
    assert_eq!(tags.len(), 1);
    assert_eq!(tags[0].element.name, "Glimmerfolk Tag");
    assert_eq!(tags[0].element.source, "Tag Book");
    assert_eq!(&*tags[0].file, "tags.json");
}

#[test]
fn rebuilding_shares_the_synthesised_tags() {
    let first = store_with(None);
    let second = ContentStoreBuilder::new()
        .add_file("community.json", PackOrigin::Custom, file(community()))
        .build_reusing(Some(&first));
    let a = &first.get(GLIMMERFOLK).expect("first").element;
    let b = &second.get(GLIMMERFOLK).expect("second").element;
    assert!(std::sync::Arc::ptr_eq(a, b));
}
