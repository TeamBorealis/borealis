//! One composition pass: designed pages block by block, then the continuation pages each
//! designed page needs.

use super::cont::{self, Body, Section};
use super::content;
use super::fit;
use super::geom::{bounds, Bounds};
use super::items::{self, Item, Scratch};
use super::ladder;
use super::plan::{preview_target, BlockSpec, Plan, BODY_PT};
use super::pour::{self, pour_columns};
use super::units::{self, Unit};
use super::{look, ArtLook, BlockReport, Env, Numbers, PageKind};
use crate::fonts::Style;
use crate::layout::chrome;
use crate::layout::grid::{Align, Canvas, Grid, Palette, Txt};
use crate::layout::page_features::features_flow::{Cx, DetailRef, MARK_H, MARK_SIZE};
use crate::layout::page_features::features_text::Ids;
use crate::pdf::PdfPage;
use crate::pdf_draw::{Paint, Path};
use crate::sheet_layout::{BlockFit, Frame, RectPt, WhenEmpty, GRID_COLUMNS, TEXT_WARN_PT};

/// Rows of the full header at the top of the Borealis layouts (where the band sits today).
const FULL_HEADER_ROWS: u32 = 5;
use std::collections::VecDeque;

/// Padding inside a drawn frame.
const FRAME_PAD: f32 = 4.0;

/// A chain's state while pages are composed.
pub(crate) struct ChainRun {
    pub q: VecDeque<Item>,
    /// Text size the whole chain prints at.
    pub size: f32,
    /// Ordinal of the last page the chain printed on (field ids get `@N` from the second).
    pub ordinal: u32,
    pub last_page: u32,
    /// The block whose content was cut and waits for its "continued on page N".
    pub pending: Option<(usize, usize)>,
    pub name: String,
    /// `(page, block)` of the chain's last member.
    pub last_member: (usize, usize),
    /// Every member, in reading order.
    pub members: Vec<(usize, usize)>,
}

/// The output of one pass.
pub(crate) struct Pass {
    pub pages: Vec<PdfPage>,
    pub kinds: Vec<PageKind>,
    pub reports: Vec<BlockReport>,
    pub found: Numbers,
}

/// Shared state of a pass.
pub(crate) struct Run<'e> {
    pub env: &'e Env<'e>,
    pub nums: &'e Numbers,
    pub pages: Vec<PdfPage>,
    pub kinds: Vec<PageKind>,
    pub found: Numbers,
    pub chains: Vec<ChainRun>,
    pub ids: Ids,
    pub refs: Vec<DetailRef>,
    pub landed: Vec<(usize, usize)>,
    pub reports: Vec<BlockReport>,
}

/// Canvas scale for text size `size`.
pub(crate) fn k_of(_env: &Env, size: f32) -> f32 {
    size / BODY_PT
}

impl<'e> Run<'e> {
    /// Printed number of the page being built.
    pub fn page_no(&self) -> u32 {
        self.pages.len() as u32 + 1
    }

    /// A blank page canvas with the page art: the design's under layers, a veil behind each of
    /// `veils` (the blocks' boxes), then its over layers; today's frame and corners without a
    /// design.
    /// `header`: the content box of the page's header (full or slim), which carries the header
    /// band; `None`: the page has no header, so no band.
    pub fn canvas(&self, veils: &[RectPt], header: Option<RectPt>) -> Canvas {
        let o = &self.env.o.lopts;
        let g = Grid::new(o.paper);
        let mut c = Canvas::new(Palette::new(o.ink), g.w);
        let Some(look) = &self.env.o.art else {
            c.artifact(|c| chrome::frame_and_corners(c, &g, o));
            return c;
        };
        if look.classic {
            return c;
        }
        // The band sits where today's sheet has it for a header at the top of the grid, moves
        // with a header placed elsewhere, and goes with a missing one.
        let shift = header.map(|h| {
            let top = self.env.geo.cell_rect(0, 0, GRID_COLUMNS, FULL_HEADER_ROWS);
            crate::design::BandShift::between(
                units::ribbon_box((top.x, top.y, top.w)),
                units::ribbon_box((h.x, h.y, h.w)),
            )
        });
        let art = crate::design::page_art_at(o.paper, &look.design, look.amount, o.ink, shift);
        c.ops.extend(art.under.iter().cloned());
        for r in veils {
            if let Some(op) = art.veil(r.x, r.y, r.w, r.h) {
                c.artifact(|c| c.push(op));
            }
        }
        c.ops.extend(art.over);
        c
    }

