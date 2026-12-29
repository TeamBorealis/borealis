//! The edition a book's own name or description states (decision IM17), shared by the Aurora and
//! the 5etools-format importers. Deterministic text rules, never a date or a bare year:
//! - **2024** when the name says `2024`, `5.5e`, `D&D 5.5`, `5.5 edition`/`rules` or One D&D and
//!   never 2014 (a bare `5e` beside it is the game's name: `5e 2024`), or a sentence of the
//!   description that is not negated says `5.5e`, One D&D, `2024 rules`/`edition` and the like;
//! - **Both editions** (`any`) when the name or a sentence that is not negated names both;
//! - nothing otherwise.

use crate::Ruleset;

/// "Both" pairs: a word for the 2014 edition joined to one for the 2024 edition (`2014/2024`,
/// `5e & 5.5e`). A bare `5e` pairs only with `5.5e`/`5.5`: next to `2024` it is the game's name
/// (`5e 2024`), not the 2014 edition.
const BOTH_PAIRS: [(&str, &str); 5] = [
    ("2014", "2024"),
    ("2014", "5.5e"),
    ("2014", "5.5"),
    ("5e", "5.5e"),
    ("5e", "5.5"),
];
/// What joins the two in a "both" pair.
const JOINS: [&str; 8] = [" and ", " & ", "&", " / ", "/", " + ", "+", " or "];
/// Phrases that present a book as for both editions.
const BOTH_PHRASES: [&str; 5] = [
    "with both editions",
    "for both editions",
    "supports both editions",
    "both editions of d&d",
    "both editions of 5e",
];
/// A sentence that says the book can be used with what it names (`Works with 5e (2014) and
/// 5.5e (2024)`, `allowing compatibility between original 5e (2014) and updated rules (2024)`).
const USABLE_WITH: [&str; 8] = [
    "works with",
    "compatible with",
    "compatibility between",
    "compatibility with",
    "usable with",
    "for use with",
    "playable with",
    "supports",
];
/// Words that turn a sentence around (`Not compatible with 5.5e`): it makes no guess.
const NEGATIONS: [&str; 4] = ["not", "isn't", "incompatible", "without"];
/// Words that make a name (or a "usable with" sentence) say 2024. `5.5` alone is a version
/// number, not an edition.
const WORDS_2024: [&str; 7] = [
    "2024",
    "5.5e",
    "d&d 5.5",
    "dnd 5.5",
    "5.5 edition",
    "5.5 rules",
    "one d&d",
];
/// Phrases that make a description say 2024 (a bare year there is often a date).
const PHRASES_2024: [&str; 12] = [
    "5.5e",
    "d&d 5.5",
    "dnd 5.5",
    "5.5 edition",
    "5.5 rules",
    "one d&d",
    "2024 rules",
    "2024 edition",
    "2024 player's handbook",
    "2024 phb",
    "d&d 2024",
    "dnd 2024",
];

/// Lower case, `&amp;` and typographic apostrophes folded, HTML tags and runs of white space
/// collapsed to one space.
fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut in_tag = false;
    for c in text.chars() {
        match c {
            '<' => in_tag = true,
            '>' if in_tag => {
                in_tag = false;
                out.push(' ');
            }
            _ if in_tag => {}
            _ => out.push(c),
        }
    }
    let out = out.replace("&amp;", "&").replace('’', "'").to_lowercase();
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `phrase` occurs in `text` as whole words: no letter, digit or `.` right before it, no letter
/// or digit right after it (and no `.` + digit, as in `5.55`).
fn has_phrase(text: &str, phrase: &str) -> bool {
    let bytes = text.as_bytes();
    text.match_indices(phrase).any(|(i, _)| {
        let before = i.checked_sub(1).map(|j| bytes[j]);
        let end = i + phrase.len();
        let after = bytes.get(end).copied();
        let after2 = bytes.get(end + 1).copied();
        let word = |b: u8| b.is_ascii_alphanumeric();
        !before.is_some_and(|b| word(b) || b == b'.')
            && !after.is_some_and(word)
            && !(after == Some(b'.') && after2.is_some_and(|b| b.is_ascii_digit()))
    })
}

