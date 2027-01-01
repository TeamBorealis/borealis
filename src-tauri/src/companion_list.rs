//! Every companion of a character (GitHub #13, decision U16(c)): the one content grants (a
//! `Companion` select, with the name and picture the Companion tab always had) and the ones the
//! user added by hand. Each carries the user's notes, traits and bonuses; the bonuses are added
//! to the creature's armor class, hit points and walking speed, and the user's traits follow the
//! creature's own.
//!
//! A companion whose statistics come from its owner ("Hit Points equal to 5 + your level", "PB")
//! states that with rules on its element (`companion:hp:max` += `level`, `companion:ac`,
//! `companion:<skill>:proficiency` = `proficiency`), which the engine evaluates for the owner. The
//! granted companion takes those values over its stat block's printed ones ([`EngineStats`]).

use crate::companion::{creature_block, creature_stats};
use crate::companion_block;
use crate::companion_stat_lines;
use crate::content_dto::{CompanionFeature, CompanionState};
use crate::dto::{AbilityRecord, ElementRef};
use crate::extras::ui_extras;
use crate::snapshot_map::MapInput;
use borealis_character::{AddedCompanion, CompanionEdits, CompanionTrait};
use borealis_content::rules::CustomRule;
use borealis_content::{Element, Rule};
use borealis_engine::snapshot::CharacterSnapshot as Engine;
use serde_json::Value;
use std::collections::BTreeSet;

/// Id of the companion that content grants, next to the `companion-<n>` ids of added ones.
pub const GRANTED_ID: &str = "granted";

/// The engine's values of the granted companion's statistics, when a rule sets them: the owner
/// scales them (its level, its ability modifiers, its proficiency bonus, later features).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct EngineStats {
    armor_class: Option<i32>,
    hp: Option<i32>,
    speed: Option<i32>,
    /// `companion:<ability>:save:proficiency` and/or `:misc`, STR to CHA.
    saves: [Option<i32>; 6],
    /// `companion:<skill>:proficiency` and/or `:misc`, by lower-case skill name.
    skills: Vec<(String, i32)>,
}

const ABILITY_STATS: [&str; 6] = [
    "strength",
    "dexterity",
    "constitution",
    "intelligence",
    "wisdom",
    "charisma",
];

impl EngineStats {
    fn read(snap: &Engine) -> Self {
        let get = |name: &str| snap.stats.get(name).map(|s| s.value);
        // A skill or save counts when a rule sets its proficiency, its misc bonus, or both.
        let with_misc = |base: &str| {
            let (p, m) = (
                get(&format!("{base}:proficiency")),
                get(&format!("{base}:misc")),
            );
            (p.is_some() || m.is_some()).then(|| p.unwrap_or(0) + m.unwrap_or(0))
        };
        let mut names: Vec<&str> = snap
            .stats
            .keys()
            .filter_map(|k| {
                let skill = k.strip_prefix("companion:")?;
                let skill = skill
                    .strip_suffix(":proficiency")
                    .or_else(|| skill.strip_suffix(":misc"))?;
                (!skill.contains(':')
                    && !ABILITY_STATS.contains(&skill)
                    && !matches!(skill, "ac" | "hp" | "speed"))
                .then_some(skill)
            })
            .collect();
        names.sort_unstable();
        names.dedup();
        let skills = names
            .into_iter()
            .filter_map(|skill| {
                with_misc(&format!("companion:{skill}")).map(|v| (skill.to_string(), v))
            })
            .collect();
        Self {
            armor_class: get("companion:ac"),
            hp: get("companion:hp:max"),
            speed: get("companion:speed"),
            saves: ABILITY_STATS.map(|a| with_misc(&format!("companion:{a}:save"))),
            skills,
        }
    }
}

