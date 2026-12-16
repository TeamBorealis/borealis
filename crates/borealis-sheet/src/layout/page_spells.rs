//! Spellcasting drawers the block composer places: the cast strip and slot trackers
//! (`spells_slots`), the spell table split by level with "Nth level (cont.)" bands
//! (`spells_table`), and the rows a caster lists.

#[path = "spells_slots.rs"]
pub(crate) mod spells_slots;
#[path = "spells_table.rs"]
pub(crate) mod spells_table;
pub(super) use spells_table::pip_shape;

use crate::model_types::{CasterData, SpellRow};

/// Gap between blocks.
pub(crate) const BLOCK_GAP: f32 = 7.0;

/// A listed row with its index in the full `cantrips + spells` order (the field id index).
pub(crate) fn listed_rows(c: &CasterData, include_unprepared: bool) -> Vec<(usize, &SpellRow)> {
    let cantrips = c.cantrips.iter().enumerate().map(|(i, r)| (i + 1, r));
    let spells = c.listed(include_unprepared).into_iter().filter_map(|r| {
        let at = c.spells.iter().position(|s| std::ptr::eq(s, r))?;
        Some((c.cantrips.len() + at + 1, r))
    });
    cantrips.chain(spells).collect()
}
