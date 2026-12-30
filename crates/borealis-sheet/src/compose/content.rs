//! What each block kind prints (spec §6): its flow items, whether it has content (for the
//! "has-content" print rule, §7 rule 9) and its heading.

use super::items::{Filler, Item};
use super::plan::{BlockSpec, Title};
use super::units::{Atk, SlotStyle, Unit, UseList};
use super::Env;
use crate::fonts::Style;
use crate::layout::grid::wrap_lines;
use crate::layout::lists::{mastery_list, weapons_title};
use crate::layout::page_features::features_flow::{block_gap, AppKind, Feat, Piece, Region};
use crate::layout::page_features::{
    choose_summaries, detail_queue, feature_queue, FeatureView, Groups, DEITY_H,
};
use crate::layout::page_spells::{listed_rows, BLOCK_GAP};
use crate::model_ids as id;
use crate::model_types::{Edition, FeatureData, SheetData};
use serde_json::Value;
use std::collections::{HashSet, VecDeque};

/// Rows an attack table shows even when the character has fewer attacks (write-in rows).
const MIN_ATTACK_ROWS: usize = 5;
/// Rows the Classic attack table shows before its notes lines.
const CLASSIC_ATTACK_ROWS: usize = 3;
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
/// Block option of a list: ruled write-in lines fill the room under its rows (the limited uses
/// of the Compact layout, whose block grows with its neighbours).
pub(crate) const WRITE_IN: &str = "writeIn";

/// Size of the names-only feature list.
const NAMES_SIZE: f32 = 7.2;

/// Kinds whose heading the composer passes to their drawers.
fn takes_title(kind: &str) -> bool {
    matches!(
        kind,
        "attacks" | "uses" | "trackers" | "notes" | "saves" | "skills" | "passives"
    )
}

/// Kinds whose drawer has a section heading built in: a block title replaces it, and a hidden
/// title (or the Classic frame's caption) removes it.
fn built_in_heading(kind: &str) -> bool {
    matches!(
        kind,
        "senses"
            | "proficiencies"
            | "conditions"
            | "attunement"
            | "coins"
            | "appearance"
            | "equipment"
            | "spells"
    )
}

/// Whether the block draws the Classic frame, which shows the title as a caption under the
/// content (spec §6.1).
pub(crate) fn classic_frame(spec: &BlockSpec) -> bool {
    spec.frame.as_deref() == Some("classic")
}

/// The title the block's content shows at its top: the block's own, or none under a Classic
/// frame (its caption shows the title instead).
pub(crate) fn content_title(spec: &BlockSpec) -> Title {
    if classic_frame(spec) {
        Title::Hidden
    } else {
        spec.title.clone()
    }
}

/// A custom title the kind's drawer does not take: it prints as a heading over the block's
/// content (the header has no heading; story text and features put theirs in place of their
/// own first heading).
pub(crate) fn extra_title(spec: &BlockSpec) -> Option<Unit> {
    let Title::Text(t) = content_title(spec) else {
        return None;
    };
    let kind = spec.kind_id.as_str();
    let own = takes_title(kind)
        || built_in_heading(kind)
        || matches!(kind, "header" | "story" | "features" | "companion");
    (!own && spec.kind.is_some()).then_some(Unit::Title(t))
}

/// The heading of a block whose drawer takes one (`None` when hidden or self-titled).
pub(crate) fn block_title(env: &Env, spec: &BlockSpec) -> Option<String> {
    if !takes_title(&spec.kind_id) {
        return None;
    }
    match content_title(spec) {
        Title::Hidden => None,
        Title::Text(t) => Some(t),
        Title::Default => default_title(env, spec),
    }
}

/// The kind's own heading for this character (edition-aware), if it has one.
fn default_title(env: &Env, spec: &BlockSpec) -> Option<String> {
    let y2014 = env.d.edition == Edition::Dnd2014;
    let own = match spec.kind_id.as_str() {
        "attacks" => weapons_title(env.d),
        "proficiencies" if y2014 => "Proficiencies & languages",
        "proficiencies" => "Training & proficiencies",
        "attunement" => "Magic item attunement",
        "coins" => "Coins",
        "spells" => "Cantrips & spells",
        // The creature's name ("Wolf"), as 1.5's companion page was titled; several companions
        // are each headed by their own name, under "Companions" (#109).
        "companion" => {
            let mut blocks = env.d.extras.stat_blocks();
            let first = blocks.next();
            if blocks.next().is_some() {
                return Some(COMPANIONS_TITLE.to_string());
            }
            return first
                .map(|(_, c)| c.title())
                .or_else(|| spec.kind.and_then(|k| k.title).map(str::to_string));
        }
        "story" => {
            return sources(spec)
                .first()
                .and_then(|k| source(env.d, k))
                .map(|(_, t, _)| t.to_string())
        }
        _ => return spec.kind.and_then(|k| k.title).map(str::to_string),
    };
    Some(own.to_string())
}