/// One companion before it is shown: where it comes from and the user's data on it.
struct Parts<'a> {
    id: String,
    granted: bool,
    /// Class/subclass/feat traits granted by active content rules for this companion.
    granted_traits: Vec<CompanionTrait>,
    element: Option<&'a Element>,
    creature: Option<ElementRef>,
    name: String,
    portrait: Option<String>,
    edits: &'a CompanionEdits,
    /// The engine's values, for the granted companion only (its rules are the character's).
    engine: Option<EngineStats>,
}

/// A number with a bonus; a formula note (IM12a) gets the bonus written after it instead.
fn with_bonus(value: i32, note: Option<String>, bonus: i32) -> (i32, Option<String>) {
    match (note, bonus) {
        (note, 0) => (value, note),
        (Some(n), b) => (value, Some(format!("{n} {b:+}"))),
        (None, b) => (value.saturating_add(b), None),
    }
}

/// Parse one author-authored companion trait rule from an active content element.
fn trait_from_rule(
    owner: &Element,
    rule_index: usize,
    rule: &CustomRule,
) -> Option<(String, CompanionTrait)> {
    if rule.kind != "companion_trait" {
        return None;
    }
    let name = rule.fields.get("name")?.as_str()?.trim();
    if name.is_empty() {
        return None;
    }
    let target = rule.fields.get("target")?.as_str()?.to_string();
    let text = rule
        .fields
        .get("text")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let mut effects: Vec<Value> = rule
        .fields
        .get("effect")
        .and_then(Value::as_object)
        .and_then(|effect| {
            let stat = effect.get("stat")?.as_str()?;
            let value = effect.get("value")?.as_i64()?;
            Some(serde_json::json!({
                "kind": "stat_bonus",
                "stat": stat,
                "value": value
            }))
        })
        .into_iter()
        .collect();
    if let Some(cost) = rule.fields.get("resource_cost") {
        if let (Some(id), Some(amount)) = (
            cost.get("resource_id").and_then(Value::as_str),
            cost.get("cost").and_then(Value::as_u64),
        ) {
            if !id.trim().is_empty() && (1..=9999).contains(&amount) {
                effects.push(
                    serde_json::json!({"kind":"resource_cost","resourceId":id,"cost":amount}),
                );
            }
        }
    }
    Some((
        target,
        CompanionTrait {
            name: name.to_string(),
            text,
            source: Some(format!(
                "{} ({}, rule {})",
                owner.name,
                owner.id,
                rule_index + 1
            )),
            effects,
            extra: Default::default(),
        },
    ))
}

/// Collect traits granted by currently registered class, subclass, feat, or other elements.
fn granted_traits(input: &MapInput<'_>, snap: &Engine, target: &str) -> Vec<CompanionTrait> {
    let mut seen = BTreeSet::new();
    let mut traits = Vec::new();
    for registered in &snap.elements {
        let Some(owner) = input.hub.element(&registered.element.id) else {
            continue;
        };
        for (index, rule) in owner.rules.iter().enumerate() {
            let Rule::Custom(custom) = rule else {
                continue;
            };
            let Some((scope, trait_)) = trait_from_rule(owner, index, custom) else {
                continue;
            };
            if (scope == "all" || scope == target) && seen.insert((owner.id.clone(), index)) {
                traits.push(trait_);
            }
        }
    }
    traits
}

