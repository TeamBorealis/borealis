//! The ladder of a summary-arrangement feature list with `"summaries": "to-fit"` (Compact):
//! at its fitted size each feature takes its full text where the chain still fits; when not
//! even the summaries fit at the smallest size, features print by name only, from the last one
//! up, with their names sharing lines under their group.

use super::content;
use super::items::Item;
use super::page::chain_fits_noted;
use super::plan::BlockSpec;
use super::Env;
use crate::layout::page_features::Groups;
use crate::model_types::SheetData;
use crate::sheet_layout::RectPt;
use std::collections::{HashSet, VecDeque};

/// A summary-arrangement features chain at its fitted scale `k`: each feature in reading order
/// prints its full text instead of its summary when the chain still fits (real pours, so the
/// text never shrinks for it). `None` when no feature gains its full text.
pub(crate) fn full_text_where_it_fits(
    env: &Env,
    first: &BlockSpec,
    (k, w): (f32, f32),
    (rects, notes): (&[(RectPt, usize)], &[bool]),
) -> Option<VecDeque<Item>> {
    let groups = content::feature_view(first).groups;
    let mut summarised: HashSet<usize> = (0..env.d.features.len()).collect();
    let mut best = None;
    for i in content::summarisable(env.d, groups) {
        summarised.remove(&i);
        let trial = content::summary_queue(env, first, (k, w), &summarised);
        if chain_fits_noted(env, &trial, rects, notes, k) {
            best = Some(trial);
        } else {
            summarised.insert(i);
        }
    }
    best
}

/// A summary-arrangement features chain whose summaries do not fit even at its smallest size
/// `k`: the last step of the ladder prints features by name only. Every feature starts named;
/// in reading order each gets its summary back while the chain still fits. `None` when even
/// the names do not fit.
pub(crate) fn names_where_they_fit(
    env: &Env,
    first: &BlockSpec,
    (k, w): (f32, f32),
    (rects, notes): (&[(RectPt, usize)], &[bool]),
) -> Option<VecDeque<Item>> {
    let order = nameable(env.d, content::feature_view(first).groups);
    let mut named: HashSet<usize> = order.iter().copied().collect();
    let mut best = named_queue(env, first, (k, w), &named);
    if !chain_fits_noted(env, &best, rects, notes, k) {
        return None;
    }
    for &i in order.iter().rev() {
        named.remove(&i);
        let trial = named_queue(env, first, (k, w), &named);
        if chain_fits_noted(env, &trial, rects, notes, k) {
            best = trial;
        } else {
            named.insert(i);
        }
    }
    Some(best)
}

/// The last step of the summary arrangement's "to-fit" ladder (full text, summary, name): the
/// features in `named` print by name only, joined in lines under their group after the group's
/// other features; the rest print as summaries.
pub(crate) fn named_queue(
    env: &Env,
    spec: &BlockSpec,
    (k, w): (f32, f32),
    named: &HashSet<usize>,
) -> VecDeque<Item> {
    use crate::layout::page_features::{feature_outline, feature_pieces, Entry};
    let d = env.d;
    let view = content::feature_view(spec);
    let mut q: VecDeque<Item> = VecDeque::new();
    let mut names: Vec<String> = Vec::new();
    let flush = |q: &mut VecDeque<Item>, names: &mut Vec<String>| {
        q.extend(
            content::name_line_units(std::mem::take(names), k, w)
                .into_iter()
                .map(Item::U),
        );
    };
    for e in feature_outline(d, view.groups) {
        match e {
            Entry::Fixed(p) => {
                flush(&mut q, &mut names);
                q.push_back(Item::P(p));
            }
            Entry::Feature(i, _) if named.contains(&i) => names.push(d.features[i].shown_name()),
            Entry::Feature(i, group) => q.extend(
                feature_pieces(d, i, true, (k, w), (&group, view.tight))
                    .into_iter()
                    .map(Item::P),
            ),
        }
    }
    flush(&mut q, &mut names);
    let mut q = content::retitled(q, &content::content_title(spec));
    if let Some(t) = content::extra_title(spec) {
        q.push_front(Item::U(t));
    }
    q
}

/// The features that print by name only, last first: the order the ladder takes summaries away.
pub(crate) fn nameable(d: &SheetData, groups: Groups) -> Vec<usize> {
    use crate::layout::page_features::{feature_outline, Entry};
    let mut out: Vec<usize> = feature_outline(d, groups)
        .into_iter()
        .filter_map(|e| match e {
            Entry::Feature(i, _) => Some(i),
            Entry::Fixed(_) => None,
        })
        .collect();
    out.reverse();
    out
}