/// The caption a Classic frame shows under the block (`None`: no caption).
pub(crate) fn caption(env: &Env, spec: &BlockSpec) -> Option<String> {
    if !classic_frame(spec) {
        return None;
    }
    match &spec.title {
        Title::Hidden => None,
        Title::Text(t) => Some(t.clone()),
        Title::Default => default_title(env, spec),
    }
}

/// The name a stub, a report or a continuation heading uses for the block.
pub(crate) fn display_name(env: &Env, spec: &BlockSpec) -> String {
    match &spec.title {
        Title::Text(t) => t.clone(),
        _ => match spec.kind_id.as_str() {
            "attacks" | "story" => default_title(env, spec),
            "features" => feature_view(spec)
                .groups
                .title(env.d.edition)
                .or_else(|| spec.kind.and_then(|k| k.title))
                .map(str::to_string),
            _ => spec.kind.and_then(|k| k.title).map(str::to_string),
        }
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

/// Regions of `keys`; the last one fills the room left in its block. A single region takes the
/// block's title (none when hidden).
fn regions(d: &SheetData, keys: &[String], block_title: &Title) -> VecDeque<Item> {
    let found: Vec<_> = keys
        .iter()
        .filter_map(|k| source(d, k).map(|s| (region_lines(d, k), s)))
        .collect();
    let n = found.len();
    found
        .into_iter()
        .enumerate()
        .map(|(i, (lines, (id, title, text)))| {
            let title = match block_title {
                Title::Text(t) if n == 1 => t.as_str(),
                Title::Hidden if n == 1 => "",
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
                d.extras.has_companion_portrait()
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
        "companion" => d.extras.stat_blocks().next().is_some(),
        "spells" | "slots" => !d.spellcasting.casters.is_empty(),
        "features" => {
            let groups = feature_view(spec).groups;
            d.features.iter().any(|f| groups.has(f.group))
        }
        "actions" => !d.actions.is_empty(),
        "trackers" => !d.trackers.is_empty(),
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
        ("spells", "classic") => 3,
        _ => 1,
    }
}

/// Whether a block's sub-columns come out even (Classic spells) instead of filling in turn.
pub(crate) fn balanced(spec: &BlockSpec) -> bool {
    spec.kind_id == "spells" && spec.arrangement == "classic"
}

/// The content of a whole block: units drawn one under the other.
pub(crate) fn whole_units(env: &Env, spec: &BlockSpec) -> Vec<Unit> {
    let mut out: Vec<Unit> = extra_title(spec).into_iter().collect();
    out.extend(kind_units(env, spec));
    out
}

fn kind_units(env: &Env, spec: &BlockSpec) -> Vec<Unit> {
    let d = env.d;
    let title = content_title(spec);
    match (spec.kind_id.as_str(), spec.arrangement.as_str()) {
        ("header", "slim") => vec![Unit::HeaderSlim],
        ("header", "classic") => vec![Unit::HeaderClassic],
        ("header", _) => vec![Unit::HeaderFull],
        ("abilities", "nested") => vec![Unit::AbilitiesNested],
        ("abilities", "row") => vec![Unit::AbilitiesCards(6)],
        ("abilities", "grid") => vec![Unit::AbilitiesCards(3)],
        ("abilities", "classic") => vec![Unit::AbilitiesClassic],
        ("abilities", _) => vec![Unit::AbilitiesColumn],
        ("stats", "grid") => vec![Unit::StatsGrid],
        ("stats", "classic") => vec![Unit::StatsClassic],
        ("stats", _) => vec![Unit::Stats],
        ("vitals", "stacked") => vec![Unit::VitalsStacked],
        ("vitals", "classic") => vec![Unit::VitalsClassic],
        ("vitals", _) => vec![Unit::Vitals],
        ("conditions", a) => vec![Unit::Conditions(title, a == "column")],
        ("attunement", a) => vec![Unit::Attunement(title, a == "row")],
        ("coins", "strip") => vec![Unit::CoinsStrip(title)],
        ("coins", a) => vec![Unit::Coins(title, a == "column")],
        ("portrait", _) => vec![Unit::Portrait(spec.opt_str("subject") == Some("companion"))],
        ("slots", "classic") => vec![Unit::ClassicCasting],
        ("slots", "compact") => vec![Unit::SlotsCompact(title)],
        ("slots", a) => {
            let style = if a == "grid" {
                SlotStyle::Grid
            } else {
                SlotStyle::Row
            };
            let mut out = Vec::new();
            if d.spellcasting.pooled.is_some() {
                // A custom title goes on the first caster's table; a hidden one hides all.
                let pooled = if title == Title::Hidden {
                    Title::Hidden
                } else {
                    Title::Default
                };
                out.push(Unit::SpellPooled(pooled));
            }
            out.extend(d.spellcasting.casters.iter().enumerate().map(|(i, _)| {
                let t = match (&title, i) {
                    (Title::Text(_), 0) | (Title::Hidden, _) => title.clone(),
                    _ => Title::Default,
                };
                Unit::Slots(i + 1, style, t)
            }));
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
    let units = |v: Vec<Unit>| v.into_iter().map(Item::U).collect::<VecDeque<_>>();
    let title = block_title(env, spec);
    let own = content_title(spec);
    let classic = spec.arrangement == "classic";
    match spec.kind_id.as_str() {
        "saves" if classic => units(vec![Unit::SavesClassic(title)]),
        "saves" => {
            let cols = if spec.arrangement == "two-rows" { 3 } else { 1 };
            units(vec![Unit::Saves(title, cols)])
        }
        "skills" => {
            let by_ability = spec.opt_str("sort") == Some("ability");
            let unit = match spec.arrangement.as_str() {
                "classic" => Unit::SkillsClassic(title, by_ability),
                "one-column" if d.edition == Edition::Dnd2014 && !by_ability => Unit::SkillsCard,
                "two-columns" => Unit::Skills(title, 2, by_ability),
                "three-columns" => Unit::Skills(title, 3, by_ability),
                _ => Unit::Skills(title, 1, by_ability),
            };
            units(vec![unit])
        }
        "passives" if classic => units(vec![Unit::PassivesClassic(title)]),
        "passives" => units(vec![Unit::Passives(title)]),
        "senses" => units(vec![Unit::Senses(own)]),
        "proficiencies" => units(vec![Unit::Training(own)]),
        "attacks" => attack_queue(d, title, attack_style(&spec.arrangement)),
        "uses" => {
            let mut q = use_queue(UseList::Limited, d.limited_uses.len(), title);
            if spec.opt_bool(WRITE_IN) == Some(true) {
                q.push_back(Item::F(Filler::Notes(None, false)));
            }
            q
        }
        "trackers" => use_queue(UseList::Trackers, d.trackers.len(), title),
        "features" => feature_items(env, spec, k, w, room),
        "actions" => action_items(d, spec, k, w),
        "spells" if classic => classic_spell_queue(env),
        "spells" => spell_queue(env, spec, &own),
        "equipment" if classic && !spec.preview => classic_equipment_queue(d),
        "equipment" => equipment_queue(env, spec, &own),
        "appearance" if spec.page_portrait => units(vec![Unit::AppearanceFields(own)]),
        "appearance" => units(vec![Unit::Appearance(appearance_kind(d), own)]),
        "personality" if classic => personality_boxes(d),
        "personality" => regions(d, &personality_keys(d), &Title::Default),
        "story" => regions(d, &sources(spec), &own),
        "companion" => companion_queue(env, spec),
        "notes" => VecDeque::from([Item::F(Filler::Notes(title, classic_frame(spec)))]),
        _ => VecDeque::new(),
    }
}

/// A uses table: its head and one row per use.
fn use_queue(list: UseList, rows: usize, title: Option<String>) -> VecDeque<Item> {
    let mut q = VecDeque::from([Item::U(Unit::UseHead(list, title))]);
    q.extend((0..rows).map(|i| Item::U(Unit::UseRow(list, i))));
    q
}

/// Which features a features block shows, and its spacing.
pub(crate) fn feature_view(spec: &BlockSpec) -> FeatureView {
    FeatureView {
        groups: Groups::parse(spec.opt_str("groups")),
        tight: spec.opt_str("spacing") == Some("tight"),
    }
}

/// What the features let the character do, under a heading for each thing it takes: each with
/// its first sentence, or by name only with the names of a group sharing lines.
fn action_items(d: &SheetData, spec: &BlockSpec, k: f32, w: f32) -> VecDeque<Item> {
    let tight = feature_view(spec).tight;
    let mut q = VecDeque::new();
    let mut n = 0;
    for group in d.actions.chunk_by(|a, b| a.kind == b.kind) {
        let heading = group[0].kind.heading();
        if spec.arrangement == "names" {
            if !q.is_empty() {
                q.push_back(Item::F(Filler::Gap(block_gap(k, tight))));
            }
            q.push_back(group_heading(heading));
            let names = group.iter().map(|a| a.name.clone()).collect();
            q.extend(name_line_units(names, k, w).into_iter().map(Item::U));
            continue;
        }
        q.push_back(group_heading(heading));
        for a in group {
            n += 1;
            q.push_back(Item::P(Piece::Feature(Feat {
                n,
                ids: id::ACTION,
                tight,
                name: a.name.clone(),
                tag: String::new(),
                pips: 0,
                text: a.text.clone(),
                cont: false,
                detail: false,
                summarised: false,
                group: heading.to_string(),
                after_table: false,
            })));
        }
    }
    q
}

fn group_heading(title: &str) -> Item {
    Item::P(Piece::Heading {
        title: title.to_string(),
        hint: None,
    })
}

fn attack_style(arrangement: &str) -> Atk {
    match arrangement {
        "compact" => Atk::Narrow,
        "classic" => Atk::Classic,
        _ => Atk::Auto,
    }
}

fn attack_queue(d: &SheetData, title: Option<String>, style: Atk) -> VecDeque<Item> {
    let n = d.combat.attacks.len();
    let mut q = VecDeque::from([Item::U(Unit::AtkHead(title, style))]);
    q.extend((0..n).map(|i| Item::U(Unit::AtkRow(i, style))));
    if style == Atk::Classic {
        if n < CLASSIC_ATTACK_ROWS {
            q.push_back(Item::F(Filler::AttackRows(CLASSIC_ATTACK_ROWS - n)));
        }
        q.push_back(Item::U(Unit::AtkNotes));
        return q;
    }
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
    let view = feature_view(spec);
    match spec.arrangement.as_str() {
        "names" => {
            let title = match content_title(spec) {
                Title::Hidden => None,
                Title::Text(t) => Some(t),
                Title::Default => view
                    .groups
                    .title(d.edition)
                    .or_else(|| spec.kind.and_then(|k| k.title))
                    .map(str::to_string),
            };
            return name_lines(d, view.groups, (k, w), title);
        }
        "summary" => {
            let all: HashSet<usize> = (0..d.features.len()).collect();
            return summaries(env, spec, (k, w), &all);
        }
        _ => {}
    }
    let deity = spec.opt_bool("deity") == Some(true);
    let deity_h = if deity { DEITY_H * k } else { 0.0 };
    let summarised = if spec.opt_str("summaries") == Some("to-fit") {
        choose_summaries(d, view, (k, w), room - deity_h)
    } else {
        HashSet::new()
    };
    let mut q: VecDeque<Item> = VecDeque::new();
    if deity {
        q.push_back(Item::U(Unit::Deity));
    }
    q.extend(
        feature_queue(d, view, &summarised, (k, w))
            .into_iter()
            .map(Item::P),
    );
    q.extend(
        detail_queue(d, view, &summarised, (k, w))
            .into_iter()
            .map(Item::P),
    );
    retitled(q, &content_title(spec))
}

/// The features in the summary arrangement, `summarised` as summaries and the rest in full.
fn summaries(
    env: &Env,
    spec: &BlockSpec,
    (k, w): (f32, f32),
    summarised: &HashSet<usize>,
) -> VecDeque<Item> {
    let q = feature_queue(env.d, feature_view(spec), summarised, (k, w))
        .into_iter()
        .map(Item::P)
        .collect();
    retitled(q, &content_title(spec))
}

/// Whether a features block in the summary arrangement prints full text where it fits
/// (`"summaries": "to-fit"`).
pub(crate) fn full_text_to_fit(spec: &BlockSpec) -> bool {
    spec.kind_id == "features"
        && spec.arrangement == "summary"
        && spec.opt_str("summaries") == Some("to-fit")
}

/// The features that have a summary shorter than their text.
pub(crate) fn summarisable(d: &SheetData, groups: Groups) -> Vec<usize> {
    (0..d.features.len())
        .filter(|&i| {
            let f = &d.features[i];
            groups.has(f.group) && !f.summary.is_empty() && f.summary != f.text
        })
        .collect()
}

/// The flow queue of a summary-arrangement features chain with `summarised` as summaries.
pub(crate) fn summary_queue(
    env: &Env,
    spec: &BlockSpec,
    (k, w): (f32, f32),
    summarised: &HashSet<usize>,
) -> VecDeque<Item> {
    let mut q = summaries(env, spec, (k, w), summarised);
    if let Some(t) = extra_title(spec) {
        q.push_front(Item::U(t));
    }
    q
}

/// The features with the block's own title in place of their first heading (a deity row may
/// come first); with no heading to replace, the title goes on top.
pub(crate) fn retitled(mut q: VecDeque<Item>, title: &Title) -> VecDeque<Item> {
    let Title::Text(t) = title else {
        return q;
    };
    let first = q.iter_mut().take(2).find_map(|i| match i {
        Item::P(Piece::Heading { title, .. }) => Some(title),
        _ => None,
    });
    match first {
        Some(h) => *h = t.clone(),
        None => q.push_front(Item::U(Unit::Title(t.clone()))),
    }
    q
}

/// Feature names joined with " · ", one unit per printed line.
fn name_lines(
    d: &SheetData,
    groups: Groups,
    (k, w): (f32, f32),
    title: Option<String>,
) -> VecDeque<Item> {
    let names: Vec<String> = d
        .features
        .iter()
        .filter(|f| groups.has(f.group))
        .map(FeatureData::shown_name)
        .collect();
    let mut q = VecDeque::from([Item::U(Unit::NamesHead(title))]);
    q.extend(name_line_units(names, k, w).into_iter().map(Item::U));
    let _ = wrap_lines;
    q
}

/// `names` joined with " · " in lines `w` wide at scale `k`, one unit per line.
pub(crate) fn name_line_units(names: Vec<String>, k: f32, w: f32) -> Vec<Unit> {
    let size = NAMES_SIZE * k;
    let mut out = Vec::new();
    let mut line = String::new();
    let mut count = 0;
    for name in names {
        let trial = if line.is_empty() {
            name.clone()
        } else {
            format!("{line} \u{b7} {name}")
        };
        if !line.is_empty() && crate::fonts::text_width(Style::Sans, &trial, size) > w {
            out.push(Unit::NameLine(std::mem::take(&mut line), count));
            count = 0;
            line = name;
        } else {
            line = trial;
        }
        count += 1;
    }
    if count > 0 {
        out.push(Unit::NameLine(line, count));
    }
    out
}

fn spell_queue(env: &Env, spec: &BlockSpec, title: &Title) -> VecDeque<Item> {
    let d = env.d;
    let by_level = spec.arrangement == "by-level";
    let mut q = VecDeque::new();
    if d.spellcasting.pooled.is_some() && !env.slots_placed && !by_level {
        q.push_back(Item::U(Unit::SpellPooled(Title::Default)));
    }
    if spec.arrangement == "basic" {
        q.extend((0..d.spellcasting.casters.len()).map(|i| Item::U(Unit::SpellBasic(i))));
        return q;
    }
    if by_level && !d.spellcasting.casters.is_empty() {
        let heading = match title {
            Title::Hidden => None,
            Title::Text(t) => Some(t.clone()),
            Title::Default => Some("Cantrips & spells".to_string()),
        };
        q.extend(heading.map(|t| Item::U(Unit::Title(t))));
    }
    let several = d.spellcasting.casters.len() > 1;
    for (i, c) in d.spellcasting.casters.iter().enumerate() {
        let n = i + 1;
        let rows = listed_rows(c, env.o.include_unprepared);
        if by_level {
            if several {
                q.push_back(Item::U(Unit::SpellCaster(n)));
            }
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
        let head = if i == 0 {
            title.clone()
        } else {
            Title::Default
        };
        q.push_back(Item::U(Unit::SpellHead(n, head)));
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
    if by_level && !d.spellcasting.casters.is_empty() {
        // The room under the names is ruled for spells to add (it squeezes to nothing).
        q.push_back(Item::F(Filler::Notes(None, false)));
    }
    q
}

/// Spells by level (Classic): per caster, each level's head with its slots, then the spells.
fn classic_spell_queue(env: &Env) -> VecDeque<Item> {
    let d = env.d;
    let mut q = VecDeque::new();
    for (i, c) in d.spellcasting.casters.iter().enumerate() {
        let n = i + 1;
        let rows = listed_rows(c, env.o.include_unprepared);
        let mut current = None;
        for (index, row) in rows {
            if current != Some(row.level) {
                q.push_back(Item::U(Unit::ClassicLevel {
                    caster: n,
                    level: row.level,
                    cont: false,
                }));
                current = Some(row.level);
            }
            q.push_back(Item::U(Unit::ClassicSpell {
                caster: n,
                index,
                level: row.level,
            }));
        }
    }
    q
}

/// Coins, then one row per item and blank rows (Classic).
fn classic_equipment_queue(d: &SheetData) -> VecDeque<Item> {
    let mut q = VecDeque::from([Item::U(Unit::ClassicCoins)]);
    q.extend((0..d.gear.items.len()).map(|i| Item::U(Unit::ClassicItem(i))));
    q.push_back(Item::F(Filler::EquipRows));
    q
}

/// Captioned personality boxes (Classic); a 2024 trinket gets one when it has text.
fn personality_boxes(d: &SheetData) -> VecDeque<Item> {
    let mut q: VecDeque<Item> = ["traits", "ideals", "bonds", "flaws"]
        .into_iter()
        .map(|k| Item::U(Unit::PersonalityBox(k)))
        .collect();
    if d.edition == Edition::Dnd2024 && has_text(&d.story.trinket) {
        q.push_back(Item::U(Unit::PersonalityBox("trinket")));
    }
    q
}

fn equipment_queue(env: &Env, spec: &BlockSpec, title: &Title) -> VecDeque<Item> {
    let d = env.d;
    if spec.arrangement == "classic" && spec.preview {
        return VecDeque::from([Item::U(Unit::SummaryEquipment(None))]);
    }
    let hint = format!(
        "{} lb carried",
        crate::layout::page_features::features_flow::trim_num(d.gear.weight)
    );
    let title = match title {
        Title::Default => "Equipment".to_string(),
        Title::Hidden => String::new(),
        Title::Text(t) => t.clone(),
    };
    let mut q = VecDeque::from([Item::P(Piece::EquipHead {
        title,
        hint: Some(hint),
    })]);
    q.extend((0..d.gear.items.len()).map(|i| Item::P(Piece::EquipRow(i))));
    q.push_back(Item::F(Filler::EquipRows));
    q
}

/// Each companion's stat block under its title (the creature's name, as 1.5's companion page
/// was titled), with its portrait, the granted companion first (#109); nothing without a stat
/// block (a portrait alone adds no page, character-sheet.md §5). A stat block is kept together:
/// one that does not fit the room left goes on to the next column, block or page.
fn companion_queue(env: &Env, spec: &BlockSpec) -> VecDeque<Item> {
    let d = env.d;
    let blocks: Vec<(usize, &crate::CompanionSheet)> = d.extras.stat_blocks().collect();
    let mut q = VecDeque::new();
    let title = match content_title(spec) {
        Title::Hidden => None,
        Title::Text(t) => Some(t),
        Title::Default => default_title(env, spec),
    };
    let many = blocks.len() > 1;
    // Several companions: a renamed block prints its title once, over them all.
    if let (true, Title::Text(t)) = (many, content_title(spec)) {
        q.push_back(Item::U(Unit::Title(t)));
    }
    for (n, (i, sheet)) in blocks.into_iter().enumerate() {
        let mut one = VecDeque::new();
        // One companion keeps 1.6.0's heading; several are each headed by their own creature.
        let heading = if many {
            Some(sheet.title())
        } else {
            title.clone()
        };
        if let Some(t) = heading {
            one.push_back(Item::U(Unit::Title(t)));
        }
        one.push_back(Item::U(Unit::CompanionScores(i)));
        if d.extras.companions[i].has_portrait {
            one.push_back(Item::U(Unit::CompanionPortrait(i)));
        }
        let (left, right) = crate::layout::page_companion::queues(sheet, i);
        one.extend(left.into_iter().chain(right).map(Item::P));
        if n > 0 {
            q.push_back(Item::F(Filler::Gap(COMPANION_GAP)));
        }
        q.push_back(Item::U(Unit::KeepTogether(one.len())));
        q.extend(one);
    }
    q
}

/// The default title of a Companion block holding several companions.
const COMPANIONS_TITLE: &str = "Companions";

/// Space between two companions' stat blocks, in points.
const COMPANION_GAP: f32 = 10.0;
