//! Companion services (GitHub #13, decision U16(c)): add and remove companions by hand, and
//! change any companion's name, picture, creature, notes, traits and bonuses. The granted
//! companion (id `granted`) keeps its name in `details.companion_name` and its picture in the UI
//! extras, as before; everything else lives in `Character::companions`.

use crate::companion_list::{GRANTED_ID, GRANTED_PREFIX};
use crate::dto::CharacterSnapshot;
use crate::error::{ApiError, ApiResult};
use crate::extras::{portrait_from_data_url, set_ui_extras, ui_extras};
use crate::session::Draft;
use crate::state::{AppState, ContentHub};
use borealis_character::companions::validated_name;
use borealis_character::{AddedCompanion, CompanionEdits, CompanionError, CompanionTrait};
use serde_json::{Map, Value};

/// Longest granted-companion name accepted (the field took any text before; this keeps it bounded).
const MAX_GRANTED_NAME: usize = 20_000;
/// Element types a companion's creature can be.
const CREATURE_TYPES: [&str; 2] = ["Companion", "Monster"];

fn api_error(e: CompanionError) -> ApiError {
    match e {
        CompanionError::Invalid(_) => ApiError::invalid(e.to_string()),
        CompanionError::NotFound(_) => ApiError::not_found(e.to_string()),
        CompanionError::TooMany => ApiError::requirement(e.to_string()),
    }
}

fn text(key: &str, value: &Value) -> ApiResult<String> {
    value
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| ApiError::invalid(format!("\"{key}\" must be text.")))
}

fn bonus(key: &str, value: &Value) -> ApiResult<i32> {
    value
        .as_i64()
        .and_then(|n| i32::try_from(n).ok())
        .ok_or_else(|| ApiError::invalid(format!("\"{key}\" must be a whole number.")))
}

fn portrait(value: &Value) -> ApiResult<Option<String>> {
    match value {
        Value::Null => Ok(None),
        Value::String(url) => {
            portrait_from_data_url(url).map_err(ApiError::invalid)?;
            Ok(Some(url.clone()))
        }
        _ => Err(ApiError::invalid("\"portrait\" must be an image or null.")),
    }
}

/// A creature id the installed content defines as a `Companion` or `Monster`.
fn creature(hub: &ContentHub, value: &Value) -> ApiResult<String> {
    let id = match value {
        Value::Null => return Ok(String::new()),
        Value::String(s) if s.trim().is_empty() => return Ok(String::new()),
        Value::String(s) => s.trim(),
        _ => return Err(ApiError::invalid("\"creatureId\" must be text or null.")),
    };
    match hub.element(id) {
        Some(el) if CREATURE_TYPES.contains(&el.ty.as_str()) => Ok(id.to_string()),
        Some(_) => Err(ApiError::invalid("That element is not a creature.")),
        None => Err(ApiError::not_found(
            "That creature is not in the installed content.",
        )),
    }
}

/// The edits after one patch key, or `None` when the key is not an edit key.
fn edit(old: &CompanionEdits, key: &str, value: &Value) -> ApiResult<Option<CompanionEdits>> {
    let new = match key {
        "play" => {
            let mut play = serde_json::from_value::<borealis_character::companions::CompanionPlay>(value.clone())
                .map_err(|_| ApiError::invalid("Invalid companion play state."))?;
            // The client may change balances, but definitions and purchase choices belong to content.
            play.improvement_choices = old.play.improvement_choices.clone();
            play.improvement_groups = old.play.improvement_groups.clone();
            play.resources.retain(|r| r.source.is_none() && !old.play.resources.iter().any(|o| o.source.is_some() && o.id == r.id));
            for r in old.play.resources.iter().filter(|r| r.source.is_some()) {
                let mut next = r.clone();
                if let Some(used) = value.get("resources").and_then(Value::as_array).and_then(|rs| rs.iter().find(|x| x["id"] == r.id)).and_then(|x| x["used"].as_u64()) {
                    next.used = used.min(u64::from(r.maximum)) as u32;
                }
                play.resources.push(next);
            }
            play.spells.retain(|r| r.source.is_none() && !old.play.spells.iter().any(|o| o.source.is_some() && o.id == r.id));
            play.spells.extend(old.play.spells.iter().filter(|r| r.source.is_some()).cloned());
            CompanionEdits { play: play.validated().map_err(api_error)?, ..old.clone() }
        }
        "selectImprovement" => {
            let group = value.get("groupId").and_then(Value::as_str).ok_or_else(|| ApiError::invalid("Missing improvement group."))?;
            let option = value.get("optionId").and_then(Value::as_str).ok_or_else(|| ApiError::invalid("Missing improvement option."))?;
            let selected = value.get("selected").and_then(Value::as_bool).ok_or_else(|| ApiError::invalid("Missing selection state."))?;
            let mut next = old.clone();
            next.play.select_improvement(group,option,selected).map_err(api_error)?;
            next
        }
        "rechargeResource" => {
            let id = value.get("resourceId").and_then(Value::as_str).ok_or_else(|| ApiError::invalid("Missing resource."))?;
            let roll = value.get("roll").and_then(Value::as_u64).and_then(|n| u8::try_from(n).ok()).ok_or_else(|| ApiError::invalid("Invalid recharge roll."))?;
            let mut next = old.clone();
            next.play.recharge(id,roll).map_err(api_error)?;
            next
        }
        "spendResource" => {
            let id = value.get("resourceId").and_then(Value::as_str)
                .ok_or_else(|| ApiError::invalid("Missing companion resource ID."))?;
            let cost = value.get("cost").and_then(Value::as_u64)
                .and_then(|n| u32::try_from(n).ok())
                .ok_or_else(|| ApiError::invalid("Invalid resource cost."))?;
            let mut next = old.clone();
            next.play.spend_resource(id, cost).map_err(api_error)?;
            next
        }
        "castSpell" => {
            let cast = serde_json::from_value::<borealis_character::companions::CompanionCast>(value.clone())
                .map_err(|_| ApiError::invalid("Invalid companion cast."))?;
            let mut next = old.clone();
            next.play.cast_spell(&cast).map_err(api_error)?;
            next
        }
        "notes" => CompanionEdits {
            notes: text(key, value)?,
            ..old.clone()
        },
        "traits" => CompanionEdits {
            traits: serde_json::from_value::<Vec<CompanionTrait>>(value.clone()).map_err(|_| {
                ApiError::invalid("\"traits\" must be a list of companion trait entries with a name and optional text, source and effects.")
            })?,
            ..old.clone()
        },
        "armorClassBonus" => CompanionEdits {
            armor_class_bonus: bonus(key, value)?,
            ..old.clone()
        },
        "hitPointsBonus" => CompanionEdits {
            hit_points_bonus: bonus(key, value)?,
            ..old.clone()
        },
        "speedBonus" => CompanionEdits {
            speed_bonus: bonus(key, value)?,
            ..old.clone()
        },
        _ => return Ok(None),
    };
    Ok(Some(new))
}

