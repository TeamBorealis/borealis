//! Book names: the key a book is matched by, and one spelling per book in a loaded store (GitHub #92).
//!
//! Element `source` attributes spell a book more than one way: a typographic apostrophe in one
//! element, a straight one in the rest, a doubled space. Every place that groups or keys books (the
//! Sources page, source filters, restrictions, edition preferences) compares [`source_key`]s, and the
//! store gives each book the single spelling most of its elements use
//! ([`unify_source_spellings`]), so the book is listed once and switching it covers all of it.

use super::StoredElement;
use crate::element::Element;
use std::collections::HashMap;
use std::sync::Arc;

/// The key a book is matched by: its name with apostrophes and quotes folded to the straight ones
/// (’ ‘ ` to ', “ ” to "), runs of whitespace made one space, trimmed and lower-cased.
#[must_use]
pub fn source_key(name: &str) -> String {
    name.split_whitespace()
        .map(|word| word.chars().map(fold_quote).collect::<String>())
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

fn fold_quote(c: char) -> char {
    match c {
        '\u{2019}' | '\u{2018}' | '`' => '\'',
        '\u{201C}' | '\u{201D}' => '"',
        other => other,
    }
}

/// `elements` with every `source` that names the same book ([`source_key`]) spelled one way: the
/// spelling most of the book's elements use, the first loaded on a tie. Only the elements that
/// spelled it otherwise are copied.
pub(crate) fn unify_source_spellings(elements: Vec<StoredElement>) -> Vec<StoredElement> {
    let canonical = canonical_spellings(&elements);
    elements
        .into_iter()
        .map(|stored| respelled(stored, &canonical))
        .collect()
}

/// `stored` with its book spelled as `canonical` spells it (the same element when it already is).
fn respelled(stored: StoredElement, canonical: &HashMap<String, String>) -> StoredElement {
    match canonical.get(&source_key(&stored.element.source)) {
        Some(name) if *name != stored.element.source => StoredElement {
            element: Arc::new(Element {
                source: name.clone(),
                ..stored.element.as_ref().clone()
            }),
            ..stored
        },
        _ => stored,
    }
}

/// The chosen spelling per book key, for the books spelled more than one way.
fn canonical_spellings(elements: &[StoredElement]) -> HashMap<String, String> {
    // per key: each spelling with its count, in first-seen order
    let mut spellings: HashMap<String, Vec<(&str, usize)>> = HashMap::new();
    for stored in elements {
        let source = stored.element.source.as_str();
        let seen = spellings.entry(source_key(source)).or_default();
        match seen.iter_mut().find(|(s, _)| *s == source) {
            Some((_, count)) => *count += 1,
            None => seen.push((source, 1)),
        }
    }
    spellings
        .into_iter()
        .filter(|(_, seen)| seen.len() > 1)
        .filter_map(|(key, seen)| {
            // max_by_key keeps the last maximum, so walk in reverse to keep the first loaded
            let (name, _) = seen.iter().rev().max_by_key(|(_, count)| *count)?;
            Some((key, (*name).to_string()))
        })
        .collect()
}
