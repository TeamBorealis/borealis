//! What each block kind prints (spec §6): its flow items, whether it has content (for the
//! "has-content" print rule, §7 rule 9) and its heading.

use super::items::{Filler, Item};
use super::plan::{BlockSpec, Title};
use super::units::Unit;
use super::Env;
use crate::fonts::Style;
use crate::layout::grid::wrap_lines;
use crate::layout::lists::{mastery_list, weapons_title};
use crate::layout::page_features::features_flow::{AppKind, Piece, Region};
use crate::layout::page_features::{choose_summaries, detail_queue, feature_queue, DEITY_H};
use crate::layout::page_spells::{listed_rows, BLOCK_GAP};
use crate::model_types::{Edition, FeatureData, SheetData};
use serde_json::Value;
use std::collections::{HashSet, VecDeque};

/// Rows an attack table shows even when the character has fewer attacks (write-in rows).
const MIN_ATTACK_ROWS: usize = 5;
/// Ruled lines a story region keeps when its text is short (today's sheet: the 2014 Details
/// page and the 2024 Story and gear pages).
fn region_lines(d: &SheetData, key: &str) -> usize {
    let y2014 = d.edition == Edition::Dnd2014;
    match key {
        "traits" if y2014 => 2,
        "traits" | "allies" => 5,
        "ideals" | "bonds" | "flaws" if !y2014 => 4,
        "trinket" if !y2014 => 3,
        "backstory" if y2014 => 6,
        "backstory" => 14,
        "notes" if !y2014 => 6,
        "organization" | "companion" | "quest" | "treasure" if !y2014 => 2,
        "notes" | "treasure" => 2,
        "equipment_notes" | "equipment-notes" => 2,
        _ => 1,
    }
}
/// Size of the names-only feature list.
const NAMES_SIZE: f32 = 7.2;

/// Kinds whose heading the composer passes to their drawers (the others draw their own
/// headings, or none).
fn takes_title(kind: &str) -> bool {
    matches!(
        kind,
        "attacks" | "uses" | "notes" | "saves" | "skills" | "passives"
    )
}

/// A custom title the kind's drawer does not take: it prints as a heading over the block's
/// content (the header has no heading; story text and feature names take theirs themselves).
pub(crate) fn extra_title(spec: &BlockSpec) -> Option<Unit> {
    let Title::Text(t) = &spec.title else {
        return None;
    };
    let own = takes_title(&spec.kind_id)
        || matches!(spec.kind_id.as_str(), "header" | "story")
        || (spec.kind_id == "features" && spec.arrangement == "names");
    (!own && spec.kind.is_some()).then(|| Unit::Title(t.clone()))
}

/// The heading of a block whose drawer takes one (`None` when hidden or self-titled).
pub(crate) fn block_title(env: &Env, spec: &BlockSpec) -> Option<String> {
    if !takes_title(&spec.kind_id) {
        return None;
    }
    match &spec.title {
        Title::Hidden => None,
        Title::Text(t) => Some(t.clone()),
        Title::Default => match spec.kind_id.as_str() {
            "attacks" => Some(weapons_title(env.d).to_string()),
            _ => spec.kind.and_then(|k| k.title).map(str::to_string),
        },
    }
}

/// The name a stub, a report or a continuation heading uses for the block.
pub(crate) fn display_name(env: &Env, spec: &BlockSpec) -> String {
    match &spec.title {
        Title::Text(t) => t.clone(),
        _ => block_title(env, spec)
            .or_else(|| match spec.kind_id.as_str() {
                "story" => sources(spec)
                    .first()
                    .and_then(|k| source(env.d, k))
                    .map(|(_, t, _)| t.to_string()),
                _ => None,
            })
            .or_else(|| spec.kind.and_then(|k| k.title).map(str::to_string))
            .unwrap_or_else(|| spec.kind_name().to_string()),
    }
}

