//! Edition by publication date (user decision IM8): an entry of a book or adventure published
//! on or after the 2024 Player's Handbook that carries no `edition` flag is 2024 content
//! (`edition: "one"`). The dates are the `published` fields of the folder's own `books.json`
//! and `adventures.json`; without them nothing changes. A 2014 character still reaches that
//! content through its "allow content from the other edition" setting.
//!
//! A homebrew source has no date, so what its own name states decides (IM17, the Aurora import's
//! rule: [`stated_edition`]), per source, because one file can hold a 2014 and a 2024 book
//! (#139): 2024, or Both editions ([`BOTH_EDITIONS`]). An entry's own `edition` flag always wins,
//! and an unflagged feature follows the flag of its class or subclass before the book's name.

use crate::folder::Loaded;
use borealis_content::edition_guess::stated_edition;
use borealis_content::Ruleset;
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};

/// Source of the 2024 Player's Handbook, whose publication date is the cutoff.
const XPHB: &str = "XPHB";
/// Publication date of the 2024 Player's Handbook, used when `books.json` does not list it.
const XPHB_PUBLISHED: &str = "2024-09-17";
/// The `edition` value of 2024 content.
const EDITION_2024: &str = "one";
/// Property of magic variants, whose produced items take their fields from `inherits`.
const MAGIC_VARIANT: &str = "magicvariant";
/// Marker of a magic variant whose 2024 edition comes from its book's date: it still applies
/// to the 2014 base items that have no 2024 reprint (a hoopak, a yklwa), as it did before.
pub const EDITION_BY_DATE: &str = "_editionByDate";
/// Marker of an entry of a homebrew book for both editions (IM17): converted as 2014 content and
/// tagged `any`.
pub const BOTH_EDITIONS: &str = "_borealisBothEditions";
/// The source a class or subclass is of when an entry does not name it.
const DEFAULT_CLASS_SOURCE: &str = "PHB";

/// True for an ISO date (`YYYY-MM-DD`), so dates compare as text.
fn is_iso_date(d: &str) -> bool {
    let b = d.as_bytes();
    b.len() == 10
        && b.iter().enumerate().all(|(i, c)| {
            if i == 4 || i == 7 {
                *c == b'-'
            } else {
                c.is_ascii_digit()
            }
        })
}

/// Upper-case sources published on or after the 2024 Player's Handbook.
#[must_use]
pub fn late_sources(published: &BTreeMap<String, String>) -> BTreeSet<String> {
    let cutoff = published
        .get(XPHB)
        .map(String::as_str)
        .filter(|d| is_iso_date(d))
        .unwrap_or(XPHB_PUBLISHED);
    published
        .iter()
        .filter(|(_, d)| is_iso_date(d) && d.as_str() >= cutoff)
        .map(|(s, _)| s.to_uppercase())
        .collect()
}

/// True when an entry is marked as content for both editions.
#[must_use]
pub fn is_for_both_editions(entry: &Value) -> bool {
    entry.get(BOTH_EDITIONS) == Some(&Value::Bool(true))
}

/// The edition the name of each undated homebrew source states, by upper-case id: `Dnd2024` or
/// `Any` (Both editions). Sources whose name states neither are left out.
#[must_use]
pub fn stated_sources(loaded: &Loaded) -> BTreeMap<String, Ruleset> {
    loaded
        .books
        .iter()
        .filter(|(id, _)| is_undated_homebrew(loaded, id))
        .filter_map(|(id, name)| Some((id.clone(), stated_edition(name, "")?)))
        .collect()
}

fn is_undated_homebrew(loaded: &Loaded, upper_id: &str) -> bool {
    loaded
        .categories
        .get(upper_id)
        .is_some_and(|c| c == "homebrew")
        && !loaded.published.contains_key(upper_id)
}

fn has_edition(v: &Value) -> bool {
    v.get("edition").and_then(Value::as_str).is_some()
}

/// The class (`Wizard|PHB|`) or subclass (`Wizard|PHB|Inker|SRC`) an entry of `prop` is or
/// belongs to, lower-case.
fn owner_key(prop: &str, entry: &Value) -> Option<String> {
    let text = |k: &str| entry.get(k).and_then(Value::as_str);
    let class_source = text("classSource").unwrap_or(DEFAULT_CLASS_SOURCE);
    let key = match prop {
        "class" => format!("{}|{}|", text("name")?, text("source")?),
        "classFeature" => format!("{}|{class_source}|", text("className")?),
        "subclass" => format!(
            "{}|{class_source}|{}|{}",
            text("className")?,
            text("shortName").or(text("name"))?,
            text("source")?
        ),
        "subclassFeature" => format!(
            "{}|{class_source}|{}|{}",
            text("className")?,
            text("subclassShortName")?,
            text("subclassSource").unwrap_or(class_source)
        ),
        _ => return None,
    };
    Some(key.to_lowercase())
}

