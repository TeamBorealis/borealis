//! Companions beyond the one content grants (GitHub #13, decision U16(c)).
//!
//! The granted companion is the creature a `Companion` select holds; its name stays in
//! `details.companion_name` and its picture in the UI extras, as before. What this module adds is
//! saved under the top-level `companions` key:
//! - `granted`: the user's notes, traits and bonuses for the granted companion;
//! - `primary_granted_slot`: the original granted companion’s stable selection slot;
//! - `feature_granted`: named, independent edits for further selected companion slots;
//! - `added`: companions the user added by hand, each with its own creature, name, picture,
//!   notes, traits and bonuses.
//!
//! The key is left out when there is nothing in it, so a character with zero or one companion
//! and no edits is written byte for byte as before. Loading is lenient: a broken entry is dropped
//! or repaired and never stops the character loading. Keys this version does not know are kept.
//! Older apps (1.2.x) keep the whole block too, because they keep unknown top-level keys.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

mod load;

/// Most companions a character can add by hand.
pub const MAX_ADDED_COMPANIONS: usize = 12;
/// Most traits on one companion.
pub const MAX_COMPANION_TRAITS: usize = 30;
/// Maximum structured mechanical effects stored on one trait.
pub const MAX_COMPANION_TRAIT_EFFECTS: usize = 64;
/// Longest source identifier on a companion trait, in characters.
pub const MAX_COMPANION_TRAIT_SOURCE: usize = 256;
/// Longest companion or trait name, in characters.
pub const MAX_COMPANION_NAME: usize = 60;
/// Longest trait text, in characters.
pub const MAX_TRAIT_TEXT: usize = 2000;
/// Longest notes text, in characters.
pub const MAX_COMPANION_NOTES: usize = 4000;
/// Largest bonus (or penalty) to armor class, hit points or speed.
pub const MAX_COMPANION_BONUS: i32 = 99;
/// Prefix of the ids given to added companions.
pub const ADDED_ID_PREFIX: &str = "companion-";
/// Longest id kept as written; a longer one gets a new id on load.
pub(crate) const MAX_ID: usize = 64;

/// A trait the user wrote for a companion: a name and its text.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompanionTrait {
    /// Name ("Keen Nose").
    pub name: String,
    /// Human-readable rules text.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub text: String,
    /// Optional source identifier (for example, a class feature or creature trait).
    /// Kept as data so derived traits can explain where they came from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// Structured, forward-compatible mechanical effect definitions.
    /// The companion runtime interprets supported effect kinds; unknown data is preserved.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub effects: Vec<Value>,
    /// Fields introduced by newer content versions are retained during load/save.
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

