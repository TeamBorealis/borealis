//! Flexible edges (block option `"flex": true`): on a page whose blocks are flexible, the edge
//! between blocks above and blocks below moves, per character, so each block gets the rows its
//! content needs. The Compact (one page) preset uses it: a non-caster's spell column gives its
//! rows to the equipment, a long feature list takes the rows a short attack table leaves.
//!
//! An edge moves only when every block on both sides is flexible and the blocks above and the
//! blocks below cover exactly the same columns (a straight cut across them). Rows move whole,
//! so the page keeps its grid. The search finds the largest text size at which every flexible
//! block fits; each block then keeps its designed height unless a neighbour needs its rows,
//! and runs its own fit in its new rectangle. When nothing fits even at the smallest size, the
//! feature lists count with names only (the last step of their ladder); a block that still
//! cannot fit keeps its designed rows and continues as before.

use super::content;
use super::page::{chain_fits, chain_fits_noted, content_rect, k_of, member_notes, units_fit};
use super::plan::{BlockSpec, Plan};
use super::{fit, Env};
use crate::sheet_layout::{BlockFit, GridGeometry, RectPt, BLOCK_FLOOR, GRID_ROWS};
use std::collections::HashSet;

/// Rows a write-in block (notes) keeps when its neighbours need room: its heading and two lines.
const FILL_NEED: u32 = 4;

/// The block option that makes a block's top and bottom edges flexible.
pub(crate) const FLEX: &str = "flex";

/// One edge: the bottom of the blocks `above`, the top of the blocks `below` (block indices on
/// the page), at designed row `row`.
#[derive(Debug, Clone)]
struct Edge {
    row: u32,
    above: Vec<usize>,
    below: Vec<usize>,
}

/// Where a block's top or bottom is: a moving edge or a fixed row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum End {
    Edge(usize),
    Fixed(u32),
}

/// A flexible block: its page index and its two ends.
#[derive(Debug, Clone, Copy)]
struct Member {
    block: usize,
    top: End,
    bottom: End,
}

/// Move the flexible edges of every page of `plan` for this character.
pub(crate) fn apply(env: &Env, plan: &mut Plan) {
    for p in 0..plan.pages.len() {
        let solved = solve_page(env, plan, p);
        let Some((members, rows)) = solved else {
            continue;
        };
        for m in members {
            let top = row_of(m.top, &rows);
            let bottom = row_of(m.bottom, &rows);
            let b = &mut plan.pages[p].blocks[m.block];
            b.cells.1 = top;
            b.cells.3 = bottom - top;
            b.rect = env
                .geo
                .cell_rect(b.cells.0, b.cells.1, b.cells.2, b.cells.3);
        }
    }
}

fn row_of(end: End, rows: &[u32]) -> u32 {
    match end {
        End::Edge(e) => rows[e],
        End::Fixed(r) => r,
    }
}

fn is_flex(b: &BlockSpec) -> bool {
    b.opt_bool(FLEX) == Some(true) && b.kind.is_some() && !b.preview
}

/// Whether a block can move: a whole or fill block, a flow block alone in its chain, or a member
/// of a chain of feature lists (they take the rows the others leave, see [`is_sink`]).
fn measurable(plan: &Plan, b: &BlockSpec) -> bool {
    match b.chain {
        Some(ci) => {
            let members = &plan.chains[ci].members;
            members.len() == 1
                || members
                    .iter()
                    .all(|&(p, i)| is_sink(&plan.pages[p].blocks[i]))
        }
        None => true,
    }
}

/// A feature list in the summary arrangement that fits its text to the room
/// (`"summaries": "to-fit"`): it has no fixed need, it takes the rows the other blocks leave
/// and prints as much as they hold (full text, summaries, names).
fn is_sink(b: &BlockSpec) -> bool {
    content::full_text_to_fit(b)
}

