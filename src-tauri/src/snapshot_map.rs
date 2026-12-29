//! Engine snapshot -> contract `CharacterSnapshot` (identity, levels, abilities, stats, slots).

use crate::dto::{
    AbilityRecord, AbilityState, CharacterSnapshot, CharacterStats, ClassLevelInfo, FeatureEntry,
    LevelState, PointBuyState, ProficiencyGroup, RollRecord, SaveEntry, SelectionProgress,
    SelectionSlot, SkillEntry, StandardArrayState, SuggestedScores,
};
use crate::extras::{self, ui_extras};
use crate::ids::{
    encode_class_slot, encode_slot, flow_priority, tab_for, title_case, ui_type, TABS,
    UNRANKED_FLOW_PRIORITY,
};
use crate::settings::AppSettings;
use crate::state::ContentHub;
use borealis_character::Character;
use borealis_engine::levels::{average_die, point_cost};
use borealis_engine::profile::profile_for;
use borealis_engine::snapshot::{
    CharacterSnapshot as Engine, ClassSnapshot, ElementRef as EngineRef, SlotSnapshot,
};
use borealis_engine::state::AbilityMethod;
use borealis_engine::ClassSlot;
use std::collections::BTreeMap;

const MAX_LEVEL: u32 = 20;
const FEATURE_TYPES: [&str; 5] = [
    "Class Feature",
    "Archetype Feature",
    "Racial Trait",
    "Background Feature",
    "Feat",
];

/// Inputs of a snapshot build.
pub struct MapInput<'a> {
    /// Library id.
    pub id: &'a str,
    /// The character.
    pub character: &'a Character,
    /// Unsaved changes.
    pub dirty: bool,
    /// Display-only file path.
    pub display_path: String,
    /// Content + engine.
    pub hub: &'a ContentHub,
    /// App settings.
    pub settings: &'a AppSettings,
    /// Ability roll history.
    pub rolls: &'a [RollRecord],
    /// Transient warnings of the mutation that produced this snapshot.
    pub warnings: &'a [String],
}

/// Build the UI snapshot of a character.
#[must_use]
pub fn build_snapshot(input: &MapInput<'_>) -> CharacterSnapshot {
    let engine_snap = input.hub.derive(&input.character.build);
    let slots_and_progress = slots(&engine_snap);
    let (slots, progress) = slots_and_progress;
    let ruleset = input.character.ruleset();
    let companions = crate::companion_list::companions(input, &engine_snap);
    CharacterSnapshot {
        id: input.id.to_string(),
        name: input.character.meta.name.clone(),
        ruleset,
        portrait: extras::portrait_data_url(input.character),
        group: input.character.meta.group.clone(),
        favorite: input.character.meta.favorite,
        vault_note: input.character.vault_note.clone(),
        dirty: input.dirty,
        display_path: input.display_path.clone(),
        level: level_state(input, &engine_snap),
        abilities: abilities(input, &engine_snap),
        stats: stats(&engine_snap),
        slots,
        progress,
        spellcasting: extras::spellcasting(input, &engine_snap),
        inventory: extras::inventory(input, &engine_snap),
        details: extras::details(input.character, &engine_snap),
        detail_choices: crate::origin_details::detail_choices(&engine_snap),
        attacks: with_save_dcs(
            crate::attack_rows::attacks(input.character, &engine_snap),
            &engine_snap,
        ),
        companion: companions.first().cloned(),
        companions,
        options: extras::options(input, &engine_snap),
        available_options: extras::available_options(input),
        source_restrictions: extras::source_restrictions(input),
        notices: extras::notices(input, &engine_snap),
        missing_content: extras::missing_content(input),
        play: crate::play_dto::play_state(
            &engine_snap,
            &borealis_engine::spell_tracker::tracker_view(
                &input.hub.engine,
                &input.character.build,
                &engine_snap,
            ),
            &input.character.build.play,
        ),
        added_picks: crate::added_picks::added_picks(&engine_snap),
    }
}

/// Save-based attack rows (Sacred Flame, Vicious Mockery) show `DC 13 DEX` instead of a bonus.
fn with_save_dcs(rows: Vec<crate::dto::Attack>, snap: &Engine) -> Vec<crate::dto::Attack> {
    rows.into_iter()
        .map(|a| {
            let save = snap
                .attacks
                .iter()
                .find(|r| r.uid == a.id)
                .and_then(|r| r.save.as_ref());
            match save {
                Some(s) => crate::dto::Attack {
                    attack_bonus: format!(
                        "DC {} {}",
                        s.dc,
                        s.ability.get(..3).unwrap_or("").to_uppercase()
                    ),
                    to_hit: None,
                    ..a
                },
                None => a,
            }
        })
        .collect()
}