/// How a companion resource replenishes; manual is useful for independent creatures.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CompanionRecovery {
    #[default]
    Manual,
    ShortRest,
    LongRest,
    Recharge,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CompanionResource {
    pub id: String,
    pub name: String,
    pub maximum: u32,
    pub used: u32,
    pub recovery: CompanionRecovery,
    /// A resource can represent spell slots of one level.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slot_level: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recharge_min: Option<u8>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CompanionSpell {
    pub id: String,
    pub name: String,
    pub level: u8,
    pub at_will: bool,
    pub uses_slots: bool,
    pub concentration: bool,
    pub payments: Vec<CompanionSpellPayment>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompanionSpellPayment {
    pub resource_id: String,
    pub cost: u32,
    pub cast_level: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompanionCast {
    pub spell_id: String,
    pub resource_id: Option<String>,
    pub cast_level: u8,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CompanionImprovementOption {
    pub id: String,
    pub name: String,
    pub cost: u32,
    pub selected: bool,
    pub eligible: bool,
}
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CompanionImprovementGroup {
    pub id: String,
    pub name: String,
    pub maximum: u32,
    pub spent: u32,
    pub options: Vec<CompanionImprovementOption>,
}

/// Saved session state belongs to this companion, not its owner or creature definition.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CompanionPlay {
    /// Damage taken, rather than absolute HP, preserves wounds when derived max HP changes.
    pub damage_taken: u32,
    pub temporary_hp: u32,
    pub conditions: Vec<String>,
    pub resources: Vec<CompanionResource>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub spells: Vec<CompanionSpell>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub concentration: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spell_save_dc: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spell_attack_bonus: Option<i32>,
    #[serde(skip_serializing_if = "is_false")]
    pub shared_rest: bool,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub improvement_choices: BTreeMap<String, Vec<String>>,
    /// Derived presentation; cleared before saving character edits.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub improvement_groups: Vec<CompanionImprovementGroup>,
}

fn is_false(value: &bool) -> bool { !*value }

impl CompanionPlay {
    pub fn rest(&mut self, long: bool) {
        if long {
            self.damage_taken = 0;
            self.temporary_hp = 0;
            self.concentration = None;
        }
        for pool in &mut self.resources {
            if pool.recovery == CompanionRecovery::ShortRest
                || (long && matches!(pool.recovery, CompanionRecovery::LongRest | CompanionRecovery::Recharge)) {
                pool.used = 0;
            }
        }
    }
    pub fn recharge(&mut self, id: &str, roll: u8) -> Result<(), CompanionError> {
        let pool = self.resources.iter_mut().find(|p| p.id == id)
            .ok_or_else(|| invalid("Companion resource not found.".into()))?;
        if pool.recovery != CompanionRecovery::Recharge || !(1..=6).contains(&roll) || pool.used == 0 {
            return Err(invalid("Invalid companion recharge.".into()));
        }
        if roll >= pool.recharge_min.unwrap_or(5) { pool.used = 0; }
        Ok(())
    }
    pub fn select_improvement(&mut self, group: &str, option: &str, selected: bool) -> Result<(), CompanionError> {
        let g = self.improvement_groups.iter().find(|g| g.id == group)
            .ok_or_else(|| invalid("Unknown companion improvement group.".into()))?;
        let o = g.options.iter().find(|o| o.id == option)
            .ok_or_else(|| invalid("Unknown companion improvement.".into()))?;
        if selected && !o.selected && (!o.eligible || o.cost > g.maximum.saturating_sub(g.spent)) {
            return Err(invalid("Companion improvement requirements or budget not met.".into()));
        }
        let choices = self.improvement_choices.entry(group.into()).or_default();
        choices.retain(|id| id != option);
        if selected { choices.push(option.into()); }
        self.improvement_choices.retain(|_, ids| !ids.is_empty());
        Ok(())
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// Spend against the current saved balance, without replacing another pool's balance.
    pub fn spend_resource(&mut self, id: &str, cost: u32) -> Result<(), CompanionError> {
        let pool = self
            .resources
            .iter_mut()
            .find(|p| p.id == id)
            .ok_or_else(|| invalid("Companion resource not found.".into()))?;
        if cost == 0 || cost > pool.maximum.saturating_sub(pool.used) {
            return Err(invalid("Not enough companion resources.".into()));
        }
        pool.used += cost;
        Ok(())
    }

    /// Validate the configured casting method and pay before changing concentration.
    pub fn cast_spell(&mut self, cast: &CompanionCast) -> Result<(), CompanionError> {
        let spell = self
            .spells
            .iter()
            .find(|s| s.id == cast.spell_id)
            .ok_or_else(|| invalid("Companion spell not found.".into()))?;
        let concentrate = spell.concentration;
        if cast.cast_level < spell.level || cast.cast_level > 9 {
            return Err(invalid("Invalid casting level.".into()));
        }
        if let Some(id) = &cast.resource_id {
            let pool = self
                .resources
                .iter()
                .find(|p| &p.id == id)
                .ok_or_else(|| invalid("Companion resource not found.".into()))?;
            let cost = if spell.uses_slots
                && pool.slot_level == Some(cast.cast_level)
                && spell.level > 0
            {
                1
            } else {
                if pool.slot_level.is_some() {
                    return Err(invalid("Invalid spell slot casting method.".into()));
                }
                spell
                    .payments
                    .iter()
                    .find(|p| &p.resource_id == id && p.cast_level == cast.cast_level)
                    .map(|p| p.cost)
                    .ok_or_else(|| invalid("That resource cannot cast this spell.".into()))?
            };
            self.spend_resource(id, cost)?;
        } else if !spell.at_will || cast.cast_level != spell.level {
            return Err(invalid("This spell needs a casting resource.".into()));
        }
        if concentrate {
            self.concentration = Some(cast.spell_id.clone());
        }
        Ok(())
    }

    /// Bounds play-time data and refuses duplicate pool identifiers.
    pub fn validated(self) -> Result<Self, CompanionError> {
        if self.damage_taken > 99999
            || self.temporary_hp > 99999
            || self.conditions.len() > 30
            || self.resources.len() > 30
            || self.spells.len() > 100
            || self.improvement_choices.len() > 100
            || self.improvement_choices.values().any(|ids| ids.len() > 100)
        {
            return Err(invalid("Companion play values exceed their limits.".into()));
        }
        let mut ids = std::collections::BTreeSet::new();
        for condition in &self.conditions {
            check_name("Condition", condition)?;
        }
        let mut slot_levels = std::collections::BTreeSet::new();
        for pool in &self.resources {
            check_name("Resource name", &pool.name)?;
            check_name("Resource ID", &pool.id)?;
            if !ids.insert(&pool.id)
                || !(1..=9999).contains(&pool.maximum)
                || pool.used > pool.maximum
                || pool.recharge_min.is_some_and(|n| !(1..=6).contains(&n))
                || pool
                    .slot_level
                    .is_some_and(|l| !(1..=9).contains(&l) || !slot_levels.insert(l))
            {
                return Err(invalid(
                    "Companion resources need unique IDs and valid balances.".into(),
                ));
            }
        }
        let mut spell_ids = std::collections::BTreeSet::new();
        for spell in &self.spells {
            check_text("Spell ID", &spell.id, 256)?;
            check_text("Spell name", &spell.name, 256)?;
            let mut payments = std::collections::BTreeSet::new();
            if spell.id.trim().is_empty()
                || spell.name.trim().is_empty()
                || !spell_ids.insert(&spell.id)
                || spell.level > 9
                || spell.payments.len() > 30
                || spell.payments.iter().any(|p| {
                    p.resource_id.trim().is_empty()
                        || !(1..=9999).contains(&p.cost)
                        || p.cast_level < spell.level
                        || p.cast_level > 9
                        || !payments.insert((&p.resource_id, p.cast_level))
                })
            {
                return Err(invalid("Invalid companion spell or casting method.".into()));
            }
        }
        if self.spell_save_dc.is_some_and(|dc| !(1..=99).contains(&dc))
            || self
                .spell_attack_bonus
                .is_some_and(|b| !(-99..=99).contains(&b))
        {
            return Err(invalid("Invalid companion casting statistics.".into()));
        }
        Ok(self)
    }

    /// Invalid saved play data is repaired without losing the companion's other edits.
    #[must_use]
    pub fn from_saved(value: Value) -> Self {
        serde_json::from_value::<Self>(value)
            .ok()
            .and_then(|p| p.validated().ok())
            .unwrap_or_default()
    }
}

/// The user's edits on one companion: notes, traits and simple bonuses.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct CompanionEdits {
    /// Free notes.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub notes: String,
    /// User-written traits, in order.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub traits: Vec<CompanionTrait>,
    /// Added to the creature's armor class.
    #[serde(skip_serializing_if = "is_zero")]
    pub armor_class_bonus: i32,
    /// Added to the creature's hit points.
    #[serde(skip_serializing_if = "is_zero")]
    pub hit_points_bonus: i32,
    /// Added to the creature's walking speed (feet).
    #[serde(skip_serializing_if = "is_zero")]
    pub speed_bonus: i32,
    /// Session state, absent in old character files.
    #[serde(skip_serializing_if = "CompanionPlay::is_empty")]
    pub play: CompanionPlay,
}

/// A companion the user added by hand.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct AddedCompanion {
    /// Stable id (`companion-<n>`).
    pub id: String,
    /// Content element id of the creature (a `Companion` or `Monster` element); empty for none.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub creature: String,
    /// The user's name for it; empty shows the creature's name.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// Picture as an image data URL.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub portrait: Option<String>,
    /// Notes, traits and bonuses.
    #[serde(flatten)]
    pub edits: CompanionEdits,
    /// Keys this version does not know, kept and written back.
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

/// Everything saved under the top-level `companions` key.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Companions {
    /// Edits on the granted companion.
    #[serde(skip_serializing_if = "CompanionEdits::is_empty")]
    pub granted: CompanionEdits,
    /// Companions added by hand, in the order they were added.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub added: Vec<AddedCompanion>,
    /// Keys this version does not know, kept and written back.
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

/// Why a companion change was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CompanionError {
    /// A value is out of range or malformed; the text says which.
    Invalid(String),
    /// No added companion has that id.
    NotFound(String),
    /// The character already has [`MAX_ADDED_COMPANIONS`] added companions.
    TooMany,
}

impl std::fmt::Display for CompanionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Invalid(why) => f.write_str(why),
            Self::NotFound(id) => write!(f, "No companion has the id \"{id}\"."),
            Self::TooMany => write!(
                f,
                "A character can have at most {MAX_ADDED_COMPANIONS} added companions."
            ),
        }
    }
}