fn unknown(key: &str) -> ApiError {
    ApiError::invalid(format!("Unknown companion field \"{key}\"."))
}

/// The granted companion after a patch (its name and picture stay where they always were).
fn patch_granted(d: &mut Draft, patch: &Map<String, Value>) -> ApiResult<()> {
    let mut extras = ui_extras(&d.character);
    let mut edits = d.character.companions.granted.clone();
    for (key, value) in patch {
        match key.as_str() {
            "name" => {
                let name = text(key, value)?;
                if name.chars().count() > MAX_GRANTED_NAME {
                    return Err(ApiError::invalid("\"name\" is too long."));
                }
                d.character.details.companion_name = name.trim().to_string();
            }
            "portrait" => extras.companion_portrait = portrait(value)?,
            _ => edits = edit(&edits, key, value)?.ok_or_else(|| unknown(key))?,
        }
    }
    edits.play.improvement_groups.clear();
    d.character.companions.granted = edits.validated().map_err(api_error)?;
    set_ui_extras(&mut d.character, &extras);
    Ok(())
}

/// An added companion after a patch.
fn patched(
    hub: &ContentHub,
    old: &AddedCompanion,
    patch: &Map<String, Value>,
) -> ApiResult<AddedCompanion> {
    let mut new = old.clone();
    for (key, value) in patch {
        match key.as_str() {
            "name" => new.name = validated_name(&text(key, value)?).map_err(api_error)?,
            "portrait" => new.portrait = portrait(value)?,
            "creatureId" => {
                let next = creature(hub, value)?;
                if next != new.creature {
                    new.edits.play.damage_taken = 0;
                    new.edits.play.temporary_hp = 0;
                    new.edits.play.conditions.clear();
                    new.edits.play.concentration = None;
                    for pool in &mut new.edits.play.resources {
                        pool.used = 0;
                    }
                }
                new.creature = next;
            }
            _ => new.edits = edit(&new.edits, key, value)?.ok_or_else(|| unknown(key))?,
        }
    }
    new.edits.play.improvement_groups.clear();
    let edits = new.edits.validated().map_err(api_error)?;
    Ok(AddedCompanion { edits, ..new })
}

impl AppState {
    /// Add a companion by hand: a creature (a `Companion` or `Monster` element, or none) and an
    /// optional name.
    ///
    /// # Errors
    /// `invalid_argument` for a bad name or a non-creature element, `not_found` for an unknown
    /// creature, `requirement_failed` at the limit of added companions.
    pub fn add_companion(
        &self,
        id: &str,
        creature_id: Option<&str>,
        name: Option<&str>,
    ) -> ApiResult<CharacterSnapshot> {
        self.mutate(id, |ctx, d| {
            let creature = creature(ctx.hub, &creature_id.map_or(Value::Null, Value::from))?;
            let (companions, _) = d
                .character
                .companions
                .with_added(&creature, name.unwrap_or(""))
                .map_err(api_error)?;
            d.character.companions = companions;
            Ok(())
        })
    }

