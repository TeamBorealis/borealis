//! Swap on drop (spec §11.2, S9 amended by S11): two blocks exchange their rectangles exactly and
//! each adapts to its new one by measuring every candidate arrangement there; nothing else moves.
//! Also the keyboard's neighbour choice for Alt+arrow (§11.2.7).

use super::{compose, measure, BlockReport, ComposeOptions};
use crate::model_types::SheetData;
use crate::sheet_layout::{Block, Layout, LayoutStyle, GRID_ROWS, TEXT_FLOOR_PT};
use std::cmp::Reverse;

/// Why a swap could not be computed (the editor only asks for blocks it shows, so these are
/// caller errors; a swap of two real blocks always succeeds, S11).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SwapError {
    #[error("the layout has no page {0}")]
    NoPage(usize),
    #[error("page {page} has no block {id:?}")]
    NoBlock { page: usize, id: String },
    #[error("a block cannot swap with itself")]
    SameBlock,
}

/// What became of one of the two swapped blocks.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SwapBlock {
    pub block_id: String,
    /// The block's name as the editor shows it ("Weapons & damage cantrips").
    pub name: String,
    /// Its new rectangle in cells: `(x, y, w, h)`.
    pub cells: (i64, i64, i64, i64),
    /// The arrangement it takes there.
    pub arrangement: String,
    /// Picker name of that arrangement.
    pub arrangement_name: String,
    /// The arrangement differs from the one it had.
    pub arrangement_changed: bool,
    /// Text size it prints at there, in points.
    pub fitted_size: f32,
    /// Entries that continue in a later block or on a continuation page.
    pub overflow: usize,
    pub continues_on: Option<usize>,
    pub printed_whole_on: Option<usize>,
    /// What changed, for the ghost and the toast: "→ 3 columns, text 7.2 pt", "fits".
    pub detail: String,
    /// The ghost's label: "Skills: → 3 columns, text 7.2 pt".
    pub badge: String,
}

/// The result of dropping block `a` on block `b`.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SwapOutcome {
    /// The layout after the swap (one undo step restores the old one).
    pub layout: Layout,
    /// Block `a`, then block `b`.
    pub blocks: [SwapBlock; 2],
    /// "Swapped Weapons & damage cantrips (→ name, hit, damage, fits) and Skills (→ 3 columns,
    /// text 7.2 pt)." (also announced, §15).
    pub toast: String,
}

/// An arrow direction (Alt+arrow, §11.2.7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Direction {
    Left,
    Right,
    Up,
    Down,
}

/// How one candidate arrangement fares in the new rectangle, ordered best first (§11.2.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Score {
    /// Some content continues or the whole block moves.
    overflowing: bool,
    overflow: usize,
    /// Larger text first (tenths of a point).
    text: Reverse<i64>,
    /// How far the comfortable size is from fitting the rectangle (thousandths of the
    /// comfortable width plus height short; 0 = it fits). When content continues, the comfortable
    /// height is the rows this character's content needs in that arrangement (§6: the size at
    /// which it shows everything), so of two that both continue, the one nearer to fitting wins.
    short: u32,
    /// Not the block's current arrangement.
    other: bool,
    /// Catalogue order.
    order: usize,
}

fn find(layout: &Layout, page: usize, id: &str) -> Result<usize, SwapError> {
    let p = layout.pages.get(page).ok_or(SwapError::NoPage(page))?;
    p.blocks
        .iter()
        .position(|b| b.id == id)
        .ok_or_else(|| SwapError::NoBlock {
            page,
            id: id.to_string(),
        })
}

/// The arrangements a block may take after a swap: the layout's family (Classic arrangements in a
/// Classic-style layout, the others elsewhere), or all of them when it has none in the family.
fn candidates(layout: &Layout, block: &Block) -> Vec<(usize, &'static str)> {
    let Some(kind) = block.catalogue_kind() else {
        return Vec::new();
    };
    let classic = layout.style == LayoutStyle::Classic;
    let all: Vec<(usize, &'static str)> = kind
        .arrangements
        .iter()
        .enumerate()
        .map(|(i, a)| (i, a.id))
        .collect();
    let family: Vec<(usize, &'static str)> = kind
        .arrangements
        .iter()
        .enumerate()
        .filter(|(_, a)| a.is_classic() == classic)
        .map(|(i, a)| (i, a.id))
        .collect();
    if family.is_empty() {
        all
    } else {
        family
    }
}

fn report<'r>(reports: &'r [BlockReport], id: &str) -> Option<&'r BlockReport> {
    reports.iter().find(|r| r.block_id == id)
}

