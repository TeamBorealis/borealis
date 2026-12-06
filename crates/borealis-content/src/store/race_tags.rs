//! Aurora race tags no loaded pack defines (GitHub #94).
//!
//! An Aurora race grants a race tag, `ID_INTERNAL_GRANT_RACE_<NAME>`: a `Grants` element with no
//! rules that Aurora's own internal content defines, which other content tests for in its
//! requirements ("is the character a Dwarf?"). The core pack defines the common ones
//! (`aurora-compat.json`), but community content brings races of its own. When a granted or
//! required race tag is defined by no loaded pack, the store adds a minimal definition of it, named
//! as Aurora names its tags (`Race Dwarf`), so the grant resolves and requirements on it read
//! whether the character has it. A pack that defines the id keeps its own definition.

use super::StoredElement;
use crate::element::Element;
use crate::file::PackOrigin;
use crate::rules::Rule;
use crate::ruleset::Ruleset;
use std::collections::{BTreeSet, HashSet};
use std::sync::Arc;

/// Prefix of Aurora's race tag ids.
const RACE_TAG_PREFIX: &str = "ID_INTERNAL_GRANT_RACE_";
/// The file a synthesised race tag is attributed to (it belongs with the core pack's compat ids).
const RACE_TAG_FILE: &str = "core/aurora-race-tags";

/// `elements` followed by a definition of every race tag they grant or require that none of them
/// defines (by id or by a `renamed_from` alias), in id order.
pub(crate) fn synthesise_race_tags(elements: Vec<StoredElement>) -> Vec<StoredElement> {
    let defined: HashSet<&str> = elements
        .iter()
        .flat_map(|s| {
            std::iter::once(s.element.id.as_str()).chain(s.element.renamed_from.as_deref())
        })
        .collect();
    let missing: BTreeSet<String> = elements
        .iter()
        .flat_map(|s| referenced_race_tags(&s.element))
        .filter(|id| !defined.contains(id))
        .map(str::to_string)
        .collect();
    if missing.is_empty() {
        return elements;
    }
    elements
        .into_iter()
        .chain(missing.iter().map(|id| race_tag(id)))
        .collect()
}

/// The race tag ids `e` grants or names in a requirement.
fn referenced_race_tags(e: &Element) -> Vec<&str> {
    let mut texts: Vec<&str> = vec![e.requirements.as_str()];
    rule_texts(&e.rules, &mut texts);
    if let Some(m) = &e.multiclass {
        texts.push(m.requirements.as_str());
        rule_texts(&m.rules, &mut texts);
    }
    texts.into_iter().flat_map(race_tag_tokens).collect()
}

/// The grant ids and requirement texts of `rules`.
fn rule_texts<'a>(rules: &'a [Rule], out: &mut Vec<&'a str>) {
    for rule in rules {
        let (id, requirements) = match rule {
            Rule::Grant(g) => (Some(g.id.as_str()), g.requirements.as_deref()),
            Rule::Select(s) => (None, s.requirements.as_deref()),
            Rule::Stat(st) => (None, st.requirements.as_deref()),
            Rule::Unknown(_) | Rule::Custom(_) => (None, None),
        };
        out.extend(id);
        out.extend(requirements);
    }
}

/// The race tag ids in `text` (an id, or a requirement expression such as `!ID_A||ID_B,[level:4]`).
fn race_tag_tokens(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .filter(|token| token.len() > RACE_TAG_PREFIX.len() && token.starts_with(RACE_TAG_PREFIX))
}

/// The minimal definition of the race tag `id`, as the core pack's own race tags are defined.
fn race_tag(id: &str) -> StoredElement {
    let label = race_label(id.strip_prefix(RACE_TAG_PREFIX).unwrap_or(id));
    let element = Element {
        ruleset: Some(Ruleset::Any),
        description: format!("Marks the character as {label} for requirements (Aurora race tag)."),
        ..Element::new(id, format!("Race {label}"), "Grants", "Internal")
    };
    StoredElement {
        element: Arc::new(element),
        file: Arc::from(RACE_TAG_FILE),
        origin: PackOrigin::Core,
        extended: false,
        appended_supports: Vec::new(),
        user_edition_book: None,
        overridden: None,
    }
}

/// `STONE_KIN` as `Stone Kin`.
fn race_label(suffix: &str) -> String {
    suffix
        .split('_')
        .filter(|word| !word.is_empty())
        .map(|word| {
            let lower = word.to_lowercase();
            let mut chars = lower.chars();
            chars.next().map_or_else(String::new, |first| {
                first.to_uppercase().chain(chars).collect()
            })
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_follow_aurora_tag_names() {
        assert_eq!(race_label("GLIMMERFOLK"), "Glimmerfolk");
        assert_eq!(race_label("STONE_KIN"), "Stone Kin");
        assert_eq!(race_label("STONE__KIN_"), "Stone Kin");
    }

    #[test]
    fn tokens_are_read_from_requirement_expressions() {
        let found: Vec<&str> = race_tag_tokens(
            "!ID_INTERNAL_GRANT_RACE_A||ID_INTERNAL_GRANT_RACE_B,[level:4],ID_INTERNAL_GRANT_RACE_",
        )
        .collect();
        assert_eq!(
            found,
            ["ID_INTERNAL_GRANT_RACE_A", "ID_INTERNAL_GRANT_RACE_B"]
        );
    }
}
