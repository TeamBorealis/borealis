//! Wild Shape for imported Aurora druids (GitHub #98).
//!
//! The Wild Shape menu reads Borealis's own `beast_forms` rule (and the 2024 feature's `resource`
//! rule), which Aurora XML has no way to say. An imported Aurora druid's Wild Shape feature either
//! replaces the bundled SRD 5.1 one (the srd-5.1 pack uses Aurora's ids) or, for Aurora's 2024
//! druid, is a feature of its own beside the bundled SRD 5.2.1 one. Either way it carries none of
//! those rules, so the druid had no menu.
//!
//! A short keyed list names Aurora's Wild Shape feature ids and the bundled feature each stands
//! for. When the loaded element of such an id is a pack's own definition (not a homebrew
//! override) and has no `beast_forms` rule, it takes the bundled feature's engine-only rules,
//! appended after its own so its rule indices (and choice keys) stay the same. Nothing else is
//! merged, and no other id is touched.

use super::StoredElement;
use crate::element::Element;
use crate::file::PackOrigin;
use crate::rules::{CustomRule, Rule};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Arc;

/// The rule kinds taken from the bundled feature.
const ENGINE_KINDS: &[&str] = &["beast_forms", "resource"];

/// Aurora's Wild Shape feature ids, each with the bundled feature whose rules it takes.
const WILD_SHAPE: &[(&str, &str)] = &[
    // 2014: the srd-5.1 pack defines this very id, so an imported Aurora druid replaces it
    (
        "ID_WOTC_PHB_CLASS_FEATURE_DRUID_WILDSHAPE",
        "ID_WOTC_PHB_CLASS_FEATURE_DRUID_WILDSHAPE",
    ),
    // 2024: Aurora's own id, beside the bundled SRD 5.2.1 feature
    (
        "ID_WOTC_PHB24_CLASS_FEATURE_DRUID_WILD_SHAPE",
        "ID_2024_CLASS_FEATURE_DRUID_WILD_SHAPE",
    ),
];

/// Is `id` a bundled feature that an Aurora Wild Shape feature takes its rules from? The store
/// keeps such a bundled element when a pack replaces it.
pub(crate) fn is_source(id: &str) -> bool {
    WILD_SHAPE.iter().any(|(_, source)| *source == id)
}

fn has_kind(e: &Element, kind: &str) -> bool {
    e.rules
        .iter()
        .any(|r| matches!(r, Rule::Custom(c) if c.kind == kind))
}

/// The engine-only rules of the bundled feature, as `target` takes them: a resource whose uses
/// come from the class table names the bundled feature's class, which an Aurora feature does not
/// record.
fn engine_rules(source: &Element) -> Vec<Rule> {
    let class = source.data.get("class").cloned();
    source
        .rules
        .iter()
        .filter_map(|r| match r {
            Rule::Custom(c) if ENGINE_KINDS.contains(&c.kind.as_str()) => {
                Some(Rule::Custom(with_table_class(c, class.as_ref())))
            }
            _ => None,
        })
        .collect()
}

fn with_table_class(rule: &CustomRule, class: Option<&Value>) -> CustomRule {
    let mut out = rule.clone();
    let Some((Value::Object(max), Some(class))) = out.fields.get_mut("max").map(|m| (m, class))
    else {
        return out;
    };
    if max.get("type").and_then(Value::as_str) == Some("table") && !max.contains_key("class") {
        max.insert("class".into(), class.clone());
    }
    out
}