    /// Finish a page.
    pub fn push(&mut self, c: Canvas, kind: PageKind) {
        let ink = self.env.o.lopts.ink;
        let ops = match &self.env.o.art {
            None => c.ops,
            Some(look) => look::finish(c.ops, look.look(ink), ink),
        };
        self.pages.push(PdfPage {
            ops,
            struct_parents: None,
        });
        self.kinds.push(kind);
    }

    /// Run `f` with a drawing context on `c` at scale `k` for a chain page `ordinal`.
    pub fn with_dx<R>(
        &mut self,
        c: &mut Canvas,
        (k, ordinal): (f32, u32),
        f: impl FnOnce(&mut items::Dx) -> R,
    ) -> R {
        let saved = c.k;
        c.k = k;
        let page_idx = self.pages.len();
        let mut dx = items::Dx {
            cx: Cx {
                c,
                ids: &mut self.ids,
                d: self.env.d,
                ordinal,
                page_idx,
                refs: &mut self.refs,
                landed: &mut self.landed,
            },
            env: self.env,
            held_back: 0.0,
        };
        let r = f(&mut dx);
        dx.cx.c.k = saved;
        r
    }

    /// Advance chain `ci` to the page being built: the cut block learns where it continues,
    /// and the ordinal moves on with each new page.
    pub fn touch_chain(&mut self, ci: usize) -> u32 {
        let page_no = self.page_no();
        let ch = &mut self.chains[ci];
        if let Some(cut) = ch.pending.take() {
            self.found.resume.insert(cut, page_no);
        }
        if ch.last_page != page_no {
            if ch.last_page != 0 {
                ch.ordinal += 1;
            }
            ch.last_page = page_no;
        }
        ch.ordinal.max(1)
    }
}

/// Run one pass over the plan; `nums` are the page numbers the previous pass found.
pub(crate) fn run(env: &Env, plan: &Plan, nums: &Numbers) -> Pass {
    let mut run = Run {
        env,
        nums,
        pages: Vec::new(),
        kinds: Vec::new(),
        found: Numbers::default(),
        chains: Vec::new(),
        ids: Ids::default(),
        refs: Vec::new(),
        landed: Vec::new(),
        reports: Vec::new(),
    };
    run.chains = plan
        .chains
        .iter()
        .map(|ch| start_chain(env, plan, &ch.members))
        .collect();
    for p in 0..plan.pages.len() {
        designed_page(&mut run, plan, p);
    }
    resolve_refs(&mut run);
    Pass {
        pages: run.pages,
        kinds: run.kinds,
        reports: run.reports,
        found: run.found,
    }
}

/// The rect a block's content goes in (inside its frame; a Classic frame keeps room for its
/// caption under the content).
pub(crate) fn content_rect(spec: &BlockSpec) -> RectPt {
    let r = spec.rect;
    if framed(spec).is_some() {
        let caption = if classic_caption_room(spec) {
            CLASSIC_CAPTION_H
        } else {
            0.0
        };
        RectPt {
            x: r.x + FRAME_PAD,
            y: r.y + FRAME_PAD,
            w: r.w - 2.0 * FRAME_PAD,
            h: r.h - 2.0 * FRAME_PAD - caption,
        }
    } else {
        r
    }
}

/// Room a Classic frame keeps for its caption.
const CLASSIC_CAPTION_H: f32 = 8.0;

