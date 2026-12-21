//! Continuation pages (spec §7 rule 5): after a designed page, the content its chains could not
//! hold and the whole blocks that did not fit. A slim header, then the sections flow through
//! the layout's columns (two by default); wide content (spell tables, wide whole blocks) takes
//! the full width. Each section opens with "… (continued from page N)".

use super::content;
use super::items::{self, Item, Scratch};
use super::page::{draw_units, k_of, mark, units_fit, Run};
use super::pour::{self, pour};
use super::units::{self, Unit};
use super::PageKind;
use crate::layout::grid::Canvas;
use crate::layout::page_features::features_flow::{Piece, MARK_H};
use crate::sheet_layout::{RectPt, GRID_COLUMNS, GRID_ROWS};
use std::collections::VecDeque;

/// Gap between continuation columns.
const COL_GAP: f32 = 14.0;
/// Space after a finished section.
const SECTION_GAP: f32 = 8.0;
/// Grid rows of the slim and full headers.
const SLIM_ROWS: u32 = 3;
const FULL_ROWS: u32 = 5;

/// What a section continues.
pub(crate) enum Body {
    /// The rest of a chain.
    Chain(usize),
    /// A whole block printed in full.
    Whole {
        at: (usize, usize),
        units: Vec<Unit>,
        size: f32,
    },
}

/// One continued section.
pub(crate) struct Section {
    pub title: String,
    pub from_page: u32,
    pub body: Body,
}

/// The body area of a continuation page: `(x, top, w, bottom)` and the header rect.
fn body_area(run: &Run) -> ((f32, f32, f32, f32), RectPt, bool) {
    let geo = &run.env.geo;
    let full = run
        .env
        .layout
        .continuation
        .extra
        .get("header")
        .and_then(|v| v.as_str())
        == Some("full");
    let rows = if full { FULL_ROWS } else { SLIM_ROWS };
    let header = geo.cell_rect(0, 0, GRID_COLUMNS, rows);
    let all = geo.cell_rect(0, 0, GRID_COLUMNS, GRID_ROWS);
    let top = geo.cell_rect(0, rows, 1, 1).y;
    ((all.x, top, all.w, all.y + all.h), header, full)
}

/// A continuation page in progress.
struct ContPage {
    c: Canvas,
    /// y of each column.
    ys: Vec<f32>,
    col: usize,
}

/// Build the continuation pages after designed page `p`.
pub(crate) fn continuation_pages(run: &mut Run, p: usize, sections: Vec<Section>) {
    if sections.is_empty() {
        return;
    }
    let ((x0, top, width, bottom), header, full) = body_area(run);
    let ncols = (run.env.layout.continuation.columns.clamp(1, 3)) as usize;
    let cw = (width - COL_GAP * (ncols - 1) as f32) / ncols as f32;
    let col_x = |i: usize| x0 + i as f32 * (cw + COL_GAP);
    let mut page = new_page(run, header, full, top, ncols);
    for s in sections {
        match s.body {
            Body::Chain(ci) => {
                let mut q = std::mem::take(&mut run.chains[ci].q);
                if pour::is_spent(&q) {
                    continue;
                }
                let k = k_of(run.env, run.chains[ci].size);
                let wide = needs_full_width(run, &q, cw, k);
                let mut from = s.from_page;
                while !q.is_empty() {
                    let ordinal = run.touch_chain(ci);
                    let heading = format!("{} (continued from page {from})", s.title);
                    let (x, y, w) = if wide {
                        let y = page.ys.iter().copied().fold(top, f32::max);
                        (x0, y, width)
                    } else {
                        (col_x(page.col), page.ys[page.col], cw)
                    };
                    let last_col = wide || page.col + 1 == ncols;
                    let mut with_head: VecDeque<Item> = VecDeque::new();
                    items::restart(&mut q);
                    with_head.push_back(Item::P(Piece::Heading {
                        title: heading.clone(),
                        hint: None,
                    }));
                    with_head.extend(std::mem::take(&mut q));
                    let fits = fits_in(run, &with_head, (x, y, w), bottom, k);
                    let room = if fits || !last_col {
                        bottom
                    } else {
                        bottom - MARK_H * k
                    };
                    let at_top = y <= top + 0.5;
                    // The next page's first column has the room held back for the mark here (not
                    // when every column is the last: a single column, or the full width).
                    let held_back = if wide || ncols == 1 {
                        0.0
                    } else {
                        bottom - room
                    };
                    let poured = run.with_dx(&mut page.c, (k, ordinal), |dx| {
                        dx.held_back = held_back;
                        pour(dx, &mut with_head, (x, y, w), room, at_top)
                    });
                    // The section heading left alone at the front (nothing placed) is dropped
                    // and redrawn in the next column. Only that one: a group heading the column
                    // stopped in front of ("Feats") stays, so it prints in the next column (its
                    // features would otherwise go on under "Feats (continued)" with no "Feats").
                    if matches!(with_head.front(), Some(Item::P(Piece::Heading { title, .. })) if *title == heading)
                    {
                        with_head.pop_front();
                    }
                    q = with_head;
                    if wide {
                        page.ys.iter_mut().for_each(|v| *v = poured.y + SECTION_GAP);
                    } else {
                        page.ys[page.col] = poured.y + SECTION_GAP;
                    }
                    if pour::is_spent(&q) {
                        q.clear();
                        break;
                    }
                    if last_col {
                        let next = run.page_no() + 1;
                        mark(
                            &mut page.c,
                            (x + w, bottom - 1.5),
                            &format!("continued on page {next}"),
                        );
                        from = run.page_no();
                        finish(run, page, p);
                        page = new_page(run, header, full, top, ncols);
                    } else {
                        page.col += 1;
                    }
                }
                run.chains[ci].q = q;
            }
            Body::Whole {
                at,
                units: list,
                size,
            } => {
                let k = k_of(run.env, size);
                place_whole(
                    run,
                    &mut page,
                    (at, &list, k),
                    &s.title,
                    (x0, top, width, bottom),
                    (ncols, cw),
                );
                if page.ys.iter().all(|y| *y >= bottom) {
                    finish(run, page, p);
                    page = new_page(run, header, full, top, ncols);
                }
            }
        }
    }
    if page.ys.iter().any(|y| *y > top + 0.5) {
        finish(run, page, p);
    }
}