/// The edges of a page that can move: straight cuts with flexible, measurable blocks on both
/// sides.
fn edges(plan: &Plan, blocks: &[BlockSpec]) -> Vec<Edge> {
    let flexible = |i: usize| is_flex(&blocks[i]) && measurable(plan, &blocks[i]);
    let mut rows: Vec<u32> = blocks.iter().map(|b| b.cells.1).collect();
    rows.sort_unstable();
    rows.dedup();
    let mut out = Vec::new();
    for row in rows {
        let above: Vec<usize> = (0..blocks.len())
            .filter(|&i| blocks[i].cells.1 + blocks[i].cells.3 == row)
            .collect();
        let below: Vec<usize> = (0..blocks.len())
            .filter(|&i| blocks[i].cells.1 == row)
            .collect();
        for (a, b) in cuts(blocks, &above, &below) {
            if a.iter().chain(&b).all(|&i| flexible(i)) {
                out.push(Edge {
                    row,
                    above: a,
                    below: b,
                });
            }
        }
    }
    out
}

/// Columns `[from, to)` of a block.
fn span(b: &BlockSpec) -> (u32, u32) {
    (b.cells.0, b.cells.0 + b.cells.2)
}

/// The straight cuts at one row: groups of blocks above and below that overlap each other and
/// cover exactly the same columns, with no gap.
fn cuts(blocks: &[BlockSpec], above: &[usize], below: &[usize]) -> Vec<(Vec<usize>, Vec<usize>)> {
    let overlaps = |a: usize, b: usize| {
        let (sa, ea) = span(&blocks[a]);
        let (sb, eb) = span(&blocks[b]);
        sa < eb && sb < ea
    };
    let mut used_a: HashSet<usize> = HashSet::new();
    let mut out = Vec::new();
    for &start in above {
        if used_a.contains(&start) {
            continue;
        }
        // Grow the group until no block on either side overlaps it from outside.
        let (mut ga, mut gb) = (vec![start], Vec::<usize>::new());
        loop {
            let more_b: Vec<usize> = below
                .iter()
                .copied()
                .filter(|b| !gb.contains(b) && ga.iter().any(|&a| overlaps(a, *b)))
                .collect();
            let more_a: Vec<usize> = above
                .iter()
                .copied()
                .filter(|a| !ga.contains(a) && gb.iter().chain(&more_b).any(|&b| overlaps(*a, b)))
                .collect();
            if more_a.is_empty() && more_b.is_empty() {
                break;
            }
            ga.extend(more_a);
            gb.extend(more_b);
        }
        used_a.extend(ga.iter().copied());
        if !gb.is_empty()
            && covers(blocks, &ga) == covers(blocks, &gb)
            && covers(blocks, &ga).is_some()
        {
            ga.sort_unstable();
            gb.sort_unstable();
            out.push((ga, gb));
        }
    }
    out
}

/// The columns a group covers without a gap, `None` when it has one.
fn covers(blocks: &[BlockSpec], group: &[usize]) -> Option<(u32, u32)> {
    let mut spans: Vec<(u32, u32)> = group.iter().map(|&i| span(&blocks[i])).collect();
    spans.sort_unstable();
    let mut end = spans.first()?.0;
    let start = end;
    for (s, e) in spans {
        if s != end {
            return None;
        }
        end = e;
    }
    Some((start, end))
}