fn level_state(input: &MapInput<'_>, snap: &Engine) -> LevelState {
    let ruleset = input.character.ruleset();
    let engine = &input.hub.engine;
    let can_multiclass = snap.can_multiclass;
    LevelState {
        total: snap.level,
        xp: snap.experience,
        next_level_xp: snap.next_level_xp,
        current_level_xp: engine.xp_threshold(ruleset, snap.level),
        level_up_available: snap.level_up_available,
        can_level_up: snap.level < MAX_LEVEL,
        can_level_down: snap.level > 1,
        can_multiclass,
        multiclass_blocked_reason: (!can_multiclass).then(|| multiclass_reason(input, snap)),
        classes: snap
            .classes
            .iter()
            .map(|c| class_info(input, snap, c))
            .collect(),
    }
}

fn multiclass_reason(input: &MapInput<'_>, snap: &Engine) -> String {
    if !input
        .character
        .build
        .has_option(borealis_engine::ids::OPT_MULTICLASSING)
    {
        return "Multiclassing is switched off for this character.".into();
    }
    match snap.classes.first().and_then(|c| c.class.as_ref()) {
        None => "Choose a class first.".into(),
        Some(_) => {
            let need = snap
                .classes
                .first()
                .map(|c| class_info(input, snap, c))
                .and_then(|c| c.multiclass_prerequisite);
            need.map_or_else(
                || "The multiclassing requirements are not met.".into(),
                |p| format!("Multiclassing requires {p}."),
            )
        }
    }
}

/// HR3: a multiclass whose pick in its `Multiclass (Level n)` slot does not meet the
/// prerequisites.
fn multiclass_prerequisites_unmet(snap: &Engine, c: &ClassSnapshot) -> bool {
    let (ClassSlot::Multi { .. }, Some(class)) = (&c.slot, &c.class) else {
        return false;
    };
    snap.slots.iter().any(|s| {
        s.ty == "Multiclass"
            && s.prerequisites_unmet
            && s.chosen.as_ref().is_some_and(|x| x.id == class.id)
    })
}

fn class_info(input: &MapInput<'_>, snap: &Engine, c: &ClassSnapshot) -> ClassLevelInfo {
    let die = c.hit_die.unwrap_or(0);
    let stored = borealis_engine::levels::rolls_for(&input.character.build.hp_rolls, &c.slot);
    let is_max = |i: usize| i == 0 && c.slot == ClassSlot::Main;
    let hp_rolls = (0..c.level as usize)
        .map(|i| match borealis_engine::levels::stored_roll(stored, i) {
            _ if is_max(i) => die,
            Some(v) => v,
            None => average_die(die),
        })
        .collect();
    let hp_average = (0..c.level as usize)
        .map(|i| !is_max(i) && borealis_engine::levels::stored_roll(stored, i).is_none())
        .collect();
    let prerequisite = c.class.as_ref().and_then(|cls| {
        let store = &input.hub.store;
        let sibling = cls.id.replace("_CLASS_", "_MULTICLASS_");
        [cls.id.as_str(), sibling.as_str()]
            .iter()
            .filter_map(|id| store.element(id))
            .find_map(|el| {
                el.multiclass
                    .as_ref()
                    .map(|m| m.prerequisite.clone())
                    .or_else(|| (el.ty == "Multiclass").then(|| el.prerequisite.clone()))
            })
            .filter(|p| !p.trim().is_empty())
    });
    ClassLevelInfo {
        slot_id: encode_class_slot(&c.slot),
        class_id: c.class.as_ref().map(|e| e.id.clone()),
        name: c.class.as_ref().map(|e| e.name.clone()),
        level: c.level,
        hit_die: die,
        is_main: c.slot == ClassSlot::Main,
        subclass: c.archetypes.first().map(engine_ref),
        hp_rolls,
        hp_average,
        multiclass_prerequisite: prerequisite,
        prerequisites_unmet: multiclass_prerequisites_unmet(snap, c),
    }
}