/// The base text size of a block (its own, else the layout's).
fn base_size(layout: &Layout, block: &Block) -> f32 {
    block
        .fit
        .as_ref()
        .and_then(|f| f.base)
        .unwrap_or(layout.text.base)
        .max(TEXT_FLOOR_PT)
}

/// Pick the best arrangement of block `at` in `layout` (already swapped) by laying out each
/// candidate once (one pass: page numbers do not matter here).
fn choose(
    d: &SheetData,
    layout: &Layout,
    o: &ComposeOptions,
    at: (usize, usize),
    current: &str,
) -> Option<String> {
    let block = &layout.pages[at.0].blocks[at.1];
    let kind = block.catalogue_kind()?;
    let list = candidates(layout, block);
    if list.len() < 2 {
        return list.first().map(|(_, id)| (*id).to_string());
    }
    let mut best: Option<(Score, &'static str)> = None;
    for (order, id) in list {
        let mut trial = layout.clone();
        trial.pages[at.0].blocks[at.1].arrangement = Some(id.to_string());
        let reports = measure(d, &trial, o);
        let r = report(&reports, &block.id);
        let arr = kind.arrangement(id)?;
        let overflowing = r.is_some_and(spills);
        let comfortable_h = if overflowing {
            i64::from(arr.h).max(needed_rows(d, &trial, o, at))
        } else {
            i64::from(arr.h)
        };
        let score = Score {
            overflowing,
            overflow: r.map_or(0, |r| r.overflow),
            text: Reverse(r.map_or(0, |r| (r.fitted_size * 10.0).round() as i64)),
            short: shortfall((i64::from(arr.w), comfortable_h), (block.w, block.h)),
            other: id != current,
            order,
        };
        if best.as_ref().is_none_or(|(s, _)| score < *s) {
            best = Some((score, id));
        }
    }
    best.map(|(_, id)| id.to_string())
}

/// Some of the block's content continues, or the whole block moves to the continuation page.
fn spills(r: &BlockReport) -> bool {
    r.overflow > 0 || r.printed_whole_on.is_some()
}

/// The rows block `at` of `layout` needs, at its width and in its arrangement, to show all of its
/// content: the block measured alone on its page (so nothing beside or below it is in the way) at
/// growing heights. More than a page ([`GRID_ROWS`] + 1) when even a whole page is too short.
fn needed_rows(d: &SheetData, layout: &Layout, o: &ComposeOptions, at: (usize, usize)) -> i64 {
    let page_rows = i64::from(GRID_ROWS);
    let mut alone = layout.clone();
    let mut page = alone.pages.swap_remove(at.0);
    let mut block = page.blocks.swap_remove(at.1);
    block.y = 0;
    page.order = None;
    alone.pages = vec![page];
    let fits = |h: i64| {
        let mut trial = alone.clone();
        let mut b = block.clone();
        b.h = h;
        trial.pages[0].blocks = vec![b];
        !measure(d, &trial, o)
            .iter()
            .find(|r| r.block_id == block.id)
            .is_some_and(spills)
    };
    // `lo` never fits, `hi` always does; the block's own height is the least it can need.
    let (mut lo, mut hi) = (block.h - 1, page_rows);
    if !fits(hi) {
        return page_rows + 1;
    }
    while hi - lo > 1 {
        let mid = (lo + hi) / 2;
        if fits(mid) {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    hi
}

/// How far a comfortable size `(cw, ch)` is from fitting `(w, h)` cells, in thousandths: the
/// missing share of its width plus that of its height (0 when it fits). Of two arrangements whose
/// comfortable size does not fit, the nearer one wins (a 6 x 10 grid in 8 x 9 cells is nearer
/// than a 12 x 5 row).
fn shortfall((cw, ch): (i64, i64), (w, h): (i64, i64)) -> u32 {
    let part = |want: i64, have: i64| {
        if want <= have || want <= 0 {
            0
        } else {
            ((want - have) * 1000 / want) as u32
        }
    };
    part(cw, w) + part(ch, h)
}

/// Lower-case the first letter of a picker name for running text ("Name, hit, damage" reads
/// "name, hit, damage"), unless the name starts with an acronym.
fn running(name: &str) -> String {
    let mut chars = name.chars();
    match (chars.next(), chars.next()) {
        (Some(a), Some(b)) if a.is_uppercase() && !b.is_uppercase() => a
            .to_lowercase()
            .chain(std::iter::once(b))
            .chain(chars)
            .collect(),
        _ => name.to_string(),
    }
}

/// The size with one decimal and no trailing `.0` ("7.2", "7").
fn pt(size: f32) -> String {
    let s = format!("{size:.1}");
    s.strip_suffix(".0").map_or(s.clone(), str::to_string)
}

fn describe(
    layout: &Layout,
    block: &Block,
    before: &str,
    r: Option<&BlockReport>,
    name: String,
) -> SwapBlock {
    let kind = block.catalogue_kind();
    let arrangement = block
        .effective_arrangement()
        .unwrap_or_default()
        .to_string();
    let arrangement_name = kind
        .and_then(|k| k.arrangement(&arrangement))
        .map_or_else(String::new, |a| a.name.to_string());
    let changed = arrangement != before;
    let fitted = r.map_or(base_size(layout, block), |r| r.fitted_size);
    let (overflow, continues_on, whole) = r.map_or((0, None, None), |r| {
        (r.overflow, r.continues_on, r.printed_whole_on)
    });
    let state = if let Some(p) = whole {
        format!("printed in full on page {p}")
    } else if overflow > 0 {
        match continues_on {
            Some(p) => format!("+{overflow} continue on page {p}"),
            None => format!("+{overflow} continue on an extra page"),
        }
    } else if fitted < base_size(layout, block) - 0.05 {
        format!("text {} pt", pt(fitted))
    } else {
        "fits".to_string()
    };
    let detail = if changed {
        format!("\u{2192} {}, {state}", running(&arrangement_name))
    } else {
        state
    };
    SwapBlock {
        block_id: block.id.clone(),
        badge: format!("{name}: {detail}"),
        name,
        cells: (block.x, block.y, block.w, block.h),
        arrangement,
        arrangement_name,
        arrangement_changed: changed,
        fitted_size: fitted,
        overflow,
        continues_on,
        printed_whole_on: whole,
        detail,
    }
}

/// Swap blocks `a` and `b` of designed page `page` (an index into `layout.pages`): their
/// rectangles are exchanged exactly, then each takes the arrangement that measures best in its
/// new rectangle (§11.2.3: the layout's family; content all fits, or a whole block stays; fewest
/// entries continuing; largest text; comfortable size fits; current; catalogue order).
pub(crate) fn adapt_swap(
    d: &SheetData,
    layout: &Layout,
    o: &ComposeOptions,
    (page, a, b): (usize, &str, &str),
) -> Result<SwapOutcome, SwapError> {
    if a == b {
        return Err(SwapError::SameBlock);
    }
    let (ia, ib) = (find(layout, page, a)?, find(layout, page, b)?);
    let mut next = layout.clone();
    let blocks = &mut next.pages[page].blocks;
    let (ra, rb) = (
        (blocks[ia].x, blocks[ia].y, blocks[ia].w, blocks[ia].h),
        (blocks[ib].x, blocks[ib].y, blocks[ib].w, blocks[ib].h),
    );
    (blocks[ia].x, blocks[ia].y, blocks[ia].w, blocks[ia].h) = rb;
    (blocks[ib].x, blocks[ib].y, blocks[ib].w, blocks[ib].h) = ra;
    let before: Vec<String> = [ia, ib]
        .iter()
        .map(|&i| {
            layout.pages[page].blocks[i]
                .effective_arrangement()
                .unwrap_or_default()
                .to_string()
        })
        .collect();
    for (i, current) in [ia, ib].into_iter().zip(&before) {
        if let Some(best) = choose(d, &next, o, (page, i), current) {
            let block = &mut next.pages[page].blocks[i];
            // A block left on its default keeps the key absent, so the file stays as it was.
            if block.effective_arrangement() != Some(best.as_str()) {
                block.arrangement = Some(best);
            }
        }
    }
    let reports = compose(d, &next, o).blocks;
    let describe_at = |i: usize, before: &str| {
        let block = &next.pages[page].blocks[i];
        let r = report(&reports, &block.id);
        let name = r.map_or_else(
            || {
                block
                    .catalogue_kind()
                    .map_or_else(|| block.kind.clone(), |k| k.name.to_string())
            },
            |r| r.name.clone(),
        );
        describe(&next, block, before, r, name)
    };
    let sa = describe_at(ia, &before[0]);
    let sb = describe_at(ib, &before[1]);
    let toast = format!(
        "Swapped {} ({}) and {} ({}).",
        sa.name, sa.detail, sb.name, sb.detail
    );
    Ok(SwapOutcome {
        blocks: [sa, sb],
        toast,
        layout: next,
    })
}

/// The arrangement block `id` of designed page `page` would fit better in its rectangle, by the
/// swap's own measure (§11.2.3), or `None` when it is not below its comfortable size or its
/// current arrangement is the best there. The editor marks it
/// "fits better" in the arrangement menu (§11.2.8), so the menu and a swap always agree.
pub(crate) fn better_arrangement(
    d: &SheetData,
    layout: &Layout,
    o: &ComposeOptions,
    (page, id): (usize, &str),
) -> Result<Option<String>, SwapError> {
    let i = find(layout, page, id)?;
    let block = &layout.pages[page].blocks[i];
    let current = block.effective_arrangement().unwrap_or_default();
    // Only a block below its comfortable size gets a suggestion (§11.2.8): one whose content
    // continues, moves whole or prints smaller than its base size.
    let reports = measure(d, layout, o);
    let below = report(&reports, id)
        .is_some_and(|r| spills(r) || r.fitted_size < base_size(layout, block) - 0.05);
    if !below {
        return Ok(None);
    }
    Ok(choose(d, layout, o, (page, i), current).filter(|best| best != current))
}

/// The block Alt+arrow swaps with: candidates lie fully beyond the block's edge in `direction`
/// and overlap it on the other axis; the nearest gap wins, then the largest overlap, then reading
/// order. `None` when nothing lies that way (or the page or block is unknown).
#[must_use]
pub fn nearest_neighbour(
    layout: &Layout,
    page: usize,
    block: &str,
    direction: Direction,
) -> Option<String> {
    let p = layout.pages.get(page)?;
    let me = p.blocks.iter().find(|b| b.id == block)?;
    let overlap = |a0: i64, a1: i64, b0: i64, b1: i64| a1.min(b1) - a0.max(b0);
    p.blocks
        .iter()
        .filter(|c| c.id != me.id)
        .filter_map(|c| {
            let (gap, shared) = match direction {
                Direction::Right => (
                    c.x - (me.x + me.w),
                    overlap(me.y, me.y + me.h, c.y, c.y + c.h),
                ),
                Direction::Left => (
                    me.x - (c.x + c.w),
                    overlap(me.y, me.y + me.h, c.y, c.y + c.h),
                ),
                Direction::Down => (
                    c.y - (me.y + me.h),
                    overlap(me.x, me.x + me.w, c.x, c.x + c.w),
                ),
                Direction::Up => (
                    me.y - (c.y + c.h),
                    overlap(me.x, me.x + me.w, c.x, c.x + c.w),
                ),
            };
            (gap >= 0 && shared > 0).then_some(((gap, Reverse(shared), c.y, c.x), c))
        })
        .min_by(|a, b| a.0.cmp(&b.0))
        .map(|(_, c)| c.id.clone())
}