/// The members of a page and the solved row of every edge; `None` when nothing moves.
fn solve_page(env: &Env, plan: &Plan, p: usize) -> Option<(Vec<Member>, Vec<u32>)> {
    let blocks = &plan.pages[p].blocks;
    let edges = edges(plan, blocks);
    if edges.is_empty() {
        return None;
    }
    let end_of = |i: usize, bottom: bool| {
        edges
            .iter()
            .position(|e| if bottom { &e.above } else { &e.below }.contains(&i))
            .map_or_else(
                || {
                    let c = blocks[i].cells;
                    End::Fixed(if bottom { c.1 + c.3 } else { c.1 })
                },
                End::Edge,
            )
    };
    let members: Vec<Member> = (0..blocks.len())
        .map(|i| Member {
            block: i,
            top: end_of(i, false),
            bottom: end_of(i, true),
        })
        .filter(|m| matches!(m.top, End::Edge(_)) || matches!(m.bottom, End::Edge(_)))
        .collect();
    let designed: Vec<u32> = edges.iter().map(|e| e.row).collect();
    let (base, min) = members.iter().fold((0.0_f32, f32::MAX), |(b, m), x| {
        let s = &blocks[x.block];
        (b.max(s.base), m.min(s.min))
    });
    let mut sinks: Vec<usize> = members
        .iter()
        .filter(|m| is_sink(&blocks[m.block]))
        .filter_map(|m| blocks[m.block].chain)
        .collect();
    sinks.sort_unstable();
    sinks.dedup();
    let needs_at = |size: f32| -> Vec<u32> {
        members
            .iter()
            .map(|m| {
                let b = &blocks[m.block];
                if is_sink(b) {
                    return BLOCK_FLOOR;
                }
                need(env, b, size.clamp(b.min, b.base)).unwrap_or(u32::MAX)
            })
            .collect()
    };
    // A feature list that cannot print its summaries in its designed rows takes every row the
    // others do not need; otherwise every edge stays as close to its design as it can.
    let pressed = sinks
        .iter()
        .any(|&ci| !sink_fits(env, (plan, p), (&members, None), ci, plan_base(plan, ci)));
    let pull = if pressed {
        pulls(&members, blocks, edges.len())
    } else {
        vec![Pull::Designed; edges.len()]
    };
    let try_at = |size: f32| {
        place(&members, &edges, &designed, &needs_at(size), &pull).filter(|rows| {
            sinks
                .iter()
                .all(|&ci| sink_fits(env, (plan, p), (&members, Some(rows)), ci, size))
        })
    };
    let size = fit::largest(base, min, true, |s| try_at(s).is_some());
    let rows = match size {
        Some(s) => try_at(s).map(|rows| {
            let back = |rows: &[u32]| {
                holds(&members, rows, &needs_at(s))
                    && sinks
                        .iter()
                        .all(|&ci| sink_fits(env, (plan, p), (&members, Some(rows)), ci, s))
            };
            give_back(rows, (&pull, &designed), back)
        }),
        None => {
            let (mut needs, mut pull) = (needs_at(min), pull);
            relax(&members, blocks, (&mut needs, &mut pull), |n, pull| {
                place(&members, &edges, &designed, n, pull).is_some()
            });
            place(&members, &edges, &designed, &needs, &pull)
        }
    }?;
    Some((members, rows))
}

/// The edges a feature list pulled, moved back toward their design row by row while `fits`
/// holds: the list keeps the rows it needs at the chosen size and no more, so its columns end
/// even and its neighbours keep their write-in room.
fn give_back(
    mut rows: Vec<u32>,
    (pull, designed): (&[Pull], &[u32]),
    fits: impl Fn(&[u32]) -> bool,
) -> Vec<u32> {
    for e in 0..rows.len() {
        loop {
            let next = match pull[e] {
                Pull::Down if rows[e] > designed[e] => rows[e] - 1,
                Pull::Up if rows[e] < designed[e] => rows[e] + 1,
                _ => break,
            };
            let mut trial = rows.clone();
            trial[e] = next;
            if !fits(&trial) {
                break;
            }
            rows = trial;
        }
    }
    rows
}

/// Whether every member is at least as tall as it needs with the edges at `rows`.
fn holds(members: &[Member], rows: &[u32], needs: &[u32]) -> bool {
    members.iter().zip(needs).all(|(m, &need)| {
        let (top, bottom) = (row_of(m.top, rows), row_of(m.bottom, rows));
        bottom >= top && bottom - top >= need
    })
}

/// Whether chain `ci` prints all its content at `size` with page `p`'s edges at `rows`
/// (`None`: as designed).
fn sink_fits(
    env: &Env,
    (plan, page): (&Plan, usize),
    (members, rows): (&[Member], Option<&[u32]>),
    ci: usize,
    size: f32,
) -> bool {
    let placed = Placed {
        plan,
        geo: &env.geo,
        page,
        members,
        rows,
    };
    placed.chain_fits(env, ci, size)
}