/// Apply the first portable companion-trait effect family to the derived stat block.
/// Unknown effect kinds or targets remain visible as trait data but are not silently interpreted.
fn apply_trait_effects(stats: &mut crate::companion::CreatureStats, traits: &[CompanionTrait]) {
    for effect in traits.iter().flat_map(|trait_| &trait_.effects) {
        if effect.get("kind").and_then(Value::as_str) != Some("stat_bonus") {
            continue;
        }
        let Some(stat) = effect.get("stat").and_then(Value::as_str) else {
            continue;
        };
        let Some(value) = effect
            .get("value")
            .and_then(Value::as_i64)
            .and_then(|n| i32::try_from(n).ok())
            .filter(|n| (-99..=99).contains(n))
        else {
            continue;
        };
        match stat {
            "armor_class" => stats.armor_class = stats.armor_class.saturating_add(value).max(0),
            "hit_points" => stats.hp = stats.hp.saturating_add(value).max(0),
            "speed" => stats.speed = stats.speed.saturating_add(value).max(0),
            "strength" => {
                stats.abilities[0] = stats.abilities[0].saturating_add(value).clamp(1, 30)
            }
            "dexterity" => {
                stats.abilities[1] = stats.abilities[1].saturating_add(value).clamp(1, 30)
            }
            "constitution" => {
                stats.abilities[2] = stats.abilities[2].saturating_add(value).clamp(1, 30)
            }
            "intelligence" => {
                stats.abilities[3] = stats.abilities[3].saturating_add(value).clamp(1, 30)
            }
            "wisdom" => stats.abilities[4] = stats.abilities[4].saturating_add(value).clamp(1, 30),
            "charisma" => {
                stats.abilities[5] = stats.abilities[5].saturating_add(value).clamp(1, 30)
            }
            _ => {}
        }
    }
}

fn features(traits: &[CompanionTrait]) -> Vec<CompanionFeature> {
    traits
        .iter()
        .map(|t| CompanionFeature {
            name: t.name.clone(),
            text: t.text.clone(),
            source: t.source.clone(),
            effects: t.effects.clone(),
        })
        .collect()
}

/// The engine's values over the stat block's: a number in place of a formula note ("1 + your
/// Intelligence modifier + ..." printed as 1), the ability modifier plus the proficiency for a
/// save or skill the rules make proficient.
fn overlay_stats(e: &EngineStats, stats: &mut crate::companion::CreatureStats) {
    if let Some(ac) = e.armor_class {
        stats.armor_class = ac;
        stats.armor_class_note = None;
    }
    if let Some(hp) = e.hp {
        stats.hp = hp.max(1);
        stats.hp_note = None;
    }
    if let Some(speed) = e.speed {
        stats.speed = speed;
    }
}

/// Apply owner proficiency rules after trait effects have changed the companion's ability scores.
fn overlay_proficiencies(
    e: &EngineStats,
    stats: &crate::companion::CreatureStats,
    saves: &mut [crate::content_dto::CompanionSkill],
    skills: &mut [crate::content_dto::CompanionSkill],
) {
    for (i, save) in saves.iter_mut().enumerate() {
        if let (Some(p), Some(score)) = (e.saves.get(i).copied().flatten(), stats.abilities.get(i))
        {
            save.bonus = companion_block::modifier(*score) + p;
        }
    }
    for skill in skills.iter_mut() {
        let Some((_, p)) = e
            .skills
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(&skill.name))
        else {
            continue;
        };
        let Some(i) = saves
            .iter()
            .position(|s| s.ability.eq_ignore_ascii_case(&skill.ability))
        else {
            continue;
        };
        skill.bonus = companion_block::modifier(stats.abilities[i]) + p;
    }
}