fn engine_ref(e: &EngineRef) -> crate::dto::ElementRef {
    crate::dto::ElementRef {
        id: e.id.clone(),
        name: e.name.clone(),
        ty: ui_type(&e.ty).to_string(),
        source: e.source.clone(),
    }
}

/// Which standard-array values are assigned, derived from the stored base scores.
///
/// The lowest array value doubles as the "unassigned" placeholder, so it only counts as assigned
/// once every other value is placed.
#[must_use]
pub fn standard_array_assignment(base: [i32; 6], array: [i32; 6]) -> [Option<i32>; 6] {
    let low = array.iter().copied().min().unwrap_or(8);
    let mut assigned = [None; 6];
    for (i, v) in base.iter().enumerate() {
        let duplicate = assigned.contains(&Some(*v));
        if array.contains(v) && *v != low && !duplicate {
            assigned[i] = Some(*v);
        }
    }
    let placed = assigned.iter().flatten().count();
    if placed == array.len() - 1 {
        if let Some(i) = (0..6).find(|i| assigned[*i].is_none() && base[*i] == low) {
            assigned[i] = Some(low);
        }
    }
    assigned
}

fn abilities(input: &MapInput<'_>, snap: &Engine) -> AbilityState {
    let state = &input.character.build;
    let ruleset = input.character.ruleset();
    let generation = profile_for(ruleset).ability_generation();
    let unrestricted = ui_extras(input.character).point_buy_unrestricted;
    let get = |i: usize| snap.abilities.get(i);
    let method = state.abilities.method;
    let (min, max) = generation.point_buy_range;
    let point_buy = (method == AbilityMethod::PointBuy).then(|| {
        let pb = snap
            .point_buy
            .clone()
            .unwrap_or(borealis_engine::levels::PointBuy {
                budget: input.settings.point_buy_budget,
                spent: 0,
                remaining: input.settings.point_buy_budget,
            });
        PointBuyState {
            budget: pb.budget,
            spent: pb.spent,
            remaining: pb.remaining,
            costs: (min..=max).map(|s| (s, point_cost(s))).collect(),
            min,
            max,
            unrestricted,
        }
    });
    let standard_array = (method == AbilityMethod::StandardArray).then(|| {
        let assigned = extras::array_assignment(input.character, generation.standard_array);
        let used: Vec<i32> = assigned.iter().flatten().copied().collect();
        StandardArrayState {
            values: generation.standard_array.to_vec(),
            unassigned: generation
                .standard_array
                .iter()
                .copied()
                .filter(|v| !used.contains(v))
                .collect(),
            assigned: AbilityRecord::from_fn(|i| assigned[i]),
        }
    });
    let cap = snap.abilities.first().map_or(20, |a| a.maximum);
    let over_cap = snap
        .abilities
        .iter()
        .enumerate()
        .filter(|(_, a)| a.base + a.additional > a.maximum)
        .map(|(i, _)| crate::ids::ABILITY_KEYS[i].to_string())
        .collect();
    AbilityState {
        method: method.into(),
        base: AbilityRecord::from_fn(|i| state.abilities.base[i]),
        bonus: AbilityRecord::from_fn(|i| get(i).map_or(0, |a| a.additional)),
        bonus_sources: AbilityRecord::from_fn(|i| {
            get(i)
                .and_then(|a| snap.stats.get(&a.name))
                .map(|s| {
                    s.sources
                        .iter()
                        .filter(|(label, v)| *v != 0 && label != "Base")
                        .map(|(label, v)| format!("{label} {v:+}"))
                        .collect()
                })
                .unwrap_or_default()
        }),
        final_score: AbilityRecord::from_fn(|i| get(i).map_or(10, |a| a.score)),
        modifier: AbilityRecord::from_fn(|i| get(i).map_or(0, |a| a.modifier)),
        save: AbilityRecord::from_fn(|i| {
            get(i).map_or(SaveEntry::default(), |a| SaveEntry {
                bonus: a.save,
                proficient: a.save_proficient,
            })
        }),
        check: crate::play_rolls::ability_checks(snap),
        cap,
        over_cap,
        point_buy,
        standard_array,
        rolls: input.rolls.to_vec(),
        suggested: suggested_scores(input, snap),
    }
}