/// The base text size of chain `ci` (its first member's).
fn plan_base(plan: &Plan, ci: usize) -> f32 {
    let (p, b) = plan.chains[ci].members[0];
    plan.pages[p].blocks[b].base
}

/// The page's blocks with the flexible edges at `rows` (`None`: as designed).
struct Placed<'a> {
    plan: &'a Plan,
    geo: &'a GridGeometry,
    page: usize,
    members: &'a [Member],
    rows: Option<&'a [u32]>,
}

impl Placed<'_> {
    /// Block `(p, b)` with its edges at `rows`.
    fn spec(&self, (p, b): (usize, usize)) -> BlockSpec {
        let spec = self.plan.pages[p].blocks[b].clone();
        let (Some(rows), true) = (self.rows, p == self.page) else {
            return spec;
        };
        let Some(m) = self.members.iter().find(|m| m.block == b) else {
            return spec;
        };
        let (top, bottom) = (row_of(m.top, rows), row_of(m.bottom, rows));
        let c = spec.cells;
        BlockSpec {
            rect: self.geo.cell_rect(c.0, top, c.2, bottom - top),
            cells: (c.0, top, c.2, bottom - top),
            ..spec
        }
    }

    /// Whether chain `ci` prints all its content at `size` in these rectangles.
    fn chain_fits(&self, env: &Env, ci: usize, size: f32) -> bool {
        let specs: Vec<BlockSpec> = self.plan.chains[ci]
            .members
            .iter()
            .map(|&at| self.spec(at))
            .collect();
        let rects: Vec<(RectPt, usize)> = specs
            .iter()
            .map(|s| (content_rect(s), content::sub_columns(s)))
            .collect();
        let room: f32 = rects.iter().map(|(r, cols)| r.h * *cols as f32).sum();
        let k = k_of(env, size);
        let q = content::flow_queue(env, &specs[0], k, rects[0].0.w, room);
        let notes = member_notes(&self.plan.chains[ci].members);
        chain_fits_noted(env, &q, &rects, &notes, k)
    }
}

/// Where an edge goes within the rows the needs leave it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pull {
    /// As close to its designed row as it can.
    Designed,
    /// As high as it can (the block below takes the rows).
    Up,
    /// As low as it can (the block above takes the rows).
    Down,
}

/// Edges that move toward the feature lists' rows: a summary-arrangement features block pulls
/// its top edge up and its bottom edge down.
fn pulls(members: &[Member], blocks: &[BlockSpec], n: usize) -> Vec<Pull> {
    let mut out = vec![Pull::Designed; n];
    for m in members {
        if !content::full_text_to_fit(&blocks[m.block]) {
            continue;
        }
        if let End::Edge(e) = m.top {
            out[e] = if out[e] == Pull::Down {
                Pull::Designed
            } else {
                Pull::Up
            };
        }
        if let End::Edge(e) = m.bottom {
            out[e] = if out[e] == Pull::Up {
                Pull::Designed
            } else {
                Pull::Down
            };
        }
    }
    out
}

/// When not every block fits even at the smallest size: the block that falls furthest short of
/// its designed rows (a spell list longer than the column) stops counting its need and takes
/// whatever rows the others leave instead (its edges pull its way); it continues on the next
/// page while everything else still prints whole. Repeats with the next one until the rest can
/// be placed.
fn relax(
    members: &[Member],
    blocks: &[BlockSpec],
    (needs, pull): (&mut [u32], &mut [Pull]),
    feasible: impl Fn(&[u32], &[Pull]) -> bool,
) {
    let mut order: Vec<usize> = (0..members.len()).collect();
    let short = |i: usize| i64::from(needs[i]) - i64::from(blocks[members[i].block].cells.3);
    order.sort_by_key(|&i| (std::cmp::Reverse(short(i)), i));
    for i in order {
        if feasible(needs, pull) {
            return;
        }
        if needs[i] <= blocks[members[i].block].cells.3 {
            continue;
        }
        needs[i] = BLOCK_FLOOR;
        let m = members[i];
        if let End::Edge(e) = m.top {
            pull[e] = if pull[e] == Pull::Down {
                Pull::Designed
            } else {
                Pull::Up
            };
        }
        if let End::Edge(e) = m.bottom {
            pull[e] = if pull[e] == Pull::Up {
                Pull::Designed
            } else {
                Pull::Down
            };
        }
    }
}

