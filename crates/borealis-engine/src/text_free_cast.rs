//! The free cast of a spell an Aurora-format species or feat grants (GitHub #117).
//!
//! Aurora-format content grants a species' or feat's spells as plain `<grant type="Spell"
//! id="..." level="3"/>`: the grant has no uses or recharge. How often the spell is cast
//! without a slot is said only in the granting element's text ("you can cast the Longstrider
//! spell once per Long Rest", "(1/short rest)", "you regain the ability to do so when you finish
//! a long rest"). The bundled SRD content writes the same grant as `grant_spell` with a
//! `free_cast`; this module reads the text into that shape, deterministically:
//!
//! - the sentences that name the spell decide, with the sentences right after them that carry
//!   on about the same casting ("Once you cast it...", "You can cast each of these spells
//!   once..."). A spell cast at will or only as a ritual there gets no free cast.
//! - when no sentence names the spell (a name the text spells differently, "your chosen
//!   spells") or the naming sentences say nothing about rests, the whole text decides, unless
//!   it casts something at will.
//! - the recharge is a Short Rest when the text says "short rest" (`short or long rest`),
//!   else a Long Rest for "long rest", "per day" or "dawn". No rest wording: no free cast.
//! - uses: the proficiency bonus or an ability modifier when the text counts them so
//!   (`{{proficiency}} times`), two or three for "twice" / "three times", else one.
//! - the spell may also be cast with slots when the text says so ("using any spell slots you
//!   have").

use crate::custom_rules::{X_FREE_CAST, X_RESOURCE_COST, X_SPELL_MODE};
use crate::graph::{Graph, Node, NodeId};
use borealis_content::{Element, GrantRule};
use serde_json::{json, Value};

/// Element types whose plain spell grants say their free cast in text: a species, its traits
/// and lineage options, a feat.
const TEXT_GRANTERS: [&str; 7] = [
    "Racial Trait",
    "Race",
    "Sub Race",
    "Race Variant",
    "Species",
    "Feat",
    "Feat Feature",
];
/// Types above which the text of a granting element's ancestors is not read (the species or
/// feat itself describes every trait, not this spell).
const TOP_GRANTERS: [&str; 5] = ["Race", "Sub Race", "Race Variant", "Species", "Feat"];
/// The granting element and at most this many trait ancestors are read (a lineage's text above
/// its ability options).
const MAX_ANCESTORS: usize = 2;

/// The free cast of leveled spell `spell`, granted by `granter` with the plain Aurora grant `g`
/// (no spellcasting name, no `grant_spell` fields): read from the granting element's text,
/// then from the traits above it, up to the species or feat.
pub(crate) fn for_grant(
    graph: &Graph<'_>,
    granter: NodeId,
    g: &GrantRule,
    spell: &Node<'_>,
) -> Option<TextFreeCast> {
    let authored = [X_FREE_CAST, X_SPELL_MODE, X_RESOURCE_COST]
        .iter()
        .any(|k| g.extra.attributes.contains_key(*k));
    if authored || g.spellcasting.is_some() || crate::spells::spell_level(spell.e) == 0 {
        return None;
    }
    let chain = std::iter::successors(Some(granter), |n| graph.nodes[*n].parent);
    for node in chain.take(MAX_ANCESTORS + 1) {
        let el = &graph.nodes[node].e.el;
        if !TEXT_GRANTERS.contains(&el.ty.as_str()) {
            return None;
        }
        let texts = texts_of(el);
        let texts: Vec<&str> = texts.iter().map(String::as_str).collect();
        if let Some(found) = read(&texts, &spell.e.el.name) {
            return Some(found);
        }
        if TOP_GRANTERS.contains(&el.ty.as_str()) {
            return None;
        }
    }
    None
}

/// An element's sheet descriptions and usage (the short text that names the uses), then its
/// description.
fn texts_of(el: &Element) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    if let Some(sheet) = &el.sheet {
        for d in &sheet.descriptions {
            out.push(d.text.clone());
            out.extend(d.usage.clone());
        }
        out.extend(sheet.usage.clone());
    }
    out.push(el.description.clone());
    out
}

/// A free cast read from text: the `free_cast` object of a `grant_spell` and its
/// `also_with_slots`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextFreeCast {
    /// `{"uses": .., "recharge": ..}`, as [`crate::spell_rules`] reads `free_cast`.
    pub free_cast: Value,
    /// The text lets the spell be cast with spell slots as well.
    pub also_with_slots: bool,
}