    /// Remove a companion added by hand. The granted one is removed by clearing its select.
    ///
    /// # Errors
    /// `requirement_failed` for the granted companion, `not_found` for an unknown id.
    pub fn remove_companion(&self, id: &str, companion_id: &str) -> ApiResult<CharacterSnapshot> {
        if companion_id == GRANTED_ID || companion_id.starts_with(GRANTED_PREFIX) {
            return Err(ApiError::requirement(
                "This companion comes from a feature: change it on the builder's Companion tab.",
            ));
        }
        self.mutate(id, |_, d| {
            d.character.companions = d
                .character
                .companions
                .without(companion_id)
                .map_err(api_error)?;
            Ok(())
        })
    }

    /// Change a companion: `name`, `portrait` (`null` clears it), `notes`, `traits`,
    /// `armorClassBonus`, `hitPointsBonus`, `speedBonus`, and for an added one `creatureId`.
    /// Without a `companion_id` the granted companion is changed, as before.
    ///
    /// # Errors
    /// `invalid_argument` for bad values or unknown fields, `not_found` for an unknown companion.
    pub fn update_companion(
        &self,
        id: &str,
        companion_id: Option<&str>,
        patch: &Value,
    ) -> ApiResult<CharacterSnapshot> {
        let map = patch
            .as_object()
            .ok_or_else(|| ApiError::invalid("The companion patch must be an object."))?;
        if (map.contains_key("spendResource") || map.contains_key("castSpell") || map.contains_key("selectImprovement") || map.contains_key("rechargeResource")) && map.len() != 1 {
            return Err(ApiError::invalid(
                "A companion activation must be a separate patch.",
            ));
        }
        let target = companion_id.unwrap_or(GRANTED_ID);
        self.mutate(id, |ctx, d| {
            let snap = ctx.hub.derive(&d.character.build);
            let hydrate = |edits: &mut CompanionEdits, scope| {
                edits.play = crate::companion_list::project_companion(ctx.hub,&snap,scope,&edits.play).0;
            };
            if target == GRANTED_ID {
                if let Some(key) = d.character.companions.primary_granted_slot() {
                    if !crate::companion_list::selected_companion_slots(&snap)
                        .any(|s| crate::ids::encode_slot(&s.key) == key) {
                        return Err(api_error(CompanionError::NotFound(target.into())));
                    }
                }
                hydrate(&mut d.character.companions.granted,"granted");
                return patch_granted(d, map);
            }
            if let Some(slot_key) = target.strip_prefix(GRANTED_PREFIX) {
                if map.contains_key("creatureId") {
                    return Err(ApiError::requirement("Choose a feature-granted creature in the builder."));
                }
                let chosen = crate::companion_list::selected_companion_slots(&snap)
                    .find(|s| crate::ids::encode_slot(&s.key) == slot_key)
                    .and_then(|s| s.chosen.as_ref())
                    .ok_or_else(|| api_error(CompanionError::NotFound(target.into())))?;
                if d.character.companions.primary_granted_slot() == Some(slot_key) {
                    hydrate(&mut d.character.companions.granted,"granted");
                    return patch_granted(d, map);
                }
                let mut old = d.character.companions.feature_granted(slot_key).unwrap_or_default();
                old.id = target.into();
                old.creature = chosen.id.clone();
                hydrate(&mut old.edits,"granted");
                let new = patched(ctx.hub, &old, map)?;
                d.character.companions.set_feature_granted(slot_key, new).map_err(api_error)?;
                return Ok(());
            }
            let mut old = d
                .character
                .companions
                .added(target)
                .ok_or_else(|| api_error(CompanionError::NotFound(target.to_string())))?.clone();
            hydrate(&mut old.edits,"added");
            let new = patched(ctx.hub, &old, map)?;
            d.character.companions = d
                .character
                .companions
                .with_changed(target, |_| Ok(new))
                .map_err(api_error)?;
            Ok(())
        })
    }
}

/// Optional owner-linked rests use each companion's independent state and current content.
pub(crate) fn rest_with_owner(hub: &ContentHub, c: &mut borealis_character::Character, long: bool) -> ApiResult<()> {
    let snap = hub.derive(&c.build);
    let primary = crate::companion_list::primary_slot(c,&snap);
    let slots: Vec<_> = crate::companion_list::selected_companion_slots(&snap).map(|s| crate::ids::encode_slot(&s.key)).collect();
    let rest = |edits: &mut CompanionEdits, target| {
        if edits.play.shared_rest {
            edits.play = crate::companion_list::project_companion(hub,&snap,target,&edits.play).0;
            edits.play.rest(long);
            edits.play.improvement_groups.clear();
        }
    };
    if primary.as_ref().is_none_or(|id| slots.contains(id)) {
        rest(&mut c.companions.granted,"granted");
    }
    for key in slots {
        if primary.as_deref() == Some(&key) { continue; }
        if let Some(mut a) = c.companions.feature_granted(&key) {
            rest(&mut a.edits,"granted");
            c.companions.set_feature_granted(&key,a).map_err(api_error)?;
        }
    }
    for a in &mut c.companions.added { rest(&mut a.edits,"added"); }
    Ok(())
}
