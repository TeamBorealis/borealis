//! Which edition an imported Aurora character is built in.
//!
//! Aurora's character file names no edition, and Aurora itself has none: a character simply
//! registers elements of whatever books it uses. The character's defining choices decide, in this
//! order: its class (classes never cross editions, R4), its subclass, its species and its
//! background (both of which a character may take from the other edition, IM8). The first one the
//! installed content tags with one edition wins. Nothing is counted: a character registers many
//! shared proficiency, language and item elements, and the book that defines them may be tagged
//! with either edition, so a count would let them outvote the class. With no edition-specific
//! defining choice (nothing chosen, or only edition-neutral or uninstalled content) the character
//! is 2014, as Aurora characters were before its 2024 content.

use borealis_content::Ruleset;
use borealis_engine::universe::{EditionStatus, Universe};
use borealis_migrate::dom::XmlElement;

/// The defining element types, most decisive first. Aurora calls a species `Race`.
const DECIDING_TYPES: [&[&str]; 4] = [
    &["Class"],
    &["Archetype"],
    &["Race", "Sub Race", "Species"],
    &["Background"],
];

/// The edition of the character whose `<build>` section is `build`.
pub(crate) fn character_edition(build: &XmlElement, uni: &Universe) -> Ruleset {
    let ids = registered_ids(build);
    DECIDING_TYPES
        .iter()
        .find_map(|types| {
            ids.iter()
                .filter_map(|id| uni.get(id))
                .filter(|u| types.contains(&u.el.ty.as_str()))
                .find_map(|u| authored_edition(&u.edition, u.el.ruleset))
        })
        .unwrap_or(Ruleset::Dnd2014)
}

/// The one edition an element was authored for (`None` for edition-neutral or untagged content).
fn authored_edition(status: &EditionStatus, tag: Option<Ruleset>) -> Option<Ruleset> {
    match status {
        EditionStatus::Foreign { from, .. } => Some(*from),
        EditionStatus::Native => tag.filter(|r| *r != Ruleset::Any),
    }
}

/// Every element id the file registers, in file order: the element tree, then the `sum` manifest.
fn registered_ids(build: &XmlElement) -> Vec<String> {
    fn walk(e: &XmlElement, out: &mut Vec<String>) {
        for c in e.elements().filter(|c| c.name == "element") {
            out.extend(
                ["registered", "id"]
                    .into_iter()
                    .filter_map(|a| c.attr(a).filter(|v| !v.is_empty()))
                    .map(str::to_string),
            );
            walk(c, out);
        }
    }
    let mut out = Vec::new();
    for section in ["elements", "sum"] {
        if let Some(s) = build.child(section) {
            walk(s, &mut out);
        }
    }
    out
}