/// Whether a block keeps room for a Classic caption (a hidden title has none).
fn classic_caption_room(spec: &BlockSpec) -> bool {
    content::classic_frame(spec) && spec.title != super::plan::Title::Hidden
}

/// The frame the layout set on a block, when it draws one.
fn framed(spec: &BlockSpec) -> Option<Frame> {
    spec.frame
        .as_deref()
        .and_then(Frame::parse)
        .filter(|f| *f != Frame::Open)
}

/// Every member rect of a chain, for the fit search.
fn member_rects(plan: &Plan, members: &[(usize, usize)]) -> Vec<(RectPt, usize)> {
    members
        .iter()
        .map(|&(p, b)| {
            let s = &plan.pages[p].blocks[b];
            (content_rect(s), content::sub_columns(s))
        })
        .collect()
}

/// Whether `q` fits entirely in `rects` at scale `k` (a dry run).
pub(crate) fn chain_fits(env: &Env, q: &VecDeque<Item>, rects: &[(RectPt, usize)], k: f32) -> bool {
    chain_fits_noted(env, q, rects, &[], k)
}

/// [`chain_fits`] for the members of a chain: a member that cannot hold the rest and continues
/// on another page (`noted[n]`) keeps room at its bottom for its "continued on page N" note, as
/// [`flow_block`] does.
pub(crate) fn chain_fits_noted(
    env: &Env,
    q: &VecDeque<Item>,
    rects: &[(RectPt, usize)],
    noted: &[bool],
    k: f32,
) -> bool {
    let mut q = q.clone();
    let mut s = Scratch::new(env, k);
    for (n, (r, cols)) in rects.iter().enumerate() {
        if q.is_empty() {
            break;
        }
        let bottom = r.y + r.h;
        let note = if noted.get(n).copied().unwrap_or(false) {
            MARK_H * k
        } else {
            0.0
        };
        if note > 0.0 {
            let mut rest = q.clone();
            {
                let mut dx = s.dx(env);
                pour_columns(&mut dx, &mut rest, (r.x, r.y, r.w), bottom, *cols, false);
            }
            if rest.is_empty() {
                return true;
            }
        }
        let mut dx = s.dx(env);
        pour_columns(
            &mut dx,
            &mut q,
            (r.x, r.y, r.w),
            bottom - note,
            *cols,
            false,
        );
    }
    q.is_empty()
}

/// Whether each member of a chain prints a "continued on page N" note when the content goes on
/// past it: when the next member is on another page (a member that goes on in a block of the
/// same page needs no note), and the last member always (its rest goes to a continuation page).
pub(crate) fn member_notes(members: &[(usize, usize)]) -> Vec<bool> {
    members
        .iter()
        .enumerate()
        .map(|(n, &(p, _))| members.get(n + 1).is_none_or(|&(next, _)| next != p))
        .collect()
}

