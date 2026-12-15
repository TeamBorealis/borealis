//! Inventory, equipment, attunement and money commands.

use super::selection::prune;
use super::{CmdResult, CommandError, CommandOutcome};
use crate::engine::Engine;
use crate::inventory::{item_facts, ItemFacts};
use crate::money::Coin;
use crate::rolled;
use crate::state::{CharacterState, EquipSlot, InventoryItem};
use std::collections::HashMap;

fn index_of(state: &CharacterState, uid: &str) -> Result<usize, CommandError> {
    state
        .inventory
        .items
        .iter()
        .position(|i| i.uid == uid)
        .ok_or_else(|| CommandError::Inventory(format!("no item {uid}")))
}

pub(super) fn next_uid(state: &CharacterState) -> String {
    let n = state
        .inventory
        .items
        .iter()
        .filter_map(|i| {
            i.uid
                .strip_prefix("item-")
                .and_then(|n| n.parse::<u32>().ok())
        })
        .max()
        .unwrap_or(0);
    format!("item-{}", n + 1)
}

/// Can inventory line `i` be equipped (an unknown item counts as equippable)?
fn can_equip(engine: &Engine, state: &CharacterState, i: usize) -> bool {
    let uni = engine.universe(state.ruleset);
    uni.get(&state.inventory.items[i].item)
        .is_none_or(|e| crate::item_base::effective_facts(uni, e).equippable)
}

/// Add an item with a generated uid.
///
/// # Errors
/// [`CommandError::Inventory`] if the item is not installed.
pub fn add_item(engine: &Engine, state: &CharacterState, item: &str, amount: u32) -> CmdResult {
    if !engine.has_element(state.ruleset, item) {
        return Err(CommandError::Inventory(format!("unknown item {item}")));
    }
    let mut next = state.clone();
    let mut it = InventoryItem::new(next_uid(state), item);
    it.amount = amount.max(1);
    if is_inventory_hidden(engine, state, item) {
        hide_line(&mut it);
    }
    next.inventory
        .items
        .push(rolled::with_rolls(engine.universe(state.ruleset), &it));
    Ok(CommandOutcome::new(next))
}

/// Add `base` adorned by `adorner` (a magic item layered on a base item) as one new line. The
/// adorner alone decides the hidden-item defaults of [`add_item`].
///
/// # Errors
/// [`CommandError::Inventory`] if either item is not installed.
pub fn add_adorned_item(
    engine: &Engine,
    state: &CharacterState,
    base: &str,
    adorner: &str,
    amount: u32,
) -> CmdResult {
    let added = add_item(engine, state, base, amount)?.state;
    let uid = added
        .inventory
        .items
        .last()
        .map(|i| i.uid.clone())
        .ok_or_else(|| CommandError::Inventory(format!("{base} was not added")))?;
    let mut out = set_adorner(engine, &added, &uid, Some(adorner))?;
    let hidden = is_inventory_hidden(engine, state, adorner);
    if let Some(line) = out.state.inventory.items.iter_mut().find(|i| i.uid == uid) {
        let fresh = InventoryItem::new("", "");
        (line.hidden, line.card, line.sidebar) = (fresh.hidden, fresh.card, fresh.sidebar);
        if hidden {
            hide_line(line);
        }
    }
    Ok(out)
}

/// Does the item carry Aurora's `inventory-hidden` setter (its proxy items do)?
fn is_inventory_hidden(engine: &Engine, state: &CharacterState, item: &str) -> bool {
    engine
        .universe(state.ruleset)
        .get(item)
        .and_then(|e| e.el.setter_value("inventory-hidden"))
        .is_some_and(|v| v.trim().eq_ignore_ascii_case("true"))
}

/// Aurora's new line of an `inventory-hidden` item: left out of the sheet inventory, no item
/// card, not in the sidebar (the user can turn each back on).
pub(super) fn hide_line(line: &mut InventoryItem) {
    line.hidden = true;
    line.card = false;
    line.sidebar = false;
}

/// The rolled resource `resource` of inventory line `uid` and its dice.
fn rolled_line(
    engine: &Engine,
    state: &CharacterState,
    uid: &str,
    resource: &str,
) -> Result<(usize, rolled::Dice), CommandError> {
    let i = index_of(state, uid)?;
    let line = &state.inventory.items[i];
    rolled::line_resources(engine.universe(state.ruleset), line)
        .into_iter()
        .find(|(id, _)| id == resource)
        .map(|(_, d)| (i, d))
        .ok_or_else(|| {
            CommandError::Inventory(format!("{} has no rolled resource {resource}", line.item))
        })
}

