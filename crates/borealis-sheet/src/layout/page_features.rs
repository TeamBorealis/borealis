//! Features and gear drawers the block composer places: the feature queue (class groups,
//! species, feats, background, the "other features" write-in), the summaries that let a
//! features block fit (`choose_summaries`), the "Feature details" full text of summarised
//! features, the deity row, and the gear pieces (`features_gear`).

#[path = "features_flow.rs"]
pub(crate) mod features_flow;
#[path = "features_gear.rs"]
pub(crate) mod features_gear;
#[path = "features_tables.rs"]
pub(crate) mod features_tables;
#[path = "features_text.rs"]
pub(crate) mod features_text;
#[cfg(test)]
#[path = "summaries_tests.rs"]
mod summaries_tests;

use super::grid::{Align, Txt};
use super::page_story::story_regions;
use crate::fonts::Style;
use crate::model_ids as id;
use crate::model_types::{Edition, EditionFields, FeatureGroup, SheetData};
use features_flow::{feature_piece, height, Cx, Feat, Piece};
use std::collections::{HashSet, VecDeque};

/// Heading of the full-text blocks of summarised features.
const DETAILS_TITLE: &str = "Feature details";
/// Height of the deity row at the top of the 2024 start column.
pub(crate) const DEITY_H: f32 = 25.0;
/// Slack before a column counts as overfull.
const FIT_SLACK: f32 = 4.0;
/// Minimum blank lines of the "Other features" write-in area.
const OTHER_MIN_LINES: usize = 5;

/// Which features a features block shows (its `groups` option, GitHub #142).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Groups {
    /// Every feature, and the "other features" write-in area.
    #[default]
    All,
    /// Class and subclass features.
    Class,
    /// Species or race traits.
    Species,
    /// Feats.
    Feats,
    /// Background and other features, and the write-in area.
    Other,
}

impl Groups {
    /// The group an option value names (every feature for one this version does not know).
    pub fn parse(option: Option<&str>) -> Groups {
        match option {
            Some("class") => Groups::Class,
            Some("species") => Groups::Species,
            Some("feats") => Groups::Feats,
            Some("other") => Groups::Other,
            _ => Groups::All,
        }
    }

    /// Whether the block shows features of `g`.
    pub fn has(self, g: FeatureGroup) -> bool {
        use FeatureGroup as G;
        match self {
            Groups::All => true,
            Groups::Class => matches!(g, G::Class | G::Subclass),
            Groups::Species => g == G::Species,
            Groups::Feats => g == G::Feat,
            Groups::Other => matches!(g, G::Background | G::Other),
        }
    }

    /// The heading of the group's section (`None` for every feature).
    pub fn title(self, edition: Edition) -> Option<&'static str> {
        match self {
            Groups::All => None,
            Groups::Class => Some("Class features"),
            Groups::Species if edition == Edition::Dnd2014 => Some("Racial traits"),
            Groups::Species => Some("Species traits"),
            Groups::Feats => Some("Feats"),
            Groups::Other => Some("Background & other"),
        }
    }
}

/// The features a block shows and how far apart they stand.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct FeatureView {
    pub groups: Groups,
    pub tight: bool,
}

/// The class a class or subclass feature is listed under.
fn class_key(d: &SheetData, i: usize) -> Option<String> {
    let f = &d.features[i];
    let classes = &d.identity.classes;
    let by_name = |n: &str| {
        classes
            .iter()
            .find(|c| c.class == n)
            .map(|c| c.class.clone())
    };
    f.class
        .as_deref()
        .and_then(|n| {
            by_name(n).or_else(|| {
                classes
                    .iter()
                    .find(|c| c.subclass.as_deref() == Some(n))
                    .map(|c| c.class.clone())
            })
        })
        .or_else(|| classes.first().map(|c| c.class.clone()))
}

fn species_hint(d: &SheetData) -> Option<String> {
    match &d.edition_fields {
        EditionFields::Y2014(f) => Some(f.race.clone()),
        EditionFields::Y2024(f) => Some(f.species.clone()),
    }
    .filter(|s| !s.is_empty())
}