/// The story sources of a story block (`source` or `sources`), default the backstory.
pub(crate) fn sources(spec: &BlockSpec) -> Vec<String> {
    if let Some(list) = spec.options.get("sources").and_then(Value::as_array) {
        return list
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect();
    }
    vec![spec.opt_str("source").unwrap_or("backstory").to_string()]
}

/// `(field id, title, text)` of a story source.
fn source(d: &SheetData, key: &str) -> Option<(&'static str, &'static str, String)> {
    let s = &d.story;
    let other = if d.edition == Edition::Dnd2014 {
        "Additional features"
    } else {
        "Other features"
    };
    Some(match key {
        "backstory" => ("story.backstory", "Backstory", s.backstory.clone()),
        "allies" => ("story.allies", "Allies", s.allies.clone()),
        "organization" | "organisation" => {
            ("story.organization", "Organisation", s.organization.clone())
        }
        "treasure" => ("story.treasure", "Treasure", s.treasure.clone()),
        "quest" => ("story.quest", "Quest items", s.quest.clone()),
        "equipment_notes" | "equipment-notes" => (
            "story.equipment_notes",
            "Equipment notes",
            s.equipment_notes.clone(),
        ),
        "trinket" => ("story.trinket", "Trinket", s.trinket.clone()),
        "notes" => ("story.notes", "Notes", s.notes.clone()),
        "additional_features" | "additional-features" => (
            "story.additional_features",
            other,
            s.additional_features.clone(),
        ),
        "companion" => (
            "xtra.companion",
            "Companion",
            d.extras.companion_name.clone(),
        ),
        "traits" => ("story.traits", "Personality traits", s.traits.clone()),
        "ideals" => ("story.ideals", "Ideals", s.ideals.clone()),
        "bonds" => ("story.bonds", "Bonds", s.bonds.clone()),
        "flaws" => ("story.flaws", "Flaws", s.flaws.clone()),
        _ => return None,
    })
}

fn region(id: &str, title: &str, text: String, (min_lines, fill): (usize, bool)) -> Item {
    Item::P(Piece::Region(Region {
        id: id.to_string(),
        tip: title.to_string(),
        title: title.to_string(),
        text,
        min_lines,
        fill,
    }))
}

/// Regions of `keys`; the last one fills the room left in its block.
fn regions(d: &SheetData, keys: &[String], custom: Option<&str>) -> VecDeque<Item> {
    let found: Vec<_> = keys
        .iter()
        .filter_map(|k| source(d, k).map(|s| (region_lines(d, k), s)))
        .collect();
    let n = found.len();
    found
        .into_iter()
        .enumerate()
        .map(|(i, (lines, (id, title, text)))| {
            let title = match custom {
                Some(t) if n == 1 => t,
                _ => title,
            };
            region(id, title, text, (lines, i + 1 == n))
        })
        .collect()
}

const PERSONALITY: [&str; 4] = ["traits", "ideals", "bonds", "flaws"];

fn personality_keys(d: &SheetData) -> Vec<String> {
    let mut keys: Vec<String> = PERSONALITY.iter().map(|s| s.to_string()).collect();
    if d.edition == Edition::Dnd2024 {
        keys.push("trinket".to_string());
    }
    keys
}

fn appearance_kind(d: &SheetData) -> AppKind {
    if d.edition == Edition::Dnd2014 {
        AppKind::Details
    } else {
        AppKind::Story
    }
}

fn has_text(s: &str) -> bool {
    !s.trim().is_empty()
}