/// The sentences of a text (split after `.`, `!` or `?` followed by a space or the end, so
/// `5.5e` stays whole).
fn sentences(text: &str) -> Vec<&str> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut start = 0;
    for (i, b) in bytes.iter().enumerate() {
        let end = matches!(b, b'.' | b'!' | b'?') && bytes.get(i + 1).is_none_or(|n| *n == b' ');
        if end {
            out.push(text[start..=i].trim());
            start = i + 1;
        }
    }
    if start < text.len() {
        out.push(text[start..].trim());
    }
    out.into_iter().filter(|s| !s.is_empty()).collect()
}

fn says_2014(text: &str) -> bool {
    has_phrase(text, "2014")
}

fn any_of(text: &str, phrases: &[&str]) -> bool {
    phrases.iter().any(|p| has_phrase(text, p))
}

/// The sentence says "not" (or `isn't`, `incompatible`, `without`) somewhere.
fn negated(sentence: &str) -> bool {
    any_of(sentence, &NEGATIONS)
}

/// A sentence explicitly names both editions: a "both" pair (`2014 and 2024`, `5e/5.5e`), a
/// "both editions" phrase, or it says it is usable with a 2014 and a 2024 edition.
fn sentence_names_both(s: &str) -> bool {
    let pair = BOTH_PAIRS.iter().any(|(a, b)| {
        JOINS
            .iter()
            .any(|j| has_phrase(s, &format!("{a}{j}{b}")) || has_phrase(s, &format!("{b}{j}{a}")))
    });
    let usable = any_of(s, &USABLE_WITH) && says_2014(s) && any_of(s, &WORDS_2024);
    pair || usable || any_of(s, &BOTH_PHRASES)
}

/// The text names both editions in a sentence that is not negated.
fn names_both(text: &str) -> bool {
    sentences(text)
        .into_iter()
        .any(|s| !negated(s) && sentence_names_both(s))
}

/// The name presents the book as 2024: it says 2024 / 5.5e / D&D 5.5 / One D&D and not 2014.
fn name_says_2024(name: &str) -> bool {
    any_of(name, &WORDS_2024) && !says_2014(name)
}

/// The description presents the book as 2024: a sentence that is not negated says 2024, and the
/// description never says 2014 (naming both editions any other way makes no guess).
fn description_says_2024(description: &str) -> bool {
    !says_2014(description)
        && sentences(description)
            .into_iter()
            .any(|s| !negated(s) && any_of(s, &PHRASES_2024))
}

/// IM17: the edition a book presents itself as by its own `name` or `description`: `Dnd2024`,
/// `Any` (Both editions), or `None` when they state neither (the book is then 2014 unless
/// something else marks it).
#[must_use]
pub fn stated_edition(name: &str, description: &str) -> Option<Ruleset> {
    let name = plain(name);
    let description = plain(description);
    if names_both(&name) || names_both(&description) {
        return Some(Ruleset::Any);
    }
    let says_2024 =
        name_says_2024(&name) || (!says_2014(&name) && description_says_2024(&description));
    says_2024.then_some(Ruleset::Dnd2024)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_states_its_edition_only_in_so_many_words() {
        let of = |name: &str| stated_edition(name, "");
        assert_eq!(of("Ink & Quill (2024)"), Some(Ruleset::Dnd2024));
        assert_eq!(of("Ink & Quill 5.5e"), Some(Ruleset::Dnd2024));
        assert_eq!(of("Ink & Quill (2014/2024)"), Some(Ruleset::Any));
        assert_eq!(of("Ink & Quill (2014)"), None);
        assert_eq!(of("Ink & Quill 2025"), None);
        assert_eq!(of("Ink & Quill"), None);
        // the name wins over the description
        assert_eq!(stated_edition("Ink (2014)", "For the 2024 rules."), None);
        assert_eq!(
            stated_edition("Ink", "For the 2024 rules."),
            Some(Ruleset::Dnd2024)
        );
    }
}
