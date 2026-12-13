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
        .filter(|k| k.core && !placed(k.id, None))
        .filter(|k| match k.id {
            "skills" => !placed("abilities", Some("nested")),
            "slots" => !spell_table,
            _ => true,
        })
        .collect()
}