/// The lowest bottom at which `q` still fits in the block's columns, so they come out even.
fn balanced_bottom(env: &Env, q: &VecDeque<Item>, (r, cols): (RectPt, usize), k: f32) -> f32 {
    const STEPS: usize = 14;
    let fits = |h: f32| chain_fits(env, q, &[(RectPt { h, ..r }, cols)], k);
    let (mut lo, mut hi) = (0.0_f32, r.h);
    for _ in 0..STEPS {
        let mid = (lo + hi) / 2.0;
        if fits(mid) {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    r.y + hi
}

/// The smallest text size the blocks of a chain allow, and whether any of them may shrink.
fn chain_limits(plan: &Plan, members: &[(usize, usize)]) -> (f32, bool) {
    let (p0, b0) = members[0];
    let base = plan.pages[p0].blocks[b0].base;
    let min = members
        .iter()
        .map(|&(p, b)| &plan.pages[p].blocks[b])
        .filter(|s| s.shrink)
        .map(|s| s.min)
        .fold(base, f32::min);
    (min, min < base)
}

/// The chain's queue at its fitted size (§7 rule 3: one size per chain).
fn start_chain(env: &Env, plan: &Plan, members: &[(usize, usize)]) -> ChainRun {
    let (p0, b0) = members[0];
    let first = &plan.pages[p0].blocks[b0];
    let rects = member_rects(plan, members);
    let notes = member_notes(members);
    let room: f32 = rects.iter().map(|(r, cols)| r.h * *cols as f32).sum();
    let w = rects[0].0.w;
    let queue_at = |size: f32| {
        let k = k_of(env, size);
        content::flow_queue(env, first, k, w, room)
    };
    // One size for the chain: as small as any of its blocks allows.
    let (min, shrink) = chain_limits(plan, members);
    let fitted = fit::largest(first.base, min, shrink, |s| {
        chain_fits_noted(env, &queue_at(s), &rects, &notes, k_of(env, s))
    });
    let size = fitted.unwrap_or(if shrink { min } else { first.base });
    let mut q = queue_at(size);
    if content::full_text_to_fit(first) {
        let into = (&rects[..], &notes[..]);
        q = match fitted {
            Some(_) => ladder::full_text_where_it_fits(env, first, (k_of(env, size), w), into),
            None => ladder::names_where_they_fit(env, first, (k_of(env, size), w), into),
        }
        .unwrap_or(q);
    }
    ChainRun {
        q,
        size,
        ordinal: 1,
        last_page: 0,
        pending: None,
        name: content::display_name(env, first),
        last_member: *members.last().unwrap_or(&(p0, b0)),
        members: members.to_vec(),
    }
}

fn report_for(env: &Env, page_no: u32, page_id: &str, spec: &BlockSpec) -> BlockReport {
    BlockReport {
        page: page_no as usize,
        page_id: page_id.to_string(),
        block_id: spec.id.clone(),
        name: content::display_name(env, spec),
        rect: spec.rect,
        arrangement: spec.arrangement.clone(),
        fitted_size: spec.base,
        placed: 0,
        overflow: 0,
        continues_on: None,
        printed_whole_on: None,
        warnings: Vec::new(),
    }
}

fn designed_page(run: &mut Run, plan: &Plan, p: usize) {
    let page_no = run.page_no();
    run.found.designed.insert(p, page_no);
    let page = &plan.pages[p];
    let veils: Vec<RectPt> = page
        .blocks
        .iter()
        .filter(|b| b.kind.is_some())
        .map(|b| b.rect)
        .collect();
    let header = page
        .blocks
        .iter()
        .find(|b| b.kind_id == "header")
        .map(content_rect);
    let mut c = run.canvas(&veils, header);
    let mut sections: Vec<Section> = Vec::new();
    for (b, spec) in page.blocks.iter().enumerate() {
        let mut report = report_for(run.env, page_no, &page.id, spec);
        let skip = spec.when_empty == WhenEmpty::Blank && !content::has_content(run.env, spec);
        if !skip && spec.kind.is_some() {
            let start = c.ops.len();
            c.open_group("Sect");
            draw_frame(&mut c, spec, run.env.o.art.as_ref());
            classic_caption(&mut c, run.env, spec);
            match spec.fit() {
                BlockFit::Whole => {
                    whole_block(run, &mut c, (p, b), spec, &mut report, &mut sections)
                }
                BlockFit::Flow if spec.preview => {
                    preview_block(run, &mut c, plan, (p, b), spec, &mut report)
                }
                BlockFit::Flow | BlockFit::Fill => match spec.chain {
                    Some(ci) => {
                        start_again(run, plan, (p, b), ci);
                        flow_block(run, &mut c, (p, b), spec, ci, &mut report);
                    }
                    None => fill_block(run, &mut c, spec, &mut report),
                },
            }
            c.close_group();
            if text_escapes(&c.ops[start..], spec.rect) {
                report
                    .warnings
                    .push("Some text prints outside the block's box.".to_string());
            }
        }
        if report.fitted_size < TEXT_WARN_PT {
            report.warnings.push(format!(
                "Text prints at {:.1} pt and may be hard to read in print.",
                report.fitted_size
            ));
        }
        run.reports.push(report);
    }
    run.push(c, PageKind::Designed(p));
    for (ci, ch) in run.chains.iter().enumerate() {
        if ch.last_member.0 == p && !pour::is_spent(&ch.q) {
            sections.push(Section {
                title: ch.name.clone(),
                from_page: ch.last_page,
                body: Body::Chain(ci),
            });
        }
    }
    cont::continuation_pages(run, p, sections);
}

/// Whether text drawn by a block (decoration aside), or a value in one of its fields, leaves its
/// box.
pub(crate) fn text_escapes(ops: &[crate::pdf::PageOp], r: RectPt) -> bool {
    use crate::pdf::PageOp;
    let rect = Bounds::rect(r.x, r.y, r.w, r.h);
    // Open marked content: `true` for an artifact.
    let mut stack: Vec<bool> = Vec::new();
    for op in ops {
        match op {
            PageOp::BeginArtifact => stack.push(true),
            PageOp::Leaf { .. } | PageOp::BeginTag { .. } => stack.push(false),
            PageOp::EndMarked => {
                stack.pop();
            }
            PageOp::Text { .. } if !stack.contains(&true) => {
                let inside = super::geom::op_bounds(op).is_none_or(|b| b.within(&rect));
                if !inside {
                    return true;
                }
            }
            PageOp::Field(f) => {
                let inside = super::geom::field_text_bounds(f).is_none_or(|b| b.within(&rect));
                if !inside {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}

/// The caption of a Classic frame: the block's title in small capitals under its content.
fn classic_caption(c: &mut Canvas, env: &Env, spec: &BlockSpec) {
    if !classic_caption_room(spec) {
        return;
    }
    let Some(text) = content::caption(env, spec) else {
        return;
    };
    let r = spec.rect;
    let base = r.y + r.h - FRAME_PAD - 1.5;
    super::classic::caption(c, (r.x + r.w / 2.0, base, r.w - 2.0 * FRAME_PAD), &text);
}

fn draw_frame(c: &mut Canvas, spec: &BlockSpec, art: Option<&ArtLook>) {
    let Some(frame) = framed(spec) else { return };
    let r = spec.rect;
    let (radius, width) = match frame {
        Frame::Card => (4.0, 1.0),
        Frame::Classic => (super::classic::BOX_R, super::classic::BOX_W),
        _ => (0.0, 0.5),
    };
    // A card frame takes the design's outline tint (no fill, S14); a Classic frame is ink.
    let rule = match art {
        Some(a) if frame == Frame::Card && !a.classic => {
            crate::design::card_outline_rgb(&a.design, a.amount, c.pal.ink_mode)
        }
        _ if frame == Frame::Classic => c.pal.ink,
        _ => c.pal.rule,
    };
    c.artifact(|c| {
        c.path(
            Path::rounded_rect(r.x, r.y, r.w, r.h, radius),
            Paint::stroke(rule, width),
        );
    });
}

/// Stacked units drawn at `(x, y, w)`; returns the height used.
pub(crate) fn draw_units(
    dx: &mut items::Dx,
    list: &[Unit],
    (x, y, w): (f32, f32, f32),
    avail: f32,
) -> f32 {
    let mut used = 0.0;
    for u in list {
        let item = Item::U(u.clone());
        let m = items::measure(dx.env, &item, dx.cx.c.k, w, avail - used);
        units::draw(dx, u, (x, y + used, w), avail - used);
        used += m.h;
    }
    used
}

/// What stacked units cover at scale `k` in a box `(w, h)` at the origin; `None` when they
/// draw outside it.
pub(crate) fn units_fit(env: &Env, list: &[Unit], k: f32, (w, h): (f32, f32)) -> bool {
    let mut s = Scratch::new(env, k);
    {
        let mut dx = s.dx(env);
        draw_units(&mut dx, list, (0.0, 0.0, w), h);
    }
    match bounds(&s.c.ops) {
        Ok(Some(b)) => b.within(&Bounds::rect(0.0, 0.0, w, h)),
        Ok(None) => true,
        Err(()) => false,
    }
}

fn whole_block(
    run: &mut Run,
    c: &mut Canvas,
    at: (usize, usize),
    spec: &BlockSpec,
    report: &mut BlockReport,
    sections: &mut Vec<Section>,
) {
    let env = run.env;
    let list = content::whole_units(env, spec);
    if list.is_empty() {
        return;
    }
    let r = content_rect(spec);
    let size = fit::largest(spec.base, spec.min, spec.shrink, |s| {
        units_fit(env, &list, k_of(env, s), (r.w, r.h))
    });
    match size {
        Some(size) => {
            report.fitted_size = size;
            report.placed = list.len();
            run.with_dx(c, (k_of(env, size), 1), |dx| {
                draw_units(dx, &list, (r.x, r.y, r.w), r.h);
            });
        }
        None => {
            let to = run.nums.whole.get(&at).copied().unwrap_or(0);
            report.printed_whole_on = Some(to as usize);
            report.overflow = list.len();
            let name = content::display_name(env, spec);
            report.warnings.push(format!(
                "Does not fit its box; printed in full on page {to}."
            ));
            stub(c, spec.rect, &name, to);
            sections.push(Section {
                title: name,
                from_page: run.page_no(),
                body: Body::Whole {
                    at,
                    units: list,
                    size: spec.base,
                },
            });
        }
    }
}

/// The dashed stub left where a whole block was placed (§7 rule 4).
fn stub(c: &mut Canvas, r: RectPt, name: &str, page: u32) {
    let ink2 = c.pal.ink2;
    c.artifact(|c| {
        c.path(
            Path::rounded_rect(r.x, r.y, r.w, r.h, 3.0),
            Paint::stroke(ink2, 0.6).dashed(2.0, 1.5),
        );
    });
    let t = Txt::new(6.4, Style::SansItalic, ink2)
        .align(Align::Center)
        .within(r.w - 4.0);
    let base = r.y + (r.h / 2.0).min(12.0) + 2.0;
    c.put(
        r.x + r.w / 2.0,
        base,
        &t,
        &format!("{name} printed in full on page {page}"),
    );
}

/// The "continued on page N" note at the bottom right of a cut block.
pub(crate) fn mark(c: &mut Canvas, (x_right, base): (f32, f32), text: &str) {
    let t = Txt::new(MARK_SIZE, Style::SansItalic, c.pal.ink2).align(Align::End);
    c.put(x_right, base, &t, text);
}

/// Personality goes on in its next block (the 2014 layout splits it over two pages), but a copy
/// placed after everything has printed shows it again (GitHub #142).
fn start_again(run: &mut Run, plan: &Plan, at: (usize, usize), ci: usize) {
    let members = &plan.chains[ci].members;
    let Some(n) = members.iter().position(|m| *m == at) else {
        return;
    };
    let personality = plan.pages[at.0].blocks[at.1].kind_id == "personality";
    if n > 0 && personality && run.chains[ci].q.is_empty() {
        run.chains[ci] = start_chain(run.env, plan, &members[n..]);
    }
}

fn flow_block(
    run: &mut Run,
    c: &mut Canvas,
    at: (usize, usize),
    spec: &BlockSpec,
    ci: usize,
    report: &mut BlockReport,
) {
    let env = run.env;
    let ordinal = run.touch_chain(ci);
    let size = run.chains[ci].size;
    let k = k_of(env, size);
    report.fitted_size = size;
    let r = content_rect(spec);
    let cols = content::sub_columns(spec);
    let bottom = r.y + r.h;
    let fits = chain_fits(env, &run.chains[ci].q, &[(r, cols)], k);
    let members = &run.chains[ci].members;
    let noted = members
        .iter()
        .position(|m| *m == at)
        .is_none_or(|n| member_notes(members)[n]);
    let mut q = std::mem::take(&mut run.chains[ci].q);
    let room = match (fits, content::balanced(spec)) {
        (true, true) => balanced_bottom(env, &q, (r, cols), k),
        (true, false) => bottom,
        (false, _) if noted => bottom - MARK_H * k,
        (false, _) => bottom,
    };
    let poured = run.with_dx(c, (k, ordinal), |dx| {
        pour_columns(dx, &mut q, (r.x, r.y, r.w), room, cols, false)
    });
    report.placed = poured.entries;
    report.overflow = items::entries(&q);
    if pour::is_spent(&q) && run.chains[ci].last_member == at {
        if report.overflow > 0 {
            report.overflow = 0;
            report
                .warnings
                .push("Some empty write-in space does not fit.".to_string());
        }
        q.clear();
    }
    if !q.is_empty() {
        let to = run.nums.resume.get(&at).copied().unwrap_or(0);
        report.continues_on = Some(to as usize);
        if noted {
            mark(
                c,
                (r.x + r.w, bottom - 1.5),
                &format!("continued on page {to}"),
            );
        }
        run.chains[ci].pending = Some(at);
    }
    run.chains[ci].q = q;
}

/// A preview: what fits of its own copy of the content, and where the rest is.
fn preview_block(
    run: &mut Run,
    c: &mut Canvas,
    plan: &Plan,
    at: (usize, usize),
    spec: &BlockSpec,
    report: &mut BlockReport,
) {
    let env = run.env;
    let target = preview_target(plan, at)
        .and_then(|(p, _)| run.nums.designed.get(&p).copied())
        .unwrap_or(0);
    let r = content_rect(spec);
    let k = k_of(env, spec.base);
    let mut q = content::flow_queue(env, spec, k, r.w, r.h);
    if let Some(Item::U(Unit::SummaryEquipment(page))) = q.front_mut() {
        *page = Some(target);
    }
    let total = items::entries(&q);
    let cols = content::sub_columns(spec);
    let bottom = r.y + r.h;
    let fits = chain_fits(env, &q, &[(r, cols)], k);
    let room = if fits { bottom } else { bottom - MARK_H * k };
    let poured = run.with_dx(c, (k, 1), |dx| {
        pour_columns(dx, &mut q, (r.x, r.y, r.w), room, cols, false)
    });
    report.placed = poured.entries;
    report.overflow = total.saturating_sub(poured.entries);
    let more = items::entries(&q);
    if more > 0 {
        mark(
            c,
            (r.x + r.w, bottom - 1.5),
            &format!("+{more} more on page {target}"),
        );
    }
}

/// A fill block outside any chain (write-in lines).
fn fill_block(run: &mut Run, c: &mut Canvas, spec: &BlockSpec, report: &mut BlockReport) {
    let env = run.env;
    let r = content_rect(spec);
    let k = k_of(env, spec.base);
    let mut q = content::flow_queue(env, spec, k, r.w, r.h);
    run.with_dx(c, (k, 1), |dx| {
        pour::pour(dx, &mut q, (r.x, r.y, r.w), r.y + r.h, false)
    });
    report.placed = 0;
}

/// "full text on page N" notes of features shown as a summary.
fn resolve_refs(run: &mut Run) {
    let o = &run.env.o.lopts;
    for r in std::mem::take(&mut run.refs) {
        let Some(&(_, at)) = run.landed.iter().find(|(n, _)| *n == r.n) else {
            continue;
        };
        let Some(page) = run.pages.get_mut(r.page) else {
            continue;
        };
        let mut c = Canvas::new(Palette::new(o.ink), f32::MAX);
        let t = Txt::new(5.8, Style::SansItalic, c.pal.ink2).align(Align::End);
        c.put(
            r.x_right,
            r.base,
            &t,
            &format!("full text on page {}", at + 1),
        );
        page.ops.extend(c.ops);
    }
}