impl std::error::Error for CompanionError {}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_zero(n: &i32) -> bool {
    *n == 0
}

impl CompanionEdits {
    /// Nothing is edited.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// The edits after checking every limit.
    ///
    /// # Errors
    /// [`CompanionError::Invalid`] naming the first value out of range.
    pub fn validated(self) -> Result<Self, CompanionError> {
        self.play.clone().validated()?;
        check_text("Notes", &self.notes, MAX_COMPANION_NOTES)?;
        if self.traits.len() > MAX_COMPANION_TRAITS {
            return Err(invalid(format!(
                "A companion can have at most {MAX_COMPANION_TRAITS} traits."
            )));
        }
        for t in &self.traits {
            check_name("A trait name", &t.name)?;
            check_text("A trait's text", &t.text, MAX_TRAIT_TEXT)?;
            if let Some(source) = &t.source {
                check_text("A trait's source", source, MAX_COMPANION_TRAIT_SOURCE)?;
            }
            if t.effects.len() > MAX_COMPANION_TRAIT_EFFECTS {
                return Err(invalid(format!(
                    "A companion trait can have at most {MAX_COMPANION_TRAIT_EFFECTS} mechanical effects."
                )));
            }
            for effect in &t.effects {
                let size = serde_json::to_vec(effect).map_or(usize::MAX, |v| v.len());
                if size > 8192 {
                    return Err(invalid(
                        "A companion trait effect is larger than 8192 bytes.".into(),
                    ));
                }
            }
        }
        for (label, n) in [
            ("The armor class bonus", self.armor_class_bonus),
            ("The hit point bonus", self.hit_points_bonus),
            ("The speed bonus", self.speed_bonus),
        ] {
            if n.abs() > MAX_COMPANION_BONUS {
                return Err(invalid(format!(
                    "{label} must be between -{MAX_COMPANION_BONUS} and {MAX_COMPANION_BONUS}."
                )));
            }
        }
        Ok(Self {
            notes: self.notes.trim_end().to_string(),
            traits: self
                .traits
                .into_iter()
                .map(|t| CompanionTrait {
                    name: t.name.trim().to_string(),
                    text: t.text.trim_end().to_string(),
                    source: t
                        .source
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty()),
                    effects: t.effects,
                    extra: t.extra,
                })
                .collect(),
            ..self
        })
    }
}