/// `elements` with each Aurora Wild Shape feature that lacks `beast_forms` given its bundled
/// feature's engine rules. `replaced` holds the bundled elements a pack replaced (by id).
pub(crate) fn keep_wild_shape(
    elements: Vec<StoredElement>,
    replaced: &HashMap<String, Arc<Element>>,
) -> Vec<StoredElement> {
    let loaded: HashMap<&str, &Arc<Element>> = elements
        .iter()
        .filter(|s| s.origin == PackOrigin::Core)
        .map(|s| (s.element.id.as_str(), &s.element))
        .collect();
    let additions: HashMap<String, Vec<Rule>> = elements
        .iter()
        .filter(|s| s.origin == PackOrigin::Custom && s.overridden.is_none())
        .filter(|s| !has_kind(&s.element, "beast_forms"))
        .filter_map(|s| {
            let (_, source) = WILD_SHAPE.iter().find(|(id, _)| *id == s.element.id)?;
            let source = loaded
                .get(source)
                .copied()
                .or_else(|| replaced.get(*source))?;
            let rules = engine_rules(source);
            let rules: Vec<Rule> = rules
                .into_iter()
                .filter(|r| !matches!(r, Rule::Custom(c) if has_kind(&s.element, &c.kind)))
                .collect();
            rules
                .iter()
                .any(|r| matches!(r, Rule::Custom(c) if c.kind == "beast_forms"))
                .then(|| (s.element.id.clone(), rules))
        })
        .collect();
    if additions.is_empty() {
        return elements;
    }
    elements
        .into_iter()
        .map(|s| match additions.get(&s.element.id) {
            Some(rules) if s.origin == PackOrigin::Custom => {
                let mut element = (*s.element).clone();
                element.rules.extend(rules.iter().cloned());
                StoredElement {
                    element: Arc::new(element),
                    ..s
                }
            }
            _ => s,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn custom(v: Value) -> Rule {
        let rule: Rule = serde_json::from_value(v).expect("rule");
        assert!(matches!(rule, Rule::Custom(_)), "a custom rule kind");
        rule
    }

    fn stored(e: Element, origin: PackOrigin) -> StoredElement {
        StoredElement {
            element: Arc::new(e),
            file: Arc::from("f"),
            origin,
            extended: false,
            appended_supports: Vec::new(),
            user_edition_book: None,
            overridden: None,
        }
    }

    fn bundled_2024() -> Element {
        let mut e = Element::new(
            "ID_2024_CLASS_FEATURE_DRUID_WILD_SHAPE",
            "Wild Shape",
            "Class Feature",
            "SRD 5.2.1",
        );
        e.data.insert("class".into(), json!("Druid"));
        e.rules = vec![
            custom(
                json!({"kind": "resource", "id": "wild shape", "name": "Wild Shape",
                "max": {"type": "table", "key": "wild_shape"}}),
            ),
            custom(
                json!({"kind": "beast_forms", "known": [{"level": 2, "forms": 4, "max_cr": "1/4"}]}),
            ),
        ];
        e
    }

    fn aurora_2024() -> Element {
        let mut e = Element::new(
            "ID_WOTC_PHB24_CLASS_FEATURE_DRUID_WILD_SHAPE",
            "Wild Shape",
            "Class Feature",
            "Player's Handbook",
        );
        e.rules = vec![custom(json!({"kind": "stat_like", "name": "kept"}))];
        e
    }

    #[test]
    fn an_aurora_2024_wild_shape_takes_the_bundled_rules_after_its_own() {
        let out = keep_wild_shape(
            vec![
                stored(bundled_2024(), PackOrigin::Core),
                stored(aurora_2024(), PackOrigin::Custom),
            ],
            &HashMap::new(),
        );
        let kinds: Vec<&str> = out[1]
            .element
            .rules
            .iter()
            .filter_map(|r| match r {
                Rule::Custom(c) => Some(c.kind.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(kinds, ["stat_like", "resource", "beast_forms"]);
        let Rule::Custom(resource) = &out[1].element.rules[1] else {
            panic!("resource")
        };
        assert_eq!(resource.fields["max"]["class"], json!("Druid"));
        assert_eq!(
            *out[0].element,
            bundled_2024(),
            "the bundled one is unchanged"
        );
    }

    #[test]
    fn a_replaced_bundled_feature_gives_its_rules_to_the_replacement() {
        let id = "ID_WOTC_PHB_CLASS_FEATURE_DRUID_WILDSHAPE";
        let mut ours = Element::new(id, "Wild Shape", "Class Feature", "SRD 5.1");
        ours.rules = vec![custom(
            json!({"kind": "beast_forms", "known": [{"level": 2, "max_cr": "1/4"}]}),
        )];
        let theirs = Element::new(id, "Wildshape", "Class Feature", "Player's Handbook");
        let replaced = HashMap::from([(id.to_string(), Arc::new(ours))]);
        let out = keep_wild_shape(vec![stored(theirs, PackOrigin::Custom)], &replaced);
        assert!(has_kind(&out[0].element, "beast_forms"));
        assert!(is_source(id));
    }

    #[test]
    fn its_own_rules_an_override_and_other_ids_are_left_alone() {
        let mut own = aurora_2024();
        own.rules = vec![custom(
            json!({"kind": "beast_forms", "known": [{"level": 2, "max_cr": "1"}]}),
        )];
        let mut overridden = stored(aurora_2024(), PackOrigin::Custom);
        overridden.overridden = Some(super::super::Overridden {
            element: Arc::new(aurora_2024()),
            file: Arc::from("g"),
        });
        let other = Element::new("ID_T_OTHER", "Wild Shape", "Class Feature", "Test");
        for e in [
            stored(own, PackOrigin::Custom),
            overridden,
            stored(other, PackOrigin::Custom),
        ] {
            let before = (*e.element).clone();
            let out = keep_wild_shape(
                vec![stored(bundled_2024(), PackOrigin::Core), e],
                &HashMap::new(),
            );
            assert_eq!(*out[1].element, before);
        }
    }
}