/// Tester B11 (B-135): the main class's standard array assignment, when the ruleset's tables have one.
fn suggested_scores(input: &MapInput<'_>, snap: &Engine) -> Option<SuggestedScores> {
    let class = snap
        .classes
        .iter()
        .find(|c| c.slot == ClassSlot::Main)?
        .class
        .as_ref()?;
    let array = input
        .hub
        .engine
        .universe(input.character.build.ruleset)
        .tables()
        .standard_array_for(&class.name)?;
    Some(SuggestedScores {
        class_name: class.name.clone(),
        scores: AbilityRecord::from_fn(|i| array[i]),
    })
}

fn stats(snap: &Engine) -> CharacterStats {
    let skills: Vec<SkillEntry> = snap
        .skills
        .iter()
        .map(|s| SkillEntry {
            key: s.name.clone(),
            // a homebrew skill's own name ("Lore (Tides)"); the eighteen are named from their key
            name: s.label.clone().unwrap_or_else(|| title_case(&s.name)),
            ability: crate::ids::ability_key(&s.ability),
            bonus: s.total,
            proficiency: if s.expertise {
                "expertise"
            } else if s.proficient {
                "proficient"
            } else if s.half_proficiency {
                "half"
            } else {
                "none"
            }
            .to_string(),
        })
        .collect();
    let passive = snap.skill("perception").map_or(10, |s| s.passive);
    let mut languages = Vec::new();
    let mut groups: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut features = Vec::new();
    for reg in &snap.elements {
        let e = &reg.element;
        match e.ty.as_str() {
            "Language" => languages.push(e.name.clone()),
            // a homebrew `Skill` element the character has is its skill proficiency, like an SRD skill's Proficiency
            "Proficiency" | "Skill" => {
                let (label, value) = e.name.split_once(" (").map_or_else(
                    || ("Proficiency".to_string(), e.name.clone()),
                    |(l, v)| (l.to_string(), v.trim_end_matches(')').to_string()),
                );
                groups.entry(label).or_default().push(value);
            }
            t if FEATURE_TYPES.contains(&t) => features.push(FeatureEntry {
                name: e.name.clone(),
                source: e.source.clone(),
            }),
            _ => {}
        }
    }
    CharacterStats {
        proficiency_bonus: snap.proficiency_bonus,
        armor_class: snap.armor_class,
        initiative: snap.initiative,
        speed: snap.speed.walk,
        hp_max: snap.hit_points,
        passive_perception: passive,
        skills,
        languages,
        proficiencies: groups
            .into_iter()
            .map(|(label, values)| ProficiencyGroup { label, values })
            .collect(),
        features,
    }
}

/// Builder tab of a slot: the tab of the type it selects. A choice of a type with no tab of its
/// own (a list, a class feature, ...) sits with its owner's other choices: a background's on
/// Background, a species' on Race, a feat's on Feats (B2: Magic Initiate's Spellcasting Ability).
fn slot_tab(s: &SlotSnapshot) -> &'static str {
    if s.owner.id.contains("ABILITYSCOREIMPROVEMENT") || s.owner.ty == "Ability Score Improvement" {
        return "abilities";
    }
    match tab_for(&s.ty) {
        "class" if matches!(s.ty.as_str(), "Alignment" | "Deity") => "background",
        "class" => match s.owner.ty.as_str() {
            "Background" | "Background Feature" => "background",
            "Race" | "Sub Race" | "Species" | "Racial Trait" => "race",
            "Feat" => "feats",
            _ => "class",
        },
        other => other,
    }
}

/// Selection Flow group order (A10, `specs/ui-inventory.md` 3.6): Aurora asks the Race group, then
/// Class, Background, Ability Score Improvement, Language, Proficiency, Feat, Companion and Spell.
/// A slot belongs to the group of its tab, so a species' own sub-choice (Draconic Ancestry) or a
/// background's lists (Alignment, its ability scores) are asked with their owner.
const FLOW_TABS: [&str; 9] = [
    "race",
    "class",
    "background",
    "abilities",
    "languages",
    "proficiencies",
    "feats",
    "companion",
    "spells",
];

/// Rank of a tab in [`FLOW_TABS`] (an unknown tab after them all).
fn flow_tab_rank(tab: &str) -> usize {
    FLOW_TABS
        .iter()
        .position(|t| *t == tab)
        .unwrap_or(FLOW_TABS.len())
}

/// Selection Flow priority of an open slot: that of the type it selects. A feat's own choice of an
/// unranked type ranks as a feat, so it is asked before the spells that depend on it (B2: the
/// Magic Initiate block needs its Spellcasting Ability).
fn slot_priority(s: &SlotSnapshot) -> u8 {
    match flow_priority(&s.ty) {
        UNRANKED_FLOW_PRIORITY if s.owner.ty == "Feat" => flow_priority("Feat"),
        p => p,
    }
}