/// Enter the maximum of a dice-valued resource of an item (the player rolled it at the table).
///
/// # Errors
/// [`CommandError::Inventory`] for unknown lines or resources, or a value the dice cannot roll.
pub fn set_rolled_max(
    engine: &Engine,
    state: &CharacterState,
    uid: &str,
    resource: &str,
    value: u32,
) -> CmdResult {
    let (i, dice) = rolled_line(engine, state, uid, resource)?;
    if !(dice.min()..=dice.max()).contains(&value) {
        return Err(CommandError::Inventory(format!(
            "{value} is outside {}..{} for {resource}",
            dice.min(),
            dice.max()
        )));
    }
    let mut next = state.clone();
    next.inventory.items[i]
        .rolled_max
        .insert(resource.to_string(), value);
    Ok(CommandOutcome::new(next))
}

/// Roll the maximum of a dice-valued resource of an item again.
///
/// # Errors
/// [`CommandError::Inventory`] for unknown lines or resources.
pub fn reroll_max(engine: &Engine, state: &CharacterState, uid: &str, resource: &str) -> CmdResult {
    let (i, dice) = rolled_line(engine, state, uid, resource)?;
    let mut next = state.clone();
    next.inventory.items[i]
        .rolled_max
        .insert(resource.to_string(), dice.roll());
    Ok(CommandOutcome::new(next))
}

/// Remove an item (and prune selections its rules opened).
///
/// # Errors
/// [`CommandError::Inventory`] for unknown uids.
pub fn remove_item(engine: &Engine, state: &CharacterState, uid: &str) -> CmdResult {
    let i = index_of(state, uid)?;
    let mut next = state.clone();
    let gone = next.inventory.items.remove(i);
    // a pick's item the user deletes stays deleted: the pick is not asked to add it again
    for link in [gone.infusion_link, gone.infusion_layer_link]
        .into_iter()
        .flatten()
    {
        if !next.inventory.infusion_declined.contains(&link) {
            next.inventory.infusion_declined.push(link);
        }
    }
    next.inventory.listed_attacks.retain(|u| u != uid);
    next.inventory.attack_abilities.remove(uid);
    Ok(CommandOutcome::new(prune(engine, &next)))
}

/// Is inventory line `i` a weapon (what Aurora's "Add to Attacks & Spellcasting" asks)?
fn is_weapon(engine: &Engine, state: &CharacterState, i: usize) -> bool {
    let uni = engine.universe(state.ruleset);
    crate::item_base::used_as(uni, &state.inventory.items[i]).is_some_and(|e| item_facts(e).weapon)
}

/// Keep (`listed`) or stop keeping a weapon's line in the attacks table while it is not held
/// (Aurora's "Add to Attacks & Spellcasting"). A held weapon has its line either way.
///
/// # Errors
/// [`CommandError::Inventory`] for unknown uids or a line that is not a weapon.
pub fn list_attack(engine: &Engine, state: &CharacterState, uid: &str, listed: bool) -> CmdResult {
    let i = index_of(state, uid)?;
    if listed && !is_weapon(engine, state, i) {
        return Err(CommandError::Inventory(
            "only a weapon can be added to the attacks".into(),
        ));
    }
    let mut next = state.clone();
    let list = &mut next.inventory.listed_attacks;
    list.retain(|u| u != uid);
    if listed {
        list.push(uid.to_string());
    }
    Ok(CommandOutcome::new(next))
}

/// Pick the ability attack line `uid` (a weapon's inventory uid, or `unarmed`) uses, or go
/// back to the rules' choice (`None`).
///
/// # Errors
/// [`CommandError::Inventory`] for an unknown line or ability.
pub fn set_attack_ability(
    engine: &Engine,
    state: &CharacterState,
    uid: &str,
    ability: Option<&str>,
) -> CmdResult {
    if uid != crate::gear::UNARMED_UID {
        let i = index_of(state, uid)?;
        if !is_weapon(engine, state, i) {
            return Err(CommandError::Inventory(format!("{uid} is not a weapon")));
        }
    }
    let mut next = state.clone();
    match ability {
        None => {
            next.inventory.attack_abilities.remove(uid);
        }
        Some(a) => {
            let id = crate::ids::ABILITIES
                .iter()
                .find(|x| x.eq_ignore_ascii_case(a.trim()))
                .ok_or_else(|| CommandError::Inventory(format!("unknown ability {a}")))?;
            next.inventory
                .attack_abilities
                .insert(uid.to_string(), (*id).to_string());
        }
    }
    Ok(CommandOutcome::new(next))
}

