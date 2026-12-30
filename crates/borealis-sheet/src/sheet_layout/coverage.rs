//! Which core block kinds a layout leaves out (spec §11.3), shared by the composed sheet's "not on
//! the sheet" list and the picker's "This layout leaves out" line, so the two always agree.

use super::{Block, BlockKind, Layout, CATALOGUE};

/// The core kinds no block of `layout` shows: no block of the kind, and no block whose
/// arrangement covers it (skills nested in the abilities, slots in a spell table).
#[must_use]
pub fn core_kinds_left_out(layout: &Layout) -> Vec<&'static BlockKind> {
    let blocks: Vec<&Block> = layout.pages.iter().flat_map(|p| &p.blocks).collect();
    let placed = |kind: &str, arrangement: Option<&str>| {
        blocks.iter().any(|b| {
            b.kind == kind && arrangement.is_none_or(|a| b.effective_arrangement() == Some(a))
        })
    };
    let spell_table = blocks
        .iter()
        .any(|b| b.kind == "spells" && b.effective_arrangement().is_some_and(|a| a != "by-level"));
    CATALOGUE
        .iter()
        .filter(|k| {
            k.core && !(placed(k.id, None) && (k.id != "features" || features_covered(&blocks)))
        })
        .filter(|k| match k.id {
            "skills" => !placed("abilities", Some("nested")),
            "slots" => !spell_table,
            _ => true,
        })
        .collect()
}

/// The values of a features block's `groups` option that together show every feature.
const FEATURE_GROUPS: [&str; 4] = ["class", "species", "feats", "other"];

/// Whether the features blocks show every group: one that shows them all, or one for each.
fn features_covered(blocks: &[&Block]) -> bool {
    let shown: Vec<Option<&str>> = blocks
        .iter()
        .filter(|b| b.kind == "features")
        .map(|b| {
            b.options
                .get("groups")
                .and_then(|v| v.as_str())
                .filter(|g| FEATURE_GROUPS.contains(g))
        })
        .collect();
    shown.contains(&None) || FEATURE_GROUPS.iter().all(|g| shown.contains(&Some(*g)))
}