/// Whether the block shows something of this character (furniture never counts).
pub(crate) fn has_content(env: &Env, spec: &BlockSpec) -> bool {
    let d = env.d;
    let s = &d.story;
    match spec.kind_id.as_str() {
        "header" | "notes" => false,
        "portrait" => {
            if spec.opt_str("subject") == Some("companion") {
                d.extras.has_companion_portrait
            } else {
                s.has_portrait
            }
        }
        "appearance" => {
            s.has_portrait
                || [
                    &s.gender, &s.age, &s.height, &s.weight, &s.eyes, &s.skin, &s.hair,
                ]
                .iter()
                .any(|t| has_text(t))
        }
        "personality" => personality_keys(d)
            .iter()
            .filter_map(|k| source(d, k))
            .any(|(_, _, t)| has_text(&t)),
        "story" => sources(spec)
            .iter()
            .filter_map(|k| source(d, k))
            .any(|(_, _, t)| has_text(&t)),
        "companion" => d.extras.companion.is_some() || d.extras.has_companion_portrait,
        "spells" | "slots" => !d.spellcasting.casters.is_empty(),
        "features" => !d.features.is_empty(),
        "equipment" => !d.gear.items.is_empty(),
        "attacks" => !d.combat.attacks.is_empty(),
        "uses" => !d.limited_uses.is_empty(),
        _ => spec.kind.is_some(),
    }
}

/// The sub-columns a block's flow is poured through.
pub(crate) fn sub_columns(spec: &BlockSpec) -> usize {
    let wanted = spec
        .options
        .get("columns")
        .and_then(Value::as_u64)
        .map(|n| n.clamp(1, 3) as usize);
    match (spec.kind_id.as_str(), spec.arrangement.as_str()) {
        (_, _) if wanted.is_some() => wanted.unwrap_or(1),
        ("personality", "grid") | ("equipment", "list") => 2,
        _ => 1,
    }
}

/// The content of a whole block: units drawn one under the other.
pub(crate) fn whole_units(env: &Env, spec: &BlockSpec) -> Vec<Unit> {
    let mut out: Vec<Unit> = extra_title(spec).into_iter().collect();
    out.extend(kind_units(env, spec));
    out
}

fn kind_units(env: &Env, spec: &BlockSpec) -> Vec<Unit> {
    let d = env.d;
    match (spec.kind_id.as_str(), spec.arrangement.as_str()) {
        ("header", "slim") => vec![Unit::HeaderSlim],
        ("header", _) => vec![Unit::HeaderFull],
        ("abilities", "nested") => vec![Unit::AbilitiesNested],
        ("abilities", "row") => vec![Unit::AbilitiesCards(6)],
        ("abilities", "grid") => vec![Unit::AbilitiesCards(3)],
        ("abilities", _) => vec![Unit::AbilitiesColumn],
        ("stats", _) => vec![Unit::Stats],
        ("vitals", _) => vec![Unit::Vitals],
        ("conditions", _) => vec![Unit::Conditions],
        ("attunement", _) => vec![Unit::Attunement],
        ("coins", _) => vec![Unit::Coins],
        ("portrait", _) => vec![Unit::Portrait(spec.opt_str("subject") == Some("companion"))],
        ("slots", _) => {
            let mut out = Vec::new();
            if d.spellcasting.pooled.is_some() {
                out.push(Unit::SpellPooled);
            }
            out.extend(
                d.spellcasting
                    .casters
                    .iter()
                    .enumerate()
                    .map(|(i, _)| Unit::Slots(i + 1)),
            );
            out
        }
        _ => Vec::new(),
    }
}

/// The flow queue of a chain whose first block is `spec`, at scale `k` and width `w`;
/// `room` is the total height of the chain's blocks (for features shown "to fit").
pub(crate) fn flow_queue(env: &Env, spec: &BlockSpec, k: f32, w: f32, room: f32) -> VecDeque<Item> {
    let mut q = kind_queue(env, spec, k, w, room);
    if let Some(t) = extra_title(spec) {
        q.push_front(Item::U(t));
    }
    q
}

