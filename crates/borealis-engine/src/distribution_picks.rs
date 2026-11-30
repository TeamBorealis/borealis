//! Characters saved before GitHub #69 keep their background ability scores.
//!
//! A 2024 background's `ability_distribution` used to be one list of every combination; the
//! character stored the 1-based index of its entry. The distribution is now the two-step choice
//! of the core pack's combination elements ([`crate::custom_rules::two_step_combination`]), so
//! the stored index is rewritten into the same allocation: the "+2, +1" option with its two
//! ability picks, or the "+1, +1, +1" option.

use crate::custom_rules::{customized_increase_id, distribution_choices, two_step_combination};
use crate::ids::ability_index;
use crate::state::{CharacterState, Choice, Selection, SlotKey};
use borealis_content::{ContentStore, Rule};

/// Rule indices of a combination's "+2, +1" option: its +2 pick, then its +1 pick.
const PLUS_TWO_RULE: u32 = 0;
const PLUS_ONE_RULE: u32 = 1;

/// Rewrite every stored list entry of a background distribution that is now two steps. Returns
/// how many stored choices were rewritten; a second run finds none.
#[must_use]
pub fn migrate(state: &mut CharacterState, store: &ContentStore) -> usize {
    let mut changed = 0;
    let mut out: Vec<Selection> = Vec::with_capacity(state.selections.len());
    for sel in &state.selections {
        match two_step_picks(sel, store) {
            Some(picks) => {
                changed += 1;
                for p in picks {
                    // the slot's own choice replaces the entry; a pick already stored in one of
                    // the combination's slots is kept
                    let taken = p.slot != sel.slot
                        && out
                            .iter()
                            .chain(&state.selections)
                            .any(|s| s.slot == p.slot);
                    if !taken {
                        out.push(p);
                    }
                }
            }
            None => out.push(sel.clone()),
        }
    }
    if changed > 0 {
        state.selections = out;
    }
    changed
}

/// The selections that replace one stored list entry, when `sel` is one of a two-step
/// distribution (the slot's own choice first).
fn two_step_picks(sel: &Selection, store: &ContentStore) -> Option<Vec<Selection>> {
    let Choice::ListItem(item) = sel.choice else {
        return None;
    };
    let owner = store.get(&sel.slot.owner)?;
    let Rule::Custom(rule) = owner
        .element
        .rules
        .get(usize::try_from(sel.slot.rule).ok()?)?
    else {
        return None;
    };
    let base = two_step_combination(rule)?;
    let alloc = distribution_choices(rule)
        .into_iter()
        .nth(usize::try_from(item).ok()?.checked_sub(1)?)?;
    let choose = |slot: SlotKey, id: String| Selection {
        slot,
        choice: Choice::Element(id),
        replace_level: None,
    };
    let two = alloc.iter().find(|(_, n)| *n == 2);
    let one = alloc.iter().find(|(_, n)| *n == 1);
    let picks = match (two, one, alloc.len()) {
        (Some((a2, _)), Some((a1, _)), 2) => {
            let plus = format!("{base}_1");
            vec![
                choose(sel.slot.clone(), plus.clone()),
                choose(
                    SlotKey::new(plus.clone(), PLUS_TWO_RULE, 1),
                    customized_increase_id(ability_index(a2)?, 2),
                ),
                choose(
                    SlotKey::new(plus, PLUS_ONE_RULE, 1),
                    customized_increase_id(ability_index(a1)?, 1),
                ),
            ]
        }
        (None, Some(_), 3) => vec![choose(sel.slot.clone(), format!("{base}_2"))],
        _ => return None,
    };
    Some(picks)
}