/// Give the unflagged features of homebrew sources the `edition` flag of their class or subclass:
/// files flag the subclass and not its features.
fn mark_features_like_their_owner(loaded: &mut Loaded) {
    let homebrew: BTreeSet<String> = loaded
        .books
        .keys()
        .filter(|id| is_undated_homebrew(loaded, id))
        .cloned()
        .collect();
    if homebrew.is_empty() {
        return;
    }
    let flagged: BTreeMap<String, Value> = ["class", "subclass"]
        .into_iter()
        .flat_map(|prop| {
            let entries = loaded.props.get(prop).into_iter().flatten();
            entries
                .filter(|e| has_edition(&e.value))
                .filter_map(move |e| {
                    Some((owner_key(prop, &e.value)?, e.value.get("edition")?.clone()))
                })
        })
        .collect();
    for prop in ["classFeature", "subclassFeature"] {
        for e in loaded.props.get_mut(prop).into_iter().flatten() {
            let own_book = e.value.get("source").and_then(Value::as_str);
            if has_edition(&e.value)
                || !own_book.is_some_and(|s| homebrew.contains(&s.to_uppercase()))
            {
                continue;
            }
            let edition = owner_key(prop, &e.value).and_then(|k| flagged.get(&k));
            if let (Some(edition), Value::Object(map)) = (edition, &mut e.value) {
                map.insert("edition".into(), edition.clone());
            }
        }
    }
}

/// Mark an entry, and the items a magic variant makes (they take their fields from `inherits`).
fn mark(map: &mut Map<String, Value>, key: &str, value: &Value, variant: bool) {
    map.insert(key.into(), value.clone());
    if variant {
        if let Some(Value::Object(i)) = map.get_mut("inherits") {
            i.insert(key.into(), value.clone());
        }
    }
}

/// Mark the unflagged entries of late sources, and of homebrew sources whose name says so, as
/// 2024 content or as content for both editions. A magic variant names its source in `inherits`,
/// and the items it produces take their edition from there too.
pub fn mark_entries(loaded: &mut Loaded) {
    mark_features_like_their_owner(loaded);
    let late = late_sources(&loaded.published);
    let stated = stated_sources(loaded);
    if late.is_empty() && stated.is_empty() {
        return;
    }
    for (prop, entries) in &mut loaded.props {
        let variant = prop == MAGIC_VARIANT;
        for e in entries {
            let Value::Object(map) = &mut e.value else {
                continue;
            };
            let inherits = map.get("inherits");
            let source = map
                .get("source")
                .or_else(|| inherits.and_then(|i| i.get("source")))
                .and_then(Value::as_str)
                .map(str::to_uppercase);
            let flagged = map.get("edition").and_then(Value::as_str).is_some()
                || inherits.is_some_and(has_edition);
            let Some(source) = source.filter(|_| !flagged) else {
                continue;
            };
            let edition = if late.contains(&source) {
                Some(Ruleset::Dnd2024)
            } else {
                stated.get(&source).copied()
            };
            match edition {
                Some(Ruleset::Dnd2024) => {
                    mark(map, "edition", &Value::String(EDITION_2024.into()), variant);
                    if variant {
                        map.insert(EDITION_BY_DATE.into(), Value::Bool(true));
                    }
                }
                Some(Ruleset::Any) => mark(map, BOTH_EDITIONS, &Value::Bool(true), variant),
                Some(Ruleset::Dnd2014) | None => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::folder::RawEntry;
    use serde_json::json;

    fn dates(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        pairs
            .iter()
            .map(|(s, d)| ((*s).to_string(), (*d).to_string()))
            .collect()
    }

    #[test]
    fn the_cutoff_is_the_2024_players_handbook() {
        let late = late_sources(&dates(&[
            ("XPHB", "2024-09-17"),
            ("BEFORE", "2024-09-16"),
            ("SAME", "2024-09-17"),
            ("AFTER", "2026-09-15"),
            ("ODD", "soon"),
        ]));
        assert!(late.contains("SAME") && late.contains("AFTER") && late.contains("XPHB"));
        assert!(!late.contains("BEFORE") && !late.contains("ODD"));
        // without the handbook's own entry the known date is the cutoff
        let late = late_sources(&dates(&[("A", "2024-09-16"), ("B", "2024-09-17")]));
        assert_eq!(late, BTreeSet::from(["B".to_string()]));
    }

    #[test]
    fn unflagged_entries_of_late_books_become_2024() {
        let mut loaded = Loaded {
            published: dates(&[
                ("XPHB", "2024-09-17"),
                ("NEW", "2025-01-01"),
                ("OLD", "2020-01-01"),
            ]),
            ..Loaded::default()
        };
        let raw = |v: Value| RawEntry {
            file: "x.json".into(),
            value: v,
        };
        loaded.props.insert(
            "feat".into(),
            vec![
                raw(json!({"name": "A", "source": "NEW"})),
                raw(json!({"name": "B", "source": "new", "edition": "classic"})),
                raw(json!({"name": "C", "source": "OLD"})),
            ],
        );
        loaded.props.insert(
            "magicvariant".into(),
            vec![raw(json!({"name": "V", "inherits": {"source": "NEW"}}))],
        );
        mark_entries(&mut loaded);
        let feats: Vec<Option<&str>> = loaded.props["feat"]
            .iter()
            .map(|e| e.value.get("edition").and_then(Value::as_str))
            .collect();
        assert_eq!(feats, [Some("one"), Some("classic"), None]);
        let v = &loaded.props["magicvariant"][0].value;
        assert_eq!(v["edition"], "one");
        assert_eq!(v["inherits"]["edition"], "one");
        assert_eq!(v[EDITION_BY_DATE], true);
    }
}