fn state_of(input: &MapInput<'_>, p: Parts<'_>) -> CompanionState {
    let stats = p.element.map(creature_stats).unwrap_or_default();
    let block = p
        .element
        .map(|e| creature_block(e, input))
        .unwrap_or_default();
    let mut stats = stats;
    if let Some(e) = &p.engine {
        overlay_stats(e, &mut stats);
    }
    let mut all_traits = p.granted_traits;
    all_traits.extend(p.edits.traits.iter().cloned());
    apply_trait_effects(&mut stats, &all_traits);
    let mut skills = companion_block::skills(&block, &stats.abilities);
    let mut saves = companion_stat_lines::saves(&block.lines, &stats.abilities);
    if let Some(e) = &p.engine {
        overlay_proficiencies(e, &stats, &mut saves, &mut skills);
    }
    let custom_traits = features(&p.edits.traits);
    let granted_count = all_traits.len().saturating_sub(p.edits.traits.len());
    let granted_traits = features(&all_traits[..granted_count]);
    let edits = p.edits;
    let (armor_class, armor_class_note) = with_bonus(
        stats.armor_class,
        stats.armor_class_note,
        edits.armor_class_bonus,
    );
    let (hp, hp_note) = with_bonus(stats.hp, stats.hp_note, edits.hit_points_bonus);
    let name = if p.name.is_empty() {
        p.creature
            .as_ref()
            .map(|e| e.name.clone())
            .unwrap_or_default()
    } else {
        p.name
    };
    CompanionState {
        id: p.id,
        granted: p.granted,
        name,
        creature: p.creature,
        portrait: p.portrait,
        armor_class,
        hp,
        armor_class_note,
        hp_note,
        challenge: stats.challenge,
        speed: stats.speed.saturating_add(edits.speed_bonus),
        abilities: AbilityRecord::from_fn(|i| stats.abilities[i]),
        proficiency: block.proficiency,
        initiative: block.initiative,
        build: block.build,
        fly_speed: block.speeds[0],
        climb_speed: block.speeds[1],
        swim_speed: block.speeds[2],
        burrow_speed: block.speeds[3],
        passive_perception: companion_block::passive_perception(&skills),
        skills,
        saves,
        senses: block.lines.senses,
        languages: block.lines.languages,
        defenses: block.lines.defenses,
        traits: block
            .traits
            .into_iter()
            .chain(granted_traits.clone())
            .chain(custom_traits.clone())
            .collect(),
        granted_traits,
        actions: block.actions,
        bonus_actions: block.bonus_actions,
        reactions: block.reactions,
        play: edits.play.clone(),
        notes: edits.notes.clone(),
        custom_traits,
        armor_class_bonus: edits.armor_class_bonus,
        hit_points_bonus: edits.hit_points_bonus,
        speed_bonus: edits.speed_bonus,
    }
}

/// The granted companion, when a companion creature is chosen or the user named, pictured or
/// edited one.
fn granted(input: &MapInput<'_>, snap: &Engine) -> Option<CompanionState> {
    let chosen = snap
        .slots
        .iter()
        .filter(|s| s.ty == "Companion")
        .find_map(|s| s.chosen.as_ref());
    let creature = chosen.map(|e| ElementRef {
        id: e.id.clone(),
        name: e.name.clone(),
        ty: "companion".to_string(),
        source: e.source.clone(),
    });
    let c = input.character;
    let portrait = ui_extras(c).companion_portrait;
    let name = c.details.companion_name.clone();
    let edits = &c.companions.granted;
    if creature.is_none() && portrait.is_none() && name.is_empty() && edits.is_empty() {
        return None;
    }
    let element = chosen.and_then(|e| input.hub.element(&e.id));
    Some(state_of(
        input,
        Parts {
            id: GRANTED_ID.to_string(),
            granted: true,
            granted_traits: granted_traits(input, snap, "granted"),
            element,
            creature,
            name,
            portrait,
            edits,
            engine: Some(EngineStats::read(snap)),
        },
    ))
}

/// An added companion. A creature whose content is no longer installed keeps its id as its name.
fn added(input: &MapInput<'_>, snap: &Engine, a: &AddedCompanion) -> CompanionState {
    let element = Some(a.creature.as_str())
        .filter(|id| !id.is_empty())
        .and_then(|id| input.hub.element(id));
    let creature = (!a.creature.is_empty()).then(|| ElementRef {
        id: a.creature.clone(),
        name: element.map_or_else(|| a.creature.clone(), |e| e.name.clone()),
        ty: "companion".to_string(),
        source: element.map(|e| e.source.clone()).unwrap_or_default(),
    });
    state_of(
        input,
        Parts {
            id: a.id.clone(),
            granted: false,
            granted_traits: granted_traits(input, snap, "added"),
            element,
            creature,
            name: a.name.clone(),
            portrait: a.portrait.clone(),
            edits: &a.edits,
            engine: None,
        },
    )
}

