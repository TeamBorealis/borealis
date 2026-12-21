//! Pouring a flow queue into a column (spec §7 rules 6-8): items go in reading order; headings
//! and table heads stay with what follows them; rows never split; paragraphs split at line
//! boundaries (today's text splitting); what does not fit stays in the queue for the next block
//! of the chain or the continuation page.

use super::items::{self, Dx, Filler, Item, Table};
use super::units::Unit;
use crate::layout::page_features::features_flow::{self as flow, Piece};
use std::collections::VecDeque;

/// Float slack when comparing heights.
const EPS: f32 = 0.01;

/// What a pour placed.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Poured {
    /// The y below the last item.
    pub y: f32,
    /// Content entries placed (rows, features, sections).
    pub entries: usize,
}

/// Advance and drawn height of `item` at the canvas scale in width `w` with `avail` room below
/// it, and whether it fits that width.
fn size_of(dx: &Dx, item: &Item, w: f32, avail: f32) -> (f32, f32, bool) {
    let k = dx.cx.c.k;
    match item {
        Item::P(p) => {
            let h = flow::height(p, k, w);
            (h, h, true)
        }
        _ => {
            let m = items::measure(dx.env, item, k, w, avail);
            (m.h, m.ink, m.fits_w)
        }
    }
}

fn min_of(dx: &Dx, item: &Item, w: f32, avail: f32) -> f32 {
    match item {
        Item::P(p) => flow::min_h(p, dx.cx.c.k, w),
        Item::F(_) => 0.0,
        Item::U(_) => size_of(dx, item, w, avail).1,
    }
}

/// Room `item` needs to be placed here: itself, plus (for a heading or table head) the heads
/// after it and the smallest part of the first item they introduce.
fn need(dx: &Dx, item: &Item, h: f32, q: &VecDeque<Item>, w: f32, avail: f32) -> f32 {
    let mut need = h;
    if !item.keeps_next() {
        return need;
    }
    for next in q {
        if matches!(next, Item::F(_)) {
            break;
        }
        if next.keeps_next() {
            need += size_of(dx, next, w, avail).0;
        } else {
            need += min_of(dx, next, w, avail);
            break;
        }
    }
    need
}

/// Height of the first `n` items of `q` set one under the other in width `w`.
fn group_height(dx: &Dx, q: &VecDeque<Item>, n: usize, w: f32, room: f32) -> f32 {
    q.iter().take(n).map(|i| size_of(dx, i, w, room).0).sum()
}

/// Close the structure group a table head opened.
fn close_open(dx: &mut Dx, open: &mut Table) {
    if matches!(*open, Table::Attacks | Table::Uses) {
        dx.cx.c.close_group();
    }
    *open = Table::None;
}

/// Whether nothing left in `q` must print: fillers, heads and empty write-in regions do not
/// continue on another page.
pub(crate) fn is_spent(q: &VecDeque<Item>) -> bool {
    items::is_spent(q)
}

/// Pour `q` into `(x, y0, w)` down to `bottom`. `force_top`: an item taller than the whole
/// column is drawn anyway at the column top (continuation pages only, so nothing is dropped).
pub(crate) fn pour(
    dx: &mut Dx,
    q: &mut VecDeque<Item>,
    (x, y0, w): (f32, f32, f32),
    bottom: f32,
    force_top: bool,
) -> Poured {
    items::restart(q);
    let k = dx.cx.c.k;
    let mut y = y0;
    let mut entries = 0;
    let mut open = Table::None;
    // Nothing but headings placed yet: an item too tall for the column is forced here.
    let mut fresh = true;
    while let Some(item) = q.pop_front() {
        let room = bottom - y;
        let at_top = y <= y0 + EPS;
        let forced = fresh && force_top;
        if open != Table::None && item.row_of() != open {
            close_open(dx, &mut open);
        }
        if let Item::F(f) = &item {
            y += filler(dx, f, (x, y, w), room, at_top, q.is_empty());
            continue;
        }
        if let Item::U(Unit::KeepTogether(n)) = item {
            // A group goes in whole where it fits. At a column's top, behind nothing but headings
            // (a continuation page's "(continued from page N)"), one taller than the column goes
            // in as it comes and splits: no later column has more room. Only room held back for
            // a "continued" mark is room a later column has.
            let group = group_height(dx, q, n, w, room);
            if at_top || group <= room + EPS || (forced && group > room + dx.held_back + EPS) {
                continue;
            }
            q.push_front(item);
            break;
        }
        let is_spell_row = item.row_of() == Table::Spells;
        if !is_spell_row && !matches!(item, Item::P(_)) {
            dx.cx.c.close_table();
        }
        let (h, ink, fits_w) = size_of(dx, &item, w, room);
        let need = if item.keeps_next() {
            need(dx, &item, h, q, w, room)
        } else {
            ink
        };
        if fits_w && need <= room + EPS {
            if is_spell_row {
                dx.cx.c.open_table();
            }
            let used = items::draw(dx, &item, (x, y, w), room, q.is_empty());
            y += if matches!(item, Item::U(_)) { h } else { used };
            entries += item.entries();
            if item.opens() != Table::None {
                open = item.opens();
            }
            fresh &= item.keeps_next();
            continue;
        }
        if fill_squeezes(&item, q, k, room) {
            y += items::draw(dx, &item, (x, y, w), room, true);
            continue;
        }
        if let Item::P(p) = &item {
            if flow::min_h(p, k, w) <= room + EPS || forced {
                if let Some((head, tail)) = flow::split(p, k, w, room) {
                    let head = Item::P(head);
                    y += items::draw(dx, &head, (x, y, w), room, false);
                    entries += head.entries();
                    q.push_front(Item::P(tail));
                    break;
                }
            }
        }
        if forced {
            fresh &= item.keeps_next();
            let used = items::draw(dx, &item, (x, y, w), room, q.is_empty());
            y += if matches!(item, Item::U(_)) { h } else { used };
            entries += item.entries();
            if item.opens() != Table::None {
                open = item.opens();
            }
            continue;
        }
        q.push_front(item);
        break;
    }
    close_open(dx, &mut open);
    dx.cx.c.close_table();
    Poured { y, entries }
}