/// Apply a magic item (adorner) on top of a base item.
///
/// # Errors
/// [`CommandError::Inventory`] for unknown uids or adorners.
pub fn set_adorner(
    engine: &Engine,
    state: &CharacterState,
    uid: &str,
    adorner: Option<&str>,
) -> CmdResult {
    let i = index_of(state, uid)?;
    if let Some(a) = adorner {
        if !engine.has_element(state.ruleset, a) {
            return Err(CommandError::Inventory(format!("unknown item {a}")));
        }
    }
    let mut next = state.clone();
    next.inventory.items[i].adorner = adorner.map(String::from);
    next.inventory.items[i] =
        rolled::with_rolls(engine.universe(state.ruleset), &next.inventory.items[i]);
    Ok(CommandOutcome::new(prune(engine, &next)))
}

/// Equip an item, handling hands and armor. An attunable item is attuned when the limit allows;
/// otherwise it is equipped unattuned and a warning is returned.
///
/// # Errors
/// [`CommandError::Inventory`] for unknown uids or items without an equip slot.
pub fn equip(
    engine: &Engine,
    state: &CharacterState,
    uid: &str,
    requested: Option<EquipSlot>,
) -> CmdResult {
    let i = index_of(state, uid)?;
    let (facts_of, adorner_requires, limit) = engine.with_evaluation(state, |ev| {
        let facts: HashMap<String, ItemFacts> = state
            .inventory
            .items
            .iter()
            .filter_map(|it| {
                ev.uni
                    .get(&it.item)
                    .map(|e| (it.uid.clone(), crate::item_base::effective_facts(ev.uni, e)))
            })
            .collect();
        let adorner = state.inventory.items[i]
            .adorner
            .as_deref()
            .and_then(|a| ev.uni.get(a))
            .is_some_and(|a| item_facts(a).requires_attunement);
        (facts, adorner, ev.limit)
    });
    let facts = facts_of
        .get(uid)
        .cloned()
        .ok_or_else(|| CommandError::Inventory("the item is not installed".into()))?;
    if !facts.equippable {
        return Err(CommandError::Inventory(
            "this item cannot be equipped".into(),
        ));
    }
    let primary_taken = state
        .inventory
        .items
        .iter()
        .any(|x| x.equipped == Some(EquipSlot::PrimaryHand) && x.uid != uid);
    let slot = requested.unwrap_or(if facts.body_armor {
        EquipSlot::Armor
    } else if facts.shield {
        EquipSlot::SecondaryHand
    } else if facts.weapon && (!primary_taken || facts.two_handed) {
        EquipSlot::PrimaryHand
    } else if facts.weapon {
        EquipSlot::SecondaryHand
    } else {
        EquipSlot::Worn
    });
    let mut next = state.clone();
    if slot != EquipSlot::Worn {
        for it in &mut next.inventory.items {
            if it.uid != uid && it.equipped == Some(slot) {
                clear_equipped(it);
            }
        }
    }
    let holds_both = facts.two_handed || next.inventory.items[i].versatile;
    if slot == EquipSlot::PrimaryHand && holds_both {
        for it in &mut next.inventory.items {
            if it.uid != uid && it.equipped == Some(EquipSlot::SecondaryHand) {
                clear_equipped(it);
            }
        }
    }
    if slot == EquipSlot::SecondaryHand {
        for it in &mut next.inventory.items {
            let primary_two_handed = facts_of.get(&it.uid).is_some_and(|f| f.two_handed);
            if it.uid != uid && it.equipped == Some(EquipSlot::PrimaryHand) {
                if primary_two_handed {
                    clear_equipped(it);
                } else {
                    it.versatile = false;
                }
            }
        }
        next.inventory.items[i].versatile = false;
    }
    next.inventory.items[i].equipped = Some(slot);
    next.inventory.items[i].attuned = false;
    let mut warnings = Vec::new();
    if facts.requires_attunement || adorner_requires {
        let inv = engine.derive_with(&next, false).inventory;
        let used = inv.attuned;
        let restricted = inv
            .items
            .iter()
            .find(|l| l.uid == uid && l.attunement_barred);
        if let Some(line) = restricted {
            warnings.push(format!(
                "{}: the item is equipped but not attuned",
                barred_message(line)
            ));
        } else if used < limit {
            next.inventory.items[i].attuned = true;
        } else {
            warnings.push(format!(
                "attunement limit of {limit} reached: the item is equipped but not attuned"
            ));
        }
    }
    let next = prune(engine, &next);
    warnings.extend(super::withheld::withheld_grant_warnings(engine, &next, uid));
    let mut out = CommandOutcome::new(next);
    out.warnings = warnings;
    Ok(out)
}

/// Switch "Override requirements" (U12) on line `uid`: while on, the elements the item grants
/// apply even if their own requirements fail. Stored on the line; off is Aurora's behaviour.
///
/// # Errors
/// [`CommandError::Inventory`] for unknown uids.
pub fn set_requirements_override(
    engine: &Engine,
    state: &CharacterState,
    uid: &str,
    on: bool,
) -> CmdResult {
    let i = index_of(state, uid)?;
    let mut next = state.clone();
    next.inventory.items[i].override_requirements = on;
    Ok(CommandOutcome::new(prune(engine, &next)))
}