fn finish(run: &mut Run, page: ContPage, p: usize) {
    run.push(page.c, PageKind::Continuation(p));
}

fn new_page(run: &mut Run, header: RectPt, full: bool, top: f32, ncols: usize) -> ContPage {
    let area = run.env.geo.cell_rect(
        0,
        0,
        crate::sheet_layout::GRID_COLUMNS,
        crate::sheet_layout::GRID_ROWS,
    );
    let mut c = run.canvas(&[area], Some(header));
    c.open_group("Sect");
    let unit = if full {
        Unit::HeaderFull
    } else {
        Unit::HeaderSlim
    };
    run.with_dx(&mut c, (1.0, 1), |dx| {
        units::draw(dx, &unit, (header.x, header.y, header.w), header.h);
    });
    c.close_group();
    ContPage {
        c,
        ys: vec![top; ncols],
        col: 0,
    }
}

/// Whether the content must be set at the full page width (a unit too wide for a column).
fn needs_full_width(run: &Run, q: &VecDeque<Item>, cw: f32, k: f32) -> bool {
    if q.iter().any(pour::is_spell) {
        return true;
    }
    let mut s = Scratch::new(run.env, k);
    let dx = s.dx(run.env);
    pour::front_too_wide(&dx, q, cw)
}

fn fits_in(run: &Run, q: &VecDeque<Item>, (x, y, w): (f32, f32, f32), bottom: f32, k: f32) -> bool {
    let mut q = q.clone();
    let mut s = Scratch::new(run.env, k);
    let mut dx = s.dx(run.env);
    pour(&mut dx, &mut q, (x, y, w), bottom, false);
    q.is_empty()
}

/// Print a whole block in full: in the current column when it fits there, else in the next
/// column or page; at the full width when a column is too narrow.
fn place_whole(
    run: &mut Run,
    page: &mut ContPage,
    (at, list, k): ((usize, usize), &[Unit], f32),
    title: &str,
    (x0, top, width, bottom): (f32, f32, f32, f32),
    (ncols, cw): (usize, f32),
) {
    let env = run.env;
    let wide = !units_fit(env, list, k, (cw, f32::MAX / 8.0));
    let w = if wide { width } else { cw };
    let h = {
        let mut s = Scratch::new(env, k);
        let mut dx = s.dx(env);
        draw_units(&mut dx, list, (0.0, 0.0, w), bottom - top)
    };
    let head_h = 17.5;
    loop {
        let (x, y) = if wide {
            (x0, page.ys.iter().copied().fold(top, f32::max))
        } else {
            (x0 + page.col as f32 * (cw + COL_GAP), page.ys[page.col])
        };
        let at_top = y <= top + 0.5;
        if y + head_h + h <= bottom || at_top {
            run.found.whole.insert(at, run.page_no());
            page.c.open_group("Sect");
            let below = page
                .c
                .heading(x, y, w, &format!("{title} (moved here in full)"), None);
            run.with_dx(&mut page.c, (k, 1), |dx| {
                draw_units(dx, list, (x, below, w), bottom - below);
            });
            page.c.close_group();
            let end = below + h + SECTION_GAP;
            if wide {
                page.ys.iter_mut().for_each(|v| *v = end);
            } else {
                page.ys[page.col] = end;
            }
            return;
        }
        if !wide && page.col + 1 < ncols {
            page.col += 1;
            continue;
        }
        let p = match run.kinds.last() {
            Some(PageKind::Designed(p) | PageKind::Continuation(p)) => *p,
            Some(PageKind::Cards) | None => 0,
        };
        let header = body_header(run);
        let old = std::mem::replace(page, new_page(run, header.0, header.1, top, ncols));
        finish(run, old, p);
        let _ = content::display_name;
    }
}

fn body_header(run: &Run) -> (RectPt, bool) {
    let (_, header, full) = body_area(run);
    (header, full)
}