/// An empty write-in region that closes its queue takes whatever room is left, down to one line.
fn fill_squeezes(item: &Item, q: &VecDeque<Item>, k: f32, room: f32) -> bool {
    use crate::layout::page_features::features_flow::{BLOCK_GAP, HEAD_H, PITCH};
    matches!(item, Item::P(Piece::Region(r)) if r.fill && r.text.trim().is_empty())
        && q.is_empty()
        && room + EPS >= (HEAD_H + PITCH) * k + BLOCK_GAP
}

/// Draw a filler; returns the height used (fillers never move on).
fn filler(
    dx: &mut Dx,
    f: &Filler,
    rect: (f32, f32, f32),
    room: f32,
    at_top: bool,
    last: bool,
) -> f32 {
    match f {
        Filler::Gap(g) if at_top || last => {
            let _ = g;
            0.0
        }
        Filler::Gap(g) => g.min(room.max(0.0)),
        _ => {
            if matches!(f, Filler::EquipRows) {
                dx.cx.c.close_table();
            }
            let item = Item::F(f.clone());
            items::draw(dx, &item, rect, room.max(0.0), true)
        }
    }
}

/// Pour `q` through `cols` side-by-side sub-columns of `(x, y, w)` down to `bottom`.
pub(crate) fn pour_columns(
    dx: &mut Dx,
    q: &mut VecDeque<Item>,
    (x, y, w): (f32, f32, f32),
    bottom: f32,
    cols: usize,
    force_top: bool,
) -> Poured {
    let cols = cols.max(1);
    let gap = SUB_GAP;
    let cw = (w - gap * (cols - 1) as f32) / cols as f32;
    let mut out = Poured { y, entries: 0 };
    let tail = write_in_tail(q);
    for i in 0..cols {
        // A write-in area that ends the content goes on through the block's empty columns.
        let more = q.is_empty() && i > 0;
        match &tail {
            Some(t) if more => q.push_back(t.clone()),
            _ if q.is_empty() => break,
            _ => {}
        }
        let p = pour(dx, q, (x + i as f32 * (cw + gap), y, cw), bottom, force_top);
        if more {
            // Write-in room that does not fit is simply left out.
            q.clear();
        }
        out.y = out.y.max(p.y);
        out.entries += p.entries;
    }
    out
}

/// The empty write-in area that ends `q` (features' "Additional features" lines, blank
/// equipment rows), untitled, to rule the columns the content leaves empty.
fn write_in_tail(q: &VecDeque<Item>) -> Option<Item> {
    match q.back()? {
        Item::P(Piece::Region(r)) if r.fill && r.text.trim().is_empty() => {
            Some(Item::P(Piece::Region(flow::Region {
                title: String::new(),
                ..r.clone()
            })))
        }
        Item::F(Filler::EquipRows) => Some(Item::F(Filler::EquipRows)),
        Item::F(Filler::Notes(..)) => Some(Item::F(Filler::Notes(None, false))),
        _ => None,
    }
}

/// Gap between the sub-columns of one block.
pub(crate) const SUB_GAP: f32 = 10.0;

/// Whether the first item of `q` is a unit that cannot be set narrower than `w`.
pub(crate) fn front_too_wide(dx: &Dx, q: &VecDeque<Item>, w: f32) -> bool {
    q.iter()
        .find(|i| matches!(i, Item::U(_)))
        .is_some_and(|i| !size_of(dx, i, w, f32::MAX / 4.0).2)
}

/// Whether `u` is a spell unit (spell tables are set full width on continuation pages).
pub(crate) fn is_spell(item: &Item) -> bool {
    matches!(
        item,
        Item::U(
            Unit::SpellHead(..)
                | Unit::SpellContHead(_)
                | Unit::SpellLevel { .. }
                | Unit::SpellRow { .. }
                | Unit::SpellPooled(_)
        )
    )
}