impl Companions {
    /// Nothing to save.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.granted.is_empty() && self.added.is_empty() && self.extra.is_empty()
    }

    /// Once bound, the legacy companion never moves to a different selection slot.
    #[must_use]
    pub fn primary_granted_slot(&self) -> Option<&str> {
        self.extra.get("primary_granted_slot").and_then(Value::as_str)
    }

    /// Preserve the first selection's legacy identity across later selection changes.
    pub fn bind_primary_granted_slot(&mut self, slot: &str) {
        if self.primary_granted_slot().is_none() {
            self.extra.insert("primary_granted_slot".into(), Value::String(slot.into()));
        }
    }

    /// Edits for a further feature-granted slot. Reuse the lenient companion loader so bad
    /// saved data never prevents the character from opening.
    #[must_use]
    pub fn feature_granted(&self, slot: &str) -> Option<AddedCompanion> {
        self.extra.get("feature_granted")?.as_object()?.get(slot).cloned()
            .and_then(load::added_from)
    }

    /// Store the additional granted companion's own edits, under its stable slot key.
    pub fn set_feature_granted(&mut self, slot: &str, companion: AddedCompanion) -> Result<(), CompanionError> {
        let value = serde_json::to_value(companion).map_err(|e| invalid(e.to_string()))?;
        let slots = self.extra.entry("feature_granted".into()).or_insert_with(|| Value::Object(Default::default()));
        if !slots.is_object() {
            *slots = Value::Object(Default::default());
        }
        if let Some(slots) = slots.as_object_mut() {
            slots.insert(slot.into(), value);
        }
        Ok(())
    }

    /// The added companion with this id.
    #[must_use]
    pub fn added(&self, id: &str) -> Option<&AddedCompanion> {
        self.added.iter().find(|c| c.id == id)
    }

    /// A copy with one more added companion; returns it with the new companion's id.
    ///
    /// # Errors
    /// [`CompanionError::TooMany`] at the limit, [`CompanionError::Invalid`] for a bad name.
    pub fn with_added(&self, creature: &str, name: &str) -> Result<(Self, String), CompanionError> {
        if self.added.len() >= MAX_ADDED_COMPANIONS {
            return Err(CompanionError::TooMany);
        }
        let name = validated_name(name)?;
        let id = next_id(&self.added);
        let companion = AddedCompanion {
            id: id.clone(),
            creature: creature.trim().to_string(),
            name,
            ..AddedCompanion::default()
        };
        let mut added = self.added.clone();
        added.push(companion);
        Ok((
            Self {
                added,
                ..self.clone()
            },
            id,
        ))
    }

    /// A copy without the added companion `id`.
    ///
    /// # Errors
    /// [`CompanionError::NotFound`] for an unknown id.
    pub fn without(&self, id: &str) -> Result<Self, CompanionError> {
        self.added(id)
            .ok_or_else(|| CompanionError::NotFound(id.to_string()))?;
        Ok(Self {
            added: self.added.iter().filter(|c| c.id != id).cloned().collect(),
            ..self.clone()
        })
    }

    /// A copy where the added companion `id` is replaced by `change(old)`.
    ///
    /// # Errors
    /// [`CompanionError::NotFound`] for an unknown id, or the error `change` returns.
    pub fn with_changed(
        &self,
        id: &str,
        change: impl FnOnce(&AddedCompanion) -> Result<AddedCompanion, CompanionError>,
    ) -> Result<Self, CompanionError> {
        let old = self
            .added(id)
            .ok_or_else(|| CompanionError::NotFound(id.to_string()))?;
        let new = AddedCompanion {
            id: old.id.clone(),
            ..change(old)?
        };
        Ok(Self {
            added: self
                .added
                .iter()
                .map(|c| if c.id == id { new.clone() } else { c.clone() })
                .collect(),
            ..self.clone()
        })
    }
}