/// Every companion: the granted one first (when there is one), then the ones added by hand.
#[must_use]
pub fn companions(input: &MapInput<'_>, snap: &Engine) -> Vec<CompanionState> {
    let by_hand = input.character.companions.added.iter();
    granted(input, snap)
        .into_iter()
        .chain(by_hand.map(|a| added(input, snap, a)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{apply_trait_effects, features, trait_from_rule, with_bonus};
    use borealis_character::{CompanionEdits, CompanionTrait};
    use borealis_content::Element;
    use borealis_content::rules::CustomRule;
    use std::collections::BTreeMap;

    #[test]
    fn companion_trait_rules_create_source_aware_trait_data() {
        let owner = Element::new(
            "ID_TAMER_FEATURE",
            "Monster Trainer",
            "Class Feature",
            "Test",
        );
        let rule = CustomRule {
            kind: "companion_trait".into(),
            fields: serde_json::json!({
                "name": "Toughen Up",
                "text": "Improve the companion's durability.",
                "target": "all",
                "effect": {"stat": "hit_points", "value": 5}
            })
            .as_object()
            .unwrap()
            .clone(),
        };
        let (target, trait_) = trait_from_rule(&owner, 0, &rule).unwrap();
        assert_eq!(target, "all");
        assert_eq!(trait_.name, "Toughen Up");
        assert!(
            trait_
                .source
                .as_deref()
                .unwrap()
                .contains("Monster Trainer")
        );
        assert_eq!(trait_.effects[0]["value"], 5);
    }

    #[test]
    fn stat_bonus_trait_effects_update_companion_statistics() {
        use crate::companion::CreatureStats;
        let trait_ = CompanionTrait {
            name: "Toughen Up".into(),
            text: String::new(),
            source: Some("class:tamer".into()),
            effects: vec![
                serde_json::json!({"kind": "stat_bonus", "stat": "hit_points", "value": 5}),
                serde_json::json!({"kind": "stat_bonus", "stat": "strength", "value": 2}),
                serde_json::json!({"kind": "stat_bonus", "stat": "wisdom", "value": 2}),
                serde_json::json!({"kind": "stat_bonus", "stat": "charisma", "value": 3}),
                serde_json::json!({"kind": "future_effect", "value": 100}),
            ],
            extra: BTreeMap::new(),
        };
        let mut stats = CreatureStats {
            armor_class: 12,
            hp: 10,
            speed: 30,
            ..CreatureStats::default()
        };
        apply_trait_effects(&mut stats, &[trait_]);
        assert_eq!((stats.armor_class, stats.hp, stats.speed), (12, 15, 30));
        assert_eq!(stats.abilities[0], 12);
        assert_eq!(stats.abilities[4], 12);
        assert_eq!(stats.abilities[5], 13);
    }

    #[test]
    fn custom_trait_metadata_reaches_the_companion_snapshot() {
        let edits = CompanionEdits {
            traits: vec![CompanionTrait {
                name: "Toughen Up".into(),
                text: "Improves durability.".into(),
                source: Some("class:tamer".into()),
                effects: vec![serde_json::json!({
                    "kind": "stat_bonus",
                    "stat": "hit_points",
                    "value": 5
                })],
                extra: BTreeMap::new(),
            }],
            ..CompanionEdits::default()
        };
        let projected = features(&edits.traits);
        assert_eq!(projected[0].source.as_deref(), Some("class:tamer"));
        assert_eq!(projected[0].effects[0]["value"], 5);
    }

    #[test]
    fn a_bonus_adds_to_the_number_or_follows_the_formula() {
        assert_eq!(with_bonus(13, None, 0), (13, None));
        assert_eq!(with_bonus(13, None, 2), (15, None));
        assert_eq!(with_bonus(9, None, -3), (6, None));
        assert_eq!(
            with_bonus(0, Some("11 + the spell's level".into()), 1),
            (0, Some("11 + the spell's level +1".into()))
        );
        assert_eq!(with_bonus(i32::MAX, None, 5), (i32::MAX, None));
    }
}