fn kind_queue(env: &Env, spec: &BlockSpec, k: f32, w: f32, room: f32) -> VecDeque<Item> {
    let d = env.d;
    let custom = match &spec.title {
        Title::Text(t) => Some(t.as_str()),
        _ => None,
    };
    let units = |v: Vec<Unit>| v.into_iter().map(Item::U).collect::<VecDeque<_>>();
    let title = block_title(env, spec);
    match spec.kind_id.as_str() {
        "saves" => {
            let cols = if spec.arrangement == "two-rows" { 3 } else { 1 };
            units(vec![Unit::Saves(title, cols)])
        }
        "skills" => {
            let by_ability = spec.opt_str("sort") == Some("ability");
            let unit = match spec.arrangement.as_str() {
                "one-column" | "classic" if d.edition == Edition::Dnd2014 && !by_ability => {
                    Unit::SkillsCard
                }
                "two-columns" => Unit::Skills(title, 2, by_ability),
                "three-columns" => Unit::Skills(title, 3, by_ability),
                _ => Unit::Skills(title, 1, by_ability),
            };
            units(vec![unit])
        }
        "passives" => units(vec![Unit::Passives(title)]),
        "senses" => units(vec![Unit::Senses]),
        "proficiencies" => units(vec![Unit::Training]),
        "attacks" => attack_queue(d, title),
        "uses" => {
            let mut q = units(vec![Unit::UseHead(title)]);
            q.extend((0..d.limited_uses.len()).map(|i| Item::U(Unit::UseRow(i))));
            q
        }
        "features" => feature_items(env, spec, k, w, room),
        "spells" => spell_queue(env, spec, w, k),
        "equipment" => equipment_queue(env, spec),
        "appearance" => units(vec![Unit::Appearance(appearance_kind(d))]),
        "personality" => regions(d, &personality_keys(d), None),
        "story" => regions(d, &sources(spec), custom),
        "companion" => companion_queue(d),
        "notes" => VecDeque::from([Item::F(Filler::Notes(title))]),
        _ => VecDeque::new(),
    }
}

fn attack_queue(d: &SheetData, title: Option<String>) -> VecDeque<Item> {
    let n = d.combat.attacks.len();
    let mut q = VecDeque::from([Item::U(Unit::AtkHead(title))]);
    q.extend((0..n).map(|i| Item::U(Unit::AtkRow(i))));
    if n < MIN_ATTACK_ROWS {
        q.push_back(Item::F(Filler::AttackRows(MIN_ATTACK_ROWS - n)));
    }
    if d.edition == Edition::Dnd2024 && !mastery_list(d).is_empty() {
        q.push_back(Item::U(Unit::Mastery));
    }
    q
}

fn feature_items(env: &Env, spec: &BlockSpec, k: f32, w: f32, room: f32) -> VecDeque<Item> {
    let d = env.d;
    match spec.arrangement.as_str() {
        "names" => {
            let title = match &spec.title {
                Title::Hidden => None,
                Title::Text(t) => Some(t.clone()),
                Title::Default => spec.kind.and_then(|k| k.title).map(str::to_string),
            };
            return name_lines(d, k, w, title);
        }
        "summary" => {
            let all: HashSet<usize> = (0..d.features.len()).collect();
            return feature_queue(d, &all, (k, w))
                .into_iter()
                .map(Item::P)
                .collect();
        }
        _ => {}
    }
    let deity = spec.opt_bool("deity") == Some(true);
    let deity_h = if deity { DEITY_H * k } else { 0.0 };
    let summarised = if spec.opt_str("summaries") == Some("to-fit") {
        choose_summaries(d, k, w, room - deity_h)
    } else {
        HashSet::new()
    };
    let mut q: VecDeque<Item> = VecDeque::new();
    if deity {
        q.push_back(Item::U(Unit::Deity));
    }
    q.extend(
        feature_queue(d, &summarised, (k, w))
            .into_iter()
            .map(Item::P),
    );
    q.extend(
        detail_queue(d, &summarised, (k, w))
            .into_iter()
            .map(Item::P),
    );
    q
}