/// Words that cast a spell without limit.
const AT_WILL: [&str; 3] = [
    "at will",
    "unlimited number of times",
    "any number of times",
];
/// Words of a ritual-only casting.
const RITUAL: [&str; 2] = ["as a ritual", "as rituals"];
/// Starts of a sentence that carries on about the casting the sentence before named.
const CONTINUES: [&str; 13] = [
    "once ",
    "you regain",
    "you must finish",
    "you can't",
    "you cannot",
    "after you cast",
    "when you cast",
    "you can cast each",
    "you can cast either",
    "you can cast these",
    "you can cast them",
    "you can cast it",
    "each of these",
];
/// Words of casting with slots.
const WITH_SLOTS: [&str; 7] = [
    "using any spell slot",
    "with any spell slot",
    "using spell slots",
    "using a spell slot",
    "with a spell slot",
    "using your spell slots",
    "spell slots you have",
];
/// How many sentences after a naming one may carry on about its casting.
const MAX_CONTINUED: usize = 2;

/// Read the free cast of spell `spell_name` from the granting element's texts (its sheet
/// descriptions, then its description; HTML is fine). `None`: cast at will, only as a ritual,
/// or no limited free cast is written.
#[must_use]
pub fn read(texts: &[&str], spell_name: &str) -> Option<TextFreeCast> {
    let texts: Vec<String> = texts.iter().map(|t| normalize(t)).collect();
    let whole = texts.join(" ");
    let name = normalize(spell_name);
    let mut named = false;
    for t in &texts {
        let sentences = sentences(t);
        for (i, s) in sentences.iter().enumerate() {
            if name.is_empty() || !s.contains(&name) {
                continue;
            }
            named = true;
            if has_any(s, &AT_WILL) || (has_any(s, &RITUAL) && recharge(s).is_none()) {
                return None;
            }
            let window = continued(&sentences, i);
            if let Some(r) = recharge(&window) {
                return Some(cast(&window, r, &whole));
            }
        }
    }
    if !named && has_any(&whole, &AT_WILL) {
        return None;
    }
    recharge(&whole).map(|r| cast(&whole, r, &whole))
}

/// Sentence `i` and the ones right after it that carry on about the same casting.
fn continued(sentences: &[&str], i: usize) -> String {
    let mut out = sentences[i].to_string();
    for next in sentences.iter().skip(i + 1).take(MAX_CONTINUED) {
        if !CONTINUES.iter().any(|c| next.starts_with(c)) {
            break;
        }
        out.push(' ');
        out.push_str(next);
    }
    out
}

fn cast(window: &str, recharge: &str, whole: &str) -> TextFreeCast {
    TextFreeCast {
        free_cast: json!({"uses": uses(window), "recharge": recharge}),
        also_with_slots: with_slots(whole),
    }
}

/// The recharge the text names: `short_rest`, `long_rest` or none.
fn recharge(t: &str) -> Option<&'static str> {
    if ["short rest", "short or long rest", "1/short"]
        .iter()
        .any(|w| t.contains(w))
    {
        Some("short_rest")
    } else if t.contains("long rest")
        || t.contains("1/day")
        || t.contains("per day")
        || t.contains("dawn")
    {
        Some("long_rest")
    } else {
        None
    }
}

/// Uses per recharge: `"proficiency"`, an ability name, or a count.
fn uses(t: &str) -> Value {
    if t.contains("{{proficiency}}") || t.contains("proficiency bonus") {
        return json!("proficiency");
    }
    for a in crate::ids::ABILITIES {
        if t.contains(&format!("{{{{{a}:modifier}}}}")) || t.contains(&format!("{a} modifier")) {
            return json!(a);
        }
    }
    if t.contains("three times") {
        json!(3)
    } else if t.contains("twice") {
        json!(2)
    } else {
        json!(1)
    }
}

/// Does the text let the spell be cast with slots too (not "without expending a spell slot")?
fn with_slots(t: &str) -> bool {
    WITH_SLOTS.iter().any(|p| {
        t.match_indices(p).any(|(at, _)| {
            let before = &t[..at];
            let start = before
                .char_indices()
                .rev()
                .nth(NEGATION_REACH - 1)
                .map_or(0, |(i, _)| i);
            !before[start..].contains("without")
        })
    })
}

/// How far before a slot phrase a "without" negates it ("without expending a spell slot").
const NEGATION_REACH: usize = 20;

fn has_any(t: &str, words: &[&str]) -> bool {
    words.iter().any(|w| t.contains(w))
}