/// Heading a Feats slot is listed under: its feat, named as the feat's spellcasting block when the
/// feat casts (`Magic Initiate (Cleric)`), so the choice reads as that feat's (B2).
fn feat_label(snap: &Engine, s: &SlotSnapshot) -> String {
    snap.slots
        .iter()
        .filter(|o| o.owner.id == s.owner.id && o.key.instance == s.key.instance)
        .find_map(|o| o.spellcasting_label.clone())
        .unwrap_or_else(|| s.owner.name.clone())
}

/// A7: what a Weapon Mastery pick is, numbered when the feature gives several ("(1 of 2)").
const MASTERY_HINT: &str = "Choose a kind of weapon whose mastery property you can use";

fn other_edition(
    o: &borealis_engine::snapshot::OtherEditionOptions,
) -> crate::dto::OtherEditionOptions {
    crate::dto::OtherEditionOptions {
        edition: o.edition,
        rejected: o.rejected,
        not_allowed: o.not_allowed,
    }
}

/// The line shown under a picker's title: for a Weapon Mastery slot, what the pick is and which of
/// its feature's mastery slots (the shown slots of the same owner) it is; none for other slots.
fn slot_hint(snap: &Engine, s: &SlotSnapshot) -> Option<String> {
    let is_mastery = |o: &SlotSnapshot| crate::play_api::is_mastery_slot(&o.ty, &o.name);
    if !is_mastery(s) {
        return None;
    }
    let siblings: Vec<&SlotSnapshot> = snap
        .slots
        .iter()
        .filter(|o| is_shown(o) && is_mastery(o) && o.owner.id == s.owner.id)
        .collect();
    let at = siblings.iter().position(|o| o.key == s.key);
    Some(match at {
        Some(i) if siblings.len() > 1 => {
            format!("{MASTERY_HINT} ({} of {})", i + 1, siblings.len())
        }
        _ => MASTERY_HINT.to_string(),
    })
}

/// A slot the builder lists: not rejected, and not an empty optional one (SO-5).
fn is_shown(s: &SlotSnapshot) -> bool {
    s.rejected.is_none() && !is_hidden_empty_optional(s)
}

/// engine-optional-sole-option SO-5: an optional slot with no options and no choice is disabled
/// and not shown (a required one stays, empty, and still requires a selection). The app always
/// derives with options included, so an empty list here means nothing is on offer.
fn is_hidden_empty_optional(s: &SlotSnapshot) -> bool {
    s.optional
        && s.chosen.is_none()
        && s.list_choice.is_none()
        && s.missing.is_none()
        && s.options.is_empty()
        && s.list_items.is_empty()
}