/// Feature names joined with " · ", one unit per printed line.
fn name_lines(d: &SheetData, k: f32, w: f32, title: Option<String>) -> VecDeque<Item> {
    let names: Vec<String> = d.features.iter().map(FeatureData::shown_name).collect();
    let mut q = VecDeque::from([Item::U(Unit::NamesHead(title))]);
    let size = NAMES_SIZE * k;
    let mut line = String::new();
    let mut count = 0;
    for name in names {
        let trial = if line.is_empty() {
            name.clone()
        } else {
            format!("{line} \u{b7} {name}")
        };
        if !line.is_empty() && crate::fonts::text_width(Style::Sans, &trial, size) > w {
            q.push_back(Item::U(Unit::NameLine(std::mem::take(&mut line), count)));
            count = 0;
            line = name;
        } else {
            line = trial;
        }
        count += 1;
    }
    if count > 0 {
        q.push_back(Item::U(Unit::NameLine(line, count)));
    }
    let _ = wrap_lines;
    q
}

fn spell_queue(env: &Env, spec: &BlockSpec, w: f32, k: f32) -> VecDeque<Item> {
    let d = env.d;
    let by_level = spec.arrangement == "by-level";
    let mut q = VecDeque::new();
    if d.spellcasting.pooled.is_some() && !env.slots_placed && !by_level {
        q.push_back(Item::U(Unit::SpellPooled));
    }
    if spec.arrangement == "basic" {
        q.extend((0..d.spellcasting.casters.len()).map(|i| Item::U(Unit::SpellBasic(i))));
        return q;
    }
    for (i, c) in d.spellcasting.casters.iter().enumerate() {
        let n = i + 1;
        let rows = listed_rows(c, env.o.include_unprepared);
        if by_level {
            let mut levels: Vec<u32> = rows.iter().map(|(_, r)| r.level).collect();
            levels.dedup();
            for level in levels {
                let names = rows
                    .iter()
                    .filter(|(_, r)| r.level == level)
                    .map(|(_, r)| r.name.clone())
                    .collect();
                q.push_back(Item::U(Unit::SpellNames { level, names }));
            }
            continue;
        }
        q.push_back(Item::U(Unit::SpellHead(n)));
        if rows.is_empty() {
            q.push_back(Item::U(Unit::SpellEmpty(n)));
        }
        let mut current = None;
        for (index, row) in rows {
            if current != Some(row.level) {
                q.push_back(Item::U(Unit::SpellLevel {
                    caster: n,
                    level: row.level,
                    cont: false,
                }));
                current = Some(row.level);
            }
            q.push_back(Item::U(Unit::SpellRow {
                caster: n,
                index,
                level: row.level,
            }));
        }
        q.push_back(Item::F(Filler::Gap(BLOCK_GAP)));
    }
    let _ = (w, k);
    q
}

fn equipment_queue(env: &Env, spec: &BlockSpec) -> VecDeque<Item> {
    let d = env.d;
    if spec.arrangement == "classic" && spec.preview {
        return VecDeque::from([Item::U(Unit::SummaryEquipment(None))]);
    }
    let hint = format!(
        "{} lb carried",
        crate::layout::page_features::features_flow::trim_num(d.gear.weight)
    );
    let mut q = VecDeque::from([Item::P(Piece::EquipHead {
        title: "Equipment".to_string(),
        hint: Some(hint),
    })]);
    q.extend((0..d.gear.items.len()).map(|i| Item::P(Piece::EquipRow(i))));
    q.push_back(Item::F(Filler::EquipRows));
    q
}

fn companion_queue(d: &SheetData) -> VecDeque<Item> {
    let mut q = VecDeque::new();
    if d.extras.companion.is_some() {
        q.push_back(Item::U(Unit::CompanionScores));
    }
    if d.extras.has_companion_portrait {
        q.push_back(Item::U(Unit::CompanionPortrait));
    }
    if d.extras.companion.is_none() {
        return q;
    }
    let (left, right) = crate::layout::page_companion::queues(d);
    q.extend(left.into_iter().chain(right).map(Item::P));
    q
}