/// "Moonblade requires attunement by an elf or half-elf of neutral good alignment".
fn barred_message(line: &crate::snapshot::ItemSnapshot) -> String {
    format!(
        "{} requires attunement {}",
        line.name,
        line.attunement_restriction
            .as_deref()
            .unwrap_or("by someone else")
    )
}

fn clear_equipped(it: &mut InventoryItem) {
    it.equipped = None;
    it.attuned = false;
    it.versatile = false;
}

/// Unequip an item (this also ends attunement).
///
/// # Errors
/// [`CommandError::Inventory`] for unknown uids.
pub fn unequip(engine: &Engine, state: &CharacterState, uid: &str) -> CmdResult {
    let i = index_of(state, uid)?;
    let mut next = state.clone();
    let it = &mut next.inventory.items[i];
    it.equipped = None;
    it.attuned = false;
    it.versatile = false;
    Ok(CommandOutcome::new(prune(engine, &next)))
}

/// Attune to an equipped item that requires it.
///
/// # Errors
/// [`CommandError::Inventory`] if not equipped, not attunable, or the limit is reached.
pub fn attune(engine: &Engine, state: &CharacterState, uid: &str) -> CmdResult {
    let i = index_of(state, uid)?;
    // gear without an equip slot is attuned while carried; anything else is equipped first
    if state.inventory.items[i].equipped.is_none() && can_equip(engine, state, i) {
        return Err(CommandError::Inventory("equip the item first".into()));
    }
    let snap = engine.derive_with(state, false);
    let line = snap
        .inventory
        .items
        .iter()
        .find(|l| l.uid == uid)
        .ok_or_else(|| CommandError::Inventory("unknown item".into()))?;
    if !line.requires_attunement {
        return Err(CommandError::Inventory(
            "this item does not require attunement".into(),
        ));
    }
    if line.attunement_barred && !line.attuned {
        return Err(CommandError::Inventory(barred_message(line)));
    }
    if snap.inventory.attuned >= snap.inventory.attunement_limit && !line.attuned {
        return Err(CommandError::Inventory(format!(
            "attunement limit of {} reached",
            snap.inventory.attunement_limit
        )));
    }
    let mut next = state.clone();
    next.inventory.items[i].attuned = true;
    Ok(CommandOutcome::new(prune(engine, &next)))
}

/// End attunement without unequipping.
///
/// # Errors
/// [`CommandError::Inventory`] for unknown uids.
pub fn unattune(engine: &Engine, state: &CharacterState, uid: &str) -> CmdResult {
    let i = index_of(state, uid)?;
    let mut next = state.clone();
    next.inventory.items[i].attuned = false;
    Ok(CommandOutcome::new(prune(engine, &next)))
}

/// Move an item to a storage container (`None` = carried).
///
/// # Errors
/// [`CommandError::Inventory`] for unknown uids or containers.
pub fn move_to_storage(state: &CharacterState, uid: &str, storage: Option<&str>) -> CmdResult {
    let i = index_of(state, uid)?;
    if let Some(s) = storage {
        if !state.inventory.storages.iter().any(|x| x == s) {
            return Err(CommandError::Inventory(format!("no storage called {s}")));
        }
    }
    let mut next = state.clone();
    let it = &mut next.inventory.items[i];
    it.storage = storage.map(String::from);
    if it.storage.is_some() {
        it.equipped = None;
        it.attuned = false;
    }
    Ok(CommandOutcome::new(next))
}

/// Add coins.
#[must_use]
pub fn deposit(state: &CharacterState, coin: Coin, n: u64) -> CharacterState {
    let mut next = state.clone();
    next.inventory.coins = state.inventory.coins.deposit(coin, n);
    next
}

/// Set the count of one denomination (a typed amount); the other coins stay as they are.
#[must_use]
pub fn set_coins(state: &CharacterState, coin: Coin, n: u64) -> CharacterState {
    let mut next = state.clone();
    next.inventory.coins = state.inventory.coins.with_count(coin, n);
    next
}

/// Remove coins with make-change.
///
/// # Errors
/// [`CommandError::Money`] when the total value is insufficient.
pub fn withdraw(state: &CharacterState, coin: Coin, n: u64) -> CmdResult {
    let coins = state
        .inventory
        .coins
        .withdraw(coin, n)
        .ok_or_else(|| CommandError::Money("not enough money".into()))?;
    let mut next = state.clone();
    next.inventory.coins = coins;
    Ok(CommandOutcome::new(next))
}
