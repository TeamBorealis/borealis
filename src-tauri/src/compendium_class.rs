//! The class a subclass belongs to, for the Compendium's rows (GitHub #140). An imported book can hold
//! one subclass twice under one name, for the 2014 and for the 2024 class; only the class tells the
//! two apart.

use borealis_content::expr::SupportsExpr;
use borealis_content::{ContentStore, Element, Rule, Ruleset};

const CLASS: &str = "Class";
const SUBCLASS: &str = "Archetype";

struct ClassRow<'a> {
    id: &'a str,
    ruleset: Option<Ruleset>,
    /// `2024 Sorcerer`, or `Sorcerer` for a class of both editions.
    label: String,
    /// The tags its subclass choice asks for (`Sorcerer Subclass`).
    tags: Vec<String>,
}

/// The loaded classes, read once per page of rows.
pub(crate) struct ClassLabels<'a>(Vec<ClassRow<'a>>);

impl<'a> ClassLabels<'a> {
    pub(crate) fn new(store: &'a ContentStore) -> Self {
        let classes = store
            .iter()
            .map(|s| s.element.as_ref())
            .filter(|e| e.ty == CLASS);
        Self(classes.map(|c| row(store, c)).collect())
    }

    /// The class of a subclass: the one it names by id, else one whose subclass choice offers it (its
    /// own edition first). `None` for anything else.
    pub(crate) fn of(&self, el: &Element) -> Option<String> {
        if el.ty != SUBCLASS {
            return None;
        }
        let named = |c: &&ClassRow<'_>| el.supports.iter().any(|s| s == c.id);
        let offers = |c: &&ClassRow<'_>| c.tags.iter().any(|t| el.supports.contains(t));
        let rows = || self.0.iter();
        rows()
            .find(named)
            .or_else(|| rows().filter(offers).find(|c| c.ruleset == el.ruleset))
            .or_else(|| rows().find(offers))
            .map(|c| c.label.clone())
    }
}

fn row<'a>(store: &'a ContentStore, class: &'a Element) -> ClassRow<'a> {
    // the choice is on the class, or on a feature the class gives ("Fighter Subclass")
    let features = class.rules.iter().filter_map(|r| match r {
        Rule::Grant(g) => store.element(&g.id),
        _ => None,
    });
    let tags = std::iter::once(class)
        .chain(features)
        .flat_map(subclass_tags)
        .collect();
    let year = match class.ruleset {
        Some(Ruleset::Dnd2014) => "2014 ",
        Some(Ruleset::Dnd2024) => "2024 ",
        _ => "",
    };
    ClassRow {
        id: &class.id,
        ruleset: class.ruleset,
        label: format!("{year}{}", class.name),
        tags,
    }
}

fn subclass_tags(el: &Element) -> Vec<String> {
    let choice = |r: &Rule| match r {
        Rule::Select(s) if s.ty == SUBCLASS => SupportsExpr::parse(s.supports.as_deref()?).ok()?,
        _ => None,
    };
    let tags = |e: SupportsExpr| e.tags().iter().map(ToString::to_string).collect::<Vec<_>>();
    el.rules.iter().filter_map(choice).flat_map(tags).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use borealis_content::{ContentFile, ContentStoreBuilder, PackOrigin};
    use serde_json::{json, Value};

    fn store(elements: Value) -> ContentStore {
        let file: ContentFile = serde_json::from_value(json!({
            "format": "borealis-content/1", "info": {"name": "T"}, "elements": elements
        }))
        .expect("content file");
        ContentStoreBuilder::new()
            .add_file("t.json", PackOrigin::Custom, file)
            .build()
    }

    fn class(id: &str, ruleset: &str, tag: &str) -> Value {
        json!({"id": id, "name": "Sorcerer", "type": "Class", "source": "T", "ruleset": ruleset,
            "rules": [{"kind": "select", "type": "Archetype", "name": "Subclass", "supports": tag}]})
    }

    fn subclass(id: &str, supports: &[&str]) -> Value {
        json!({"id": id, "name": "Star Mind", "type": "Archetype", "source": "T",
            "ruleset": "dnd2014", "supports": supports})
    }

    fn label(s: &ContentStore, id: &str) -> Option<String> {
        ClassLabels::new(s).of(s.element(id).expect(id))
    }

    #[test]
    fn two_copies_of_a_subclass_name_the_class_each_is_for() {
        let s = store(json!([
            class("ID_C14", "dnd2014", "Origin"),
            class("ID_C24", "dnd2024", "Sorcerer Subclass"),
            subclass("ID_A", &["ID_C14", "Origin"]),
            subclass("ID_B", &["ID_C24", "Sorcerer Subclass"]),
            subclass("ID_LOOSE", &["Nobody's Tag"]),
        ]));
        assert_eq!(label(&s, "ID_A").as_deref(), Some("2014 Sorcerer"));
        assert_eq!(label(&s, "ID_B").as_deref(), Some("2024 Sorcerer"));
        assert_eq!(label(&s, "ID_LOOSE"), None);
        assert_eq!(label(&s, "ID_C14"), None, "a class has no class");
    }

    #[test]
    fn a_shared_tag_goes_to_the_class_of_the_subclass_s_edition() {
        let s = store(json!([
            class("ID_C24", "dnd2024", "Origin"),
            class("ID_C14", "dnd2014", "Origin"),
            subclass("ID_A", &["Origin"]),
        ]));
        assert_eq!(label(&s, "ID_A").as_deref(), Some("2014 Sorcerer"));
    }
}