/// Feature `i` as pieces: its block, then the tables of its full text that fit width `w` (their
/// rows leave the text). `group` is the heading a continuation repeats.
pub(crate) fn feature_pieces(
    d: &SheetData,
    i: usize,
    summary: bool,
    (k, w): (f32, f32),
    (group, tight): (&str, bool),
) -> Vec<Piece> {
    let mut f = feature_piece(d, i, summary);
    f.tight = tight;
    f.group = group.to_string();
    if summary && f.summarised {
        return vec![Piece::Feature(f)];
    }
    let (text, tables) = features_tables::split_off_tables(&d.features[i], k, w);
    let after_table = |text: String| Feat {
        text,
        after_table: true,
        ..f.clone()
    };
    let mut out = Vec::with_capacity(1 + 2 * tables.len());
    for (mut t, after) in tables {
        t.group = group.to_string();
        out.push(Piece::Table(t));
        if !after.trim().is_empty() {
            out.push(Piece::Feature(after_table(after)));
        }
    }
    out.insert(0, Piece::Feature(Feat { text, ..f }));
    out
}

/// One entry of the feature queue's outline: a piece that never changes, or feature `i` under
/// the group heading a continuation repeats.
pub(crate) enum Entry {
    Fixed(Piece),
    Feature(usize, String),
}

/// The feature queue's outline in reading order: class groups, species, feats, background and
/// other, then the "other features" write-in area. Which features are summarised only changes
/// the pieces of each `Entry::Feature`. Only the features of `show` are listed.
pub(crate) fn feature_outline(d: &SheetData, show: Groups) -> Vec<Entry> {
    let mut q = Vec::new();
    let of = |g: &[FeatureGroup]| -> Vec<usize> {
        (0..d.features.len())
            .filter(|&i| g.contains(&d.features[i].group) && show.has(d.features[i].group))
            .collect()
    };
    let class_idx = of(&[FeatureGroup::Class, FeatureGroup::Subclass]);
    let classes = &d.identity.classes;
    let many = classes.len() > 1;
    if classes.is_empty() {
        if !class_idx.is_empty() {
            q.push(Entry::Fixed(Piece::Heading {
                title: "Class features".into(),
                hint: None,
            }));
            q.extend(
                class_idx
                    .iter()
                    .map(|&i| Entry::Feature(i, "Class features".to_string())),
            );
        }
    } else {
        for c in classes {
            let own: Vec<usize> = class_idx
                .iter()
                .copied()
                .filter(|&i| class_key(d, i).as_deref() == Some(c.class.as_str()))
                .collect();
            if own.is_empty() {
                continue;
            }
            let title = if many {
                format!("{} features", c.class)
            } else {
                "Class features".to_string()
            };
            q.push(Entry::Fixed(Piece::Heading {
                title: title.clone(),
                hint: Some(format!("{} {}", c.class, c.level)),
            }));
            q.extend(own.into_iter().map(|i| Entry::Feature(i, title.clone())));
        }
    }
    let groups: [(&str, &[FeatureGroup], Option<String>); 3] = [
        (
            Groups::Species.title(d.edition).unwrap_or_default(),
            &[FeatureGroup::Species],
            species_hint(d),
        ),
        ("Feats", &[FeatureGroup::Feat], None),
        (
            "Background & other",
            &[FeatureGroup::Background, FeatureGroup::Other],
            None,
        ),
    ];
    for (title, g, hint) in groups {
        let idx = of(g);
        if idx.is_empty() {
            continue;
        }
        q.push(Entry::Fixed(Piece::Heading {
            title: title.into(),
            hint,
        }));
        q.extend(
            idx.into_iter()
                .map(|i| Entry::Feature(i, title.to_string())),
        );
    }
    if !show.has(FeatureGroup::Other) {
        return q;
    }
    let title = if d.edition == Edition::Dnd2014 {
        "Additional features"
    } else {
        "Other features"
    };
    q.push(Entry::Fixed(story_regions::region(
        d,
        "story.additional_features",
        title,
        OTHER_MIN_LINES,
        true,
    )));
    q
}

/// The feature queue in reading order (see [`feature_outline`]). `summary` lists the features
/// shown as a summary; `kw` is the scale and column width (for the tables of feature text).
pub(crate) fn feature_queue(
    d: &SheetData,
    view: FeatureView,
    summary: &HashSet<usize>,
    kw: (f32, f32),
) -> VecDeque<Piece> {
    feature_outline(d, view.groups)
        .into_iter()
        .flat_map(|e| match e {
            Entry::Fixed(p) => vec![p],
            Entry::Feature(i, group) => {
                feature_pieces(d, i, summary.contains(&i), kw, (&group, view.tight))
            }
        })
        .collect()
}

/// Heights of the feature queue's pieces, measured once: a fixed piece's, and each feature's
/// pieces both in full and as a summary.
enum EntryHeights {
    Fixed(f32),
    Feature {
        i: usize,
        full: Vec<f32>,
        short: Vec<f32>,
    },
}