fn slots(snap: &Engine) -> (Vec<SelectionSlot>, SelectionProgress) {
    let mut out = Vec::new();
    // (group, type priority, slot order): the first is Next selection (A10)
    let mut ranked: Vec<(usize, u8, usize)> = Vec::new();
    let mut by_tab: BTreeMap<String, usize> = TABS.iter().map(|t| ((*t).to_string(), 0)).collect();
    for s in snap.slots.iter().filter(|s| is_shown(s)) {
        let tab = slot_tab(s);
        let required = !s.optional;
        let chosen = chosen_ref(s);
        let unfilled = required && chosen.is_none();
        if unfilled {
            if let Some(n) = by_tab.get_mut(tab) {
                *n += 1;
            }
            if !s.locked {
                ranked.push((flow_tab_rank(tab), slot_priority(s), out.len()));
            }
        }
        let class_slot_id = crate::caster_ids::slot_caster_id(snap, s);
        let (group_id, group_label) = if s.owner.ty == "Multiclass" {
            (Some(s.owner.id.clone()), Some(s.owner.name.clone()))
        } else if tab == "spells" && class_slot_id.is_none() {
            // B1: a feat's or species' spell pick names its source (`Magic Initiate (Cleric)`)
            (None, s.spellcasting_label.clone())
        } else if tab == "feats" && s.owner.ty == "Feat" {
            (None, Some(feat_label(snap, s)))
        } else {
            (None, None)
        };
        out.push(SelectionSlot {
            id: encode_slot(&s.key),
            tab: tab.to_string(),
            group_id,
            group_label,
            class_slot_id,
            title: s.name.clone(),
            element_type: ui_type(&s.ty).to_string(),
            ordinal: s.key.ordinal,
            of: s.number,
            required,
            locked: s.locked,
            chosen,
            required_level: (s.level > 1).then_some(s.level),
            allow_replace: s.replaceable,
            hint: slot_hint(snap, s),
            gained_on_level: s.gained_level,
            replaced: s
                .replaced
                .iter()
                .map(|r| crate::dto::ReplacedPick {
                    id: r.pick.id.clone(),
                    name: r.pick.name.clone(),
                    level: r.level,
                })
                .collect(),
            empty_reason: s
                .empty_reason
                .as_ref()
                .map(|r| crate::dto::SlotEmptyReason {
                    other_edition: r.other_edition.as_ref().map(other_edition),
                    restricted: r.restricted,
                }),
            left_out: s.left_out.as_ref().map(other_edition),
            problem: s.problem.as_ref().map(|p| p.message.clone()),
            prerequisites_unmet: s.prerequisites_unmet,
            selection_budget: s.selection_budget.as_ref().map(|b| crate::dto::SelectionBudgetSummary {
                name: b.name.clone(),
                maximum: b.maximum,
                spent: b.spent,
                remaining: b.remaining,
                exceeded: b.exceeded,
            }),
        });
    }
    ranked.sort();
    let next_slot_id = ranked.first().map(|(_, _, i)| out[*i].id.clone());
    let progress = SelectionProgress {
        total: out.len(),
        remaining: by_tab.values().sum(),
        next_slot_id,
        by_tab,
    };
    (out, progress)
}

/// The shown choice of a slot: the stored pick or list entry (a locked slot always holds one).
fn chosen_ref(s: &SlotSnapshot) -> Option<crate::dto::ElementRef> {
    if let Some(c) = &s.chosen {
        return Some(engine_ref(c));
    }
    let id = s.list_choice?;
    let name = s
        .list_items
        .iter()
        .find(|(i, _)| *i == id)
        .map_or_else(|| id.to_string(), |(_, n)| n.clone());
    Some(crate::dto::ElementRef {
        id: id.to_string(),
        name,
        ty: "list".into(),
        source: s.owner.source.clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use borealis_engine::snapshot::{ElementRef, OptionRef};
    use borealis_engine::state::SlotKey;

    fn element(id: &str) -> ElementRef {
        ElementRef {
            id: id.into(),
            name: id.into(),
            ty: "Language".into(),
            source: "Test".into(),
        }
    }

    fn slot(optional: bool, options: usize) -> SlotSnapshot {
        SlotSnapshot {
            key: SlotKey::new("ID_T_OWNER", 0, 1),
            owner: element("ID_T_OWNER"),
            name: "Pick".into(),
            ty: "Language".into(),
            level: 1,
            number: 1,
            optional,
            chosen: None,
            list_choice: None,
            list_items: Vec::new(),
            requires_selection: !optional,
            all_known: false,
            locked: false,
            default: None,
            rejected: None,
            missing: None,
            spellcasting: None,
            spellcasting_label: None,
            prepared: false,
            options: (0..options)
                .map(|i| OptionRef {
                    id: format!("ID_T_OPT_{i}"),
                    name: format!("Option {i}"),
                    source: "Test".into(),
                    level: None,
                    edition: None,
                    prerequisites_unmet: false,
                    selection_cost: None,
                })
                .collect(),
            replaceable: false,
            gained_level: 1,
            replaced: Vec::new(),
            empty_reason: None,
            left_out: None,
            problem: None,
            prerequisites_unmet: false,
            selection_budget: None,
        }
    }

    #[test]
    fn optional_slot_without_options_is_hidden() {
        assert!(is_hidden_empty_optional(&slot(true, 0)));
    }

    #[test]
    fn optional_slot_with_an_option_stays() {
        assert!(!is_hidden_empty_optional(&slot(true, 1)));
    }

    #[test]
    fn required_slot_without_options_stays_and_requires_selection() {
        let s = slot(false, 0);
        assert!(!is_hidden_empty_optional(&s));
        assert!(s.requires_selection);
    }

    #[test]
    fn optional_slot_holding_a_choice_stays() {
        let mut s = slot(true, 0);
        s.list_choice = Some(2);
        assert!(!is_hidden_empty_optional(&s));
    }
}