/// Rows of every edge so each member has its need, each edge as close to its designed row as
/// that allows, or as far as it can go its `pull` way (edges are settled top to bottom). `None` when the needs cannot all be met.
fn place(
    members: &[Member],
    edges: &[Edge],
    designed: &[u32],
    needs: &[u32],
    pull: &[Pull],
) -> Option<Vec<u32>> {
    let n = edges.len();
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by_key(|&e| (edges[e].row, e));
    // Highest row each edge can take with every block below it still fitting.
    let mut hi = vec![u32::MAX; n];
    for &e in order.iter().rev() {
        let mut h = GRID_ROWS;
        for (m, &need) in members.iter().zip(needs) {
            if m.top != End::Edge(e) {
                continue;
            }
            let bottom = match m.bottom {
                End::Edge(b) => hi[b],
                End::Fixed(r) => r,
            };
            h = h.min(bottom.checked_sub(need)?);
        }
        hi[e] = h;
    }
    let mut rows = vec![0u32; n];
    for &e in &order {
        let mut lo = 0;
        for (m, &need) in members.iter().zip(needs) {
            if m.bottom != End::Edge(e) {
                continue;
            }
            let top = match m.top {
                End::Edge(t) => rows[t],
                End::Fixed(r) => r,
            };
            lo = lo.max(top.checked_add(need)?);
        }
        if lo > hi[e] {
            return None;
        }
        rows[e] = match pull[e] {
            Pull::Designed => designed[e].clamp(lo, hi[e]),
            Pull::Up => lo,
            Pull::Down => hi[e],
        };
    }
    // Blocks between two fixed ends never move; blocks with one fixed end were checked above.
    Some(rows)
}

/// The fewest rows `b` needs to print its content at `size`; `None` when no height on the page
/// is enough.
fn need(env: &Env, b: &BlockSpec, size: f32) -> Option<u32> {
    let floor = BLOCK_FLOOR;
    let fits = |rows: u32| fits_in(env, b, rows, size);
    if b.fit() == BlockFit::Fill {
        return Some(FILL_NEED);
    }
    if !fits(GRID_ROWS) {
        return None;
    }
    let (mut lo, mut hi) = (floor - 1, GRID_ROWS);
    // `hi` fits; `lo` does not (or is below the floor).
    while hi - lo > 1 {
        let mid = (lo + hi) / 2;
        if fits(mid) {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    Some(hi)
}

/// Whether `b`'s content fits at `size` when the block is `rows` tall.
fn fits_in(env: &Env, b: &BlockSpec, rows: u32, size: f32) -> bool {
    let c = b.cells;
    let spec = BlockSpec {
        rect: env.geo.cell_rect(c.0, c.1, c.2, rows),
        cells: (c.0, c.1, c.2, rows),
        ..b.clone()
    };
    let r = content_rect(&spec);
    if r.h <= 0.0 {
        return false;
    }
    let k = k_of(env, size);
    match spec.fit() {
        BlockFit::Whole => {
            let list = content::whole_units(env, &spec);
            list.is_empty() || units_fit(env, &list, k, (r.w, r.h))
        }
        BlockFit::Fill => true,
        BlockFit::Flow => {
            let cols = content::sub_columns(&spec);
            let q = content::flow_queue(env, &spec, k, r.w, r.h * cols as f32);
            chain_fits(env, &q, &[(r, cols)], k)
        }
    }
}

#[cfg(test)]
#[path = "flex_tests.rs"]
mod tests;