/// The pieces' heights of the outline at scale `k` and width `w`.
fn outline_heights(d: &SheetData, view: FeatureView, k: f32, w: f32) -> Vec<EntryHeights> {
    let measure = |pieces: Vec<Piece>| pieces.iter().map(|p| height(p, k, w)).collect();
    feature_outline(d, view.groups)
        .into_iter()
        .map(|e| match e {
            Entry::Fixed(p) => EntryHeights::Fixed(height(&p, k, w)),
            Entry::Feature(i, group) => EntryHeights::Feature {
                i,
                full: measure(feature_pieces(d, i, false, (k, w), (&group, view.tight))),
                short: measure(feature_pieces(d, i, true, (k, w), (&group, view.tight))),
            },
        })
        .collect()
}

/// [`queue_height`] of `feature_queue(d, chosen, ..)` from the measured heights: the same
/// heights summed in the same order, so the total is bit for bit the same.
fn chosen_height(heights: &[EntryHeights], chosen: &HashSet<usize>) -> f32 {
    heights
        .iter()
        .flat_map(|e| match e {
            EntryHeights::Fixed(h) => std::slice::from_ref(h),
            EntryHeights::Feature { i, full, short } => {
                if chosen.contains(i) {
                    short.as_slice()
                } else {
                    full.as_slice()
                }
            }
        })
        .copied()
        .sum()
}

/// Features to show as a summary so the start column fits on one page: longest savings first.
/// Every piece is measured once (B-156); each round only adds up the cached heights.
pub(crate) fn choose_summaries(
    d: &SheetData,
    view: FeatureView,
    (k, w): (f32, f32),
    col_h: f32,
) -> HashSet<usize> {
    let heights = outline_heights(d, view, k, w);
    // What summarising each feature saves (`None`: it has no shorter summary).
    let savings: Vec<Option<f32>> = d
        .features
        .iter()
        .enumerate()
        .map(|(i, f)| {
            let shown = view.groups.has(f.group);
            (shown && f.summary != f.text && !f.summary.is_empty()).then(|| {
                let full = height(&Piece::Feature(feature_piece(d, i, false)), k, w);
                let short = height(&Piece::Feature(feature_piece(d, i, true)), k, w);
                full - short
            })
        })
        .collect();
    let mut chosen = HashSet::new();
    loop {
        if chosen_height(&heights, &chosen) <= col_h - FIT_SLACK {
            return chosen;
        }
        let best = savings
            .iter()
            .enumerate()
            .filter(|(i, _)| !chosen.contains(i))
            .filter_map(|(i, s)| s.map(|s| (i, s)))
            .filter(|(_, saving)| *saving > 0.5)
            .max_by(|a, b| a.1.total_cmp(&b.1));
        match best {
            Some((i, _)) => {
                chosen.insert(i);
            }
            None => return chosen,
        }
    }
}

pub(crate) fn detail_queue(
    d: &SheetData,
    view: FeatureView,
    summarised: &HashSet<usize>,
    kw: (f32, f32),
) -> VecDeque<Piece> {
    let mut idx: Vec<usize> = summarised.iter().copied().collect();
    idx.sort_unstable();
    let mut q = VecDeque::new();
    if idx.is_empty() {
        return q;
    }
    q.push_back(Piece::Heading {
        title: DETAILS_TITLE.into(),
        hint: None,
    });
    q.extend(idx.into_iter().flat_map(|i| {
        let mut pieces = feature_pieces(d, i, false, kw, (DETAILS_TITLE, view.tight));
        if let Some(Piece::Feature(f)) = pieces.first_mut() {
            f.detail = true;
            f.pips = 0;
        }
        pieces
    }));
    q
}

pub(crate) fn deity_row(cx: &mut Cx, (x, y, w): (f32, f32, f32)) {
    let k = cx.c.k;
    cx.c.label(x + 1.0, y + 5.0, Align::Start, "DEITY");
    let t = Txt::new(8.0 * k, Style::Sans, cx.c.pal.ink);
    let fid = cx.ids.make(id::CHAR_DEITY, cx.ordinal);
    let value = cx.d.identity.deity.clone();
    cx.c.tinted_field(
        &fid,
        "Deity",
        (x, y + 7.0, w.min(170.0), 13.0 * k),
        y + 7.0 + 10.0 * k,
        &value,
        &t,
    );
}