/// Lower case, tags dropped, curly apostrophes straight, single spaces.
pub(crate) fn normalize(t: &str) -> String {
    crate::play_rules::plain_text(t)
        .to_lowercase()
        .replace(['\u{2019}', '\u{2018}'], "'")
}

/// Sentences of normalized text (split after `.`, `;`, `!` or `?` and a space).
pub(crate) fn sentences(t: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let bytes = t.as_bytes();
    for (i, b) in bytes.iter().enumerate() {
        if matches!(b, b'.' | b';' | b'!' | b'?') && bytes.get(i + 1) == Some(&b' ') {
            out.push(t[start..=i].trim());
            start = i + 1;
        }
    }
    let rest = t[start..].trim();
    if !rest.is_empty() {
        out.push(rest);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fc(texts: &[&str], spell: &str) -> Option<(Value, Value, bool)> {
        read(texts, spell).map(|r| {
            (
                r.free_cast["uses"].clone(),
                r.free_cast["recharge"].clone(),
                r.also_with_slots,
            )
        })
    }

    #[test]
    fn once_per_long_rest_with_slots_too() {
        let sheet = "You know the Druidcraft cantrip, and you can cast the Longstrider spell once \
                     per Long Rest. Wisdom is your spellcasting ability for the spells you cast with \
                     this trait. You can also cast this spell using any spell slots you have of the \
                     appropriate level.";
        assert_eq!(
            fc(&[sheet], "Longstrider"),
            Some((json!(1), json!("long_rest"), true))
        );
    }

    #[test]
    fn regain_on_a_short_or_long_rest_in_the_next_sentence() {
        let d = "<p>You can cast the Misty Step spell once using this trait. You regain the \
                 ability to do so when you finish a short or long rest.</p>";
        assert_eq!(
            fc(&[d], "Misty Step"),
            Some((json!(1), json!("short_rest"), false))
        );
    }

    #[test]
    fn a_sheet_usage_style_note() {
        let sheet = "You know the thaumaturgy cantrip. You can cast the hellish rebuke spell as a \
                     2nd-level spell (1/long rest). (Charisma)";
        assert_eq!(
            fc(&[sheet], "Hellish Rebuke"),
            Some((json!(1), json!("long_rest"), false))
        );
    }

    #[test]
    fn without_a_slot_is_not_with_slots() {
        let d = "You can cast it once without expending a spell slot, and you regain the ability \
                 to do so when you finish a long rest.";
        assert_eq!(
            fc(&[d], "Detect Magic"),
            Some((json!(1), json!("long_rest"), false))
        );
    }

    #[test]
    fn proficiency_bonus_times() {
        let sheet =
            "You can cast the Speak with Animals spell {{proficiency}} times per Long Rest.";
        assert_eq!(
            fc(&[sheet], "Speak with Animals"),
            Some((json!("proficiency"), json!("long_rest"), false))
        );
    }

    #[test]
    fn at_will_and_ritual_spells_have_no_free_cast() {
        let d = "You know the poison spray cantrip. You can cast animal friendship an unlimited \
                 number of times with this trait. Starting at 3rd level, you can also cast \
                 suggestion with this trait. Once you cast it, you can't do so again until you \
                 finish a long rest.";
        assert_eq!(fc(&[d], "Animal Friendship"), None);
        assert_eq!(
            fc(&[d], "Suggestion"),
            Some((json!(1), json!("long_rest"), false))
        );
        let ritual =
            "You can use your mark to cast the alarm spell as a ritual. You can also cast \
                      arcane lock once per long rest.";
        assert_eq!(fc(&[ritual], "Alarm"), None);
        assert_eq!(
            fc(&[ritual], "Arcane Lock"),
            Some((json!(1), json!("long_rest"), false))
        );
    }

    #[test]
    fn no_rest_wording_no_free_cast() {
        assert_eq!(
            fc(&["You know the spell speak with dead."], "Speak with Dead"),
            None
        );
    }

    #[test]
    fn the_whole_text_decides_when_no_sentence_names_the_spell() {
        let d = "You learn two spells of your choice. You can cast each of these spells once \
                 without a spell slot, and you regain the ability to cast them in this way when \
                 you finish a Long Rest. You can also cast these spells using any spell slots \
                 you have.";
        assert_eq!(
            fc(&[d], "Bless"),
            Some((json!(1), json!("long_rest"), true))
        );
        assert_eq!(
            fc(&["You can cast your chosen spell at will."], "Bless"),
            None
        );
    }
}