/// A companion name after trimming, checked against the limits (it may be empty).
///
/// # Errors
/// [`CompanionError::Invalid`] when it is too long or holds control characters.
pub fn validated_name(name: &str) -> Result<String, CompanionError> {
    let name = name.trim();
    if name.chars().count() > MAX_COMPANION_NAME || name.chars().any(char::is_control) {
        return Err(invalid(format!(
            "A companion name is at most {MAX_COMPANION_NAME} characters, without control characters."
        )));
    }
    Ok(name.to_string())
}

fn invalid(why: String) -> CompanionError {
    CompanionError::Invalid(why)
}

fn check_name(label: &str, name: &str) -> Result<(), CompanionError> {
    let n = name.trim().chars().count();
    if n == 0 || n > MAX_COMPANION_NAME || name.chars().any(char::is_control) {
        return Err(invalid(format!(
            "{label} must be 1 to {MAX_COMPANION_NAME} characters, without control characters."
        )));
    }
    Ok(())
}

fn check_text(label: &str, text: &str, max: usize) -> Result<(), CompanionError> {
    if text.chars().count() > max {
        return Err(invalid(format!("{label} is longer than {max} characters.")));
    }
    Ok(())
}

/// `companion-<n>`, one above the highest number in use.
pub(crate) fn next_id(added: &[AddedCompanion]) -> String {
    let top = added
        .iter()
        .filter_map(|c| c.id.strip_prefix(ADDED_ID_PREFIX)?.parse::<u32>().ok())
        .max()
        .unwrap_or(0);
    format!("{ADDED_ID_PREFIX}{}", top.saturating_add(1))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn trait_(name: &str) -> CompanionTrait {
        CompanionTrait {
            name: name.into(),
            text: "Text.".into(),
            ..CompanionTrait::default()
        }
    }

    #[test]
    fn ids_count_up_and_are_not_reused_while_held() {
        let c = Companions::default();
        let (c, a) = c.with_added("ID_WOLF", " Ash ").unwrap();
        let (c, b) = c.with_added("", "").unwrap();
        assert_eq!((a.as_str(), b.as_str()), ("companion-1", "companion-2"));
        assert_eq!(c.added[0].name, "Ash");
        let c = c.without("companion-1").unwrap();
        let (c, again) = c.with_added("", "").unwrap();
        assert_eq!(again, "companion-3");
        assert_eq!(c.added.len(), 2);
    }

    #[test]
    fn the_limits_are_enforced() {
        let mut c = Companions::default();
        for _ in 0..MAX_ADDED_COMPANIONS {
            c = c.with_added("", "").unwrap().0;
        }
        assert_eq!(c.with_added("", ""), Err(CompanionError::TooMany));
        assert!(validated_name(&"x".repeat(61)).is_err());
        assert!(validated_name("a\u{7}b").is_err());
        let too_many = CompanionEdits {
            traits: (0..31).map(|i| trait_(&format!("T{i}"))).collect(),
            ..CompanionEdits::default()
        };
        assert!(too_many.validated().is_err());
        let blank = CompanionEdits {
            traits: vec![trait_("  ")],
            ..CompanionEdits::default()
        };
        assert!(blank.validated().is_err());
        let big = CompanionEdits {
            speed_bonus: 100,
            ..CompanionEdits::default()
        };
        assert!(big.validated().is_err());
        assert_eq!(
            Companions::default().without("companion-9"),
            Err(CompanionError::NotFound("companion-9".into()))
        );
    }

    #[test]
    fn validation_preserves_trait_source_effects_and_future_fields() {
        let trait_ = CompanionTrait {
            name: "  Toughen Up  ".into(),
            text: "Durability upgrade.  ".into(),
            source: Some("  class:tamer  ".into()),
            effects: vec![serde_json::json!({
                "kind": "bonus",
                "target": "hit_points",
                "value": 5
            })],
            extra: BTreeMap::from([("future".into(), serde_json::json!({"v": 1}))]),
        };
        let edits = CompanionEdits {
            traits: vec![trait_],
            ..CompanionEdits::default()
        }
        .validated()
        .unwrap();
        let saved = &edits.traits[0];
        assert_eq!(saved.name, "Toughen Up");
        assert_eq!(saved.text, "Durability upgrade.");
        assert_eq!(saved.source.as_deref(), Some("class:tamer"));
        assert_eq!(saved.effects[0]["value"], 5);
        assert_eq!(saved.extra["future"]["v"], 1);
    }

    #[test]
    fn changes_keep_the_id_and_leave_the_original_untouched() {
        let (c, id) = Companions::default().with_added("", "Ash").unwrap();
        let changed = c
            .with_changed(&id, |old| {
                Ok(AddedCompanion {
                    id: "hijack".into(),
                    name: "Cinder".into(),
                    ..old.clone()
                })
            })
            .unwrap();
        assert_eq!(changed.added[0].id, id);
        assert_eq!(changed.added[0].name, "Cinder");
        assert_eq!(c.added[0].name, "Ash");
    }
}
