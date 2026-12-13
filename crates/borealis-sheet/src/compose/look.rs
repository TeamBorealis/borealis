//! The look of composed pages (spec §9.8-§9.10). The drawers the composer reuses paint today's
//! art and gold; a finished page is restyled here, op by op, so today's renderer stays as it is:
//!
//! - **A design:** today's divider becomes the design's ornament, the ability sigils and heading
//!   stars its versions, today's gold its accent (grey to accent over 0-15), and the header gets
//!   the class sigil next to the name. The general design at 45 or more gives today's exact ops.
//! - **Classic:** pure black on white, no art at all: art and heading marks are dropped, every
//!   colour turns black and light tints are left out (§9.10).

use crate::art::{self, ArtId, ArtSet};
use crate::design::{self, ResolvedDesign};
use crate::fonts::{text_width, Style};
use crate::layout::grid::Palette;
use crate::model_ids as id;
use crate::pdf::PageOp;
use crate::pdf_draw::{Paint, Path, Rgb, Seg};
use crate::pdf_form::{FieldKind, FormField};

const BLACK: Rgb = (0.0, 0.0, 0.0);
const WHITE: Rgb = (1.0, 1.0, 1.0);
/// A fill this light is a tint: Classic leaves it out (no fills, §9.10).
const TINT_LIGHTNESS: f32 = 0.8;
/// Today's heading star radius (`Canvas::heading`).
const STAR_R: f32 = 2.4;
/// The class sigil next to the name of the full header: it sits in the gap the header keeps
/// between the name and the meta cells (24 pt).
const HEADER_SIGIL: f32 = 22.0;
/// The slim header's name size and the sigil beside it.
const SLIM_NAME_SIZE: f32 = 14.0;
const SLIM_SIGIL: f32 = 9.0;

/// How a page is restyled.
#[derive(Clone, Copy)]
pub(crate) enum Look<'a> {
    Classic,
    Design {
        d: &'a ResolvedDesign,
        amount: u8,
        ink: bool,
    },
}

/// The restyled ops of a finished page.
pub(crate) fn finish(ops: Vec<PageOp>, look: Look<'_>, ink: bool) -> Vec<PageOp> {
    let pal = Palette::new(ink);
    let mut out = Vec::with_capacity(ops.len());
    let mut prev_h1 = false;
    for op in ops {
        let h1 = matches!(op, PageOp::Leaf { tag: "H1", .. });
        match look {
            Look::Classic => {
                if let Some(op) = classic(op, pal.gold) {
                    out.push(op);
                }
            }
            Look::Design { d, amount, ink } => {
                let extra = header_sigil(&op, prev_h1, d, amount, ink);
                out.extend(designed(op, (d, amount, ink), pal.gold));
                out.extend(extra);
            }
        }
        prev_h1 = h1;
    }
    out
}

/// Size of the class sigil in a card's top-right corner, and its inset.
const CARD_SIGIL: f32 = 8.0;
const CARD_SIGIL_INSET: f32 = 4.0;

/// Whether `op` is a card outline as `Canvas::card` draws it (0.8 pt in the rule colour, round
/// corners, no fill).
fn card_outline(op: &PageOp, rule: Rgb) -> Option<super::geom::Bounds> {
    let PageOp::Path { path, paint } = op else {
        return None;
    };
    let rounded = path.segs.iter().any(|s| matches!(s, Seg::Cubic(..)));
    let outline =
        rounded && paint.fill.is_none() && paint.stroke == Some(rule) && paint.width == 0.8;
    outline.then(|| super::geom::op_bounds(op)).flatten()
}

/// The class sigil in the top-right corner of every card, where no text is (a long title keeps
/// its room). Empty for the general design.
pub(crate) fn card_sigils(
    ops: &[PageOp],
    d: &ResolvedDesign,
    amount: u8,
    ink: bool,
) -> Vec<PageOp> {
    use super::geom::Bounds;
    let rule = Palette::new(ink).rule;
    let texts: Vec<Bounds> = ops
        .iter()
        .filter(|op| matches!(op, PageOp::Text { .. }))
        .filter_map(super::geom::op_bounds)
        .collect();
    let free = |b: &Bounds| {
        texts
            .iter()
            .all(|t| t.x1 <= b.x0 || t.x0 >= b.x1 || t.y1 <= b.y0 || t.y0 >= b.y1)
    };
    ops.iter()
        .filter_map(|op| card_outline(op, rule))
        .filter_map(|card| {
            let x = card.x1 - CARD_SIGIL_INSET - CARD_SIGIL;
            let y = card.y0 + CARD_SIGIL_INSET;
            free(&Bounds::rect(x, y, CARD_SIGIL, CARD_SIGIL)).then_some((x, y))
        })
        .flat_map(|at| design::sigil(d, amount, ink, at, CARD_SIGIL))
        .collect()
}

/// Recolour card outlines (`Canvas::card`: 0.8 pt in the rule colour, round corners, no fill)
/// with the design's card outline tint.
pub(crate) fn tint_card_outlines(ops: &mut [PageOp], outline: Rgb, ink: bool) {
    let rule = Palette::new(ink).rule;
    for op in ops {
        if let PageOp::Path { path, paint } = op {
            let rounded = path.segs.iter().any(|s| matches!(s, Seg::Cubic(..)));
            if rounded && paint.fill.is_none() && paint.stroke == Some(rule) && paint.width == 0.8 {
                paint.stroke = Some(outline);
            }
        }
    }
}

fn is_piece(piece: &art::ArtPiece, id: ArtId) -> bool {
    [ArtSet::Colour, ArtSet::Ink]
        .into_iter()
        .any(|set| std::ptr::eq(piece, art::piece(set, id)))
}

const ABILITY_SIGILS: [(ArtId, &str); 6] = [
    (ArtId::SigilStr, "str"),
    (ArtId::SigilDex, "dex"),
    (ArtId::SigilCon, "con"),
    (ArtId::SigilInt, "int"),
    (ArtId::SigilWis, "wis"),
    (ArtId::SigilCha, "cha"),
];

/// The centre of today's heading star (`Canvas::four_star` at [`STAR_R`] in gold).
fn star_centre(path: &Path, paint: &Paint, gold: Rgb) -> Option<(f32, f32)> {
    if paint.fill != Some(gold) || paint.stroke.is_some() || path.segs.len() != 9 {
        return None;
    }
    let (Seg::Move(cx, top), Seg::Line(..), Seg::Line(right, cy)) =
        (path.segs[0], path.segs[1], path.segs[2])
    else {
        return None;
    };
    ((right - cx - STAR_R).abs() < 0.01 && (cy - top - STAR_R).abs() < 0.01).then_some((cx, cy))
}

fn designed(op: PageOp, (d, amount, ink): (&ResolvedDesign, u8, bool), gold: Rgb) -> Vec<PageOp> {
    let accent = design::accent_rgb(d, amount, ink);
    match op {
        PageOp::Art {
            piece, x, y, sx, ..
        } if is_piece(piece, ArtId::Divider) => ornament(d, amount, ink, piece, (x, y), sx),
        PageOp::Art {
            piece, x, y, sx, ..
        } => match ABILITY_SIGILS.iter().find(|(id, _)| is_piece(piece, *id)) {
            Some((_, key)) => design::ability_sigil(d, amount, ink, key, (x, y), sx),
            None => vec![op],
        },
        PageOp::Path { path, paint } => match star_centre(&path, &paint, gold) {
            Some(c) => design::heading_mark(d, amount, ink, c),
            None => vec![PageOp::Path {
                path,
                paint: swap_paint(paint, gold, accent),
            }],
        },
        PageOp::Rect {
            x,
            y,
            w,
            h,
            fill,
            stroke,
            width,
        } => {
            let swap = |c: Option<Rgb>| c.map(|c| if c == gold { accent } else { c });
            vec![PageOp::Rect {
                x,
                y,
                w,
                h,
                fill: swap(fill),
                stroke: swap(stroke),
                width,
            }]
        }
        PageOp::Field(f) => vec![PageOp::Field(recolour_field(f, |c| {
            if c == gold {
                accent
            } else {
                c
            }
        }))],
        op => vec![op],
    }
}

/// The design's divider ornament where today's sits: the general design's is today's piece at
/// the same place; a class ornament is centred on it at the same scale.
fn ornament(
    d: &ResolvedDesign,
    amount: u8,
    ink: bool,
    today: &art::ArtPiece,
    (x, y): (f32, f32),
    scale: f32,
) -> Vec<PageOp> {
    if d.is_general() {
        return design::ornament(d, amount, ink, (x, y), scale);
    }
    let Some(size) = design::ornament_size(d, ink) else {
        return Vec::new();
    };
    let at = (
        x + (today.width - size.width) * scale / 2.0,
        y + (today.height - size.height) * scale / 2.0,
    );
    design::ornament(d, amount, ink, at, scale)
}

fn swap_paint(paint: Paint, from: Rgb, to: Rgb) -> Paint {
    let swap = |c: Option<Rgb>| c.map(|c| if c == from { to } else { c });
    Paint {
        fill: swap(paint.fill),
        stroke: swap(paint.stroke),
        ..paint
    }
}

fn recolour_field(mut f: FormField, map: impl Fn(Rgb) -> Rgb) -> FormField {
    match &mut f.kind {
        FieldKind::Text(t) => t.color = map(t.color),
        FieldKind::Check(c) => c.color = map(c.color),
    }
    if let Some(frame) = &mut f.frame {
        frame.paint.stroke = frame.paint.stroke.map(&map);
        frame.paint.fill = frame.paint.fill.map(&map);
    }
    f
}

/// The class sigil beside the name: in the full header's gap after the name field, after the
/// slim header's name text. Empty for the general design.
fn header_sigil(
    op: &PageOp,
    after_h1: bool,
    d: &ResolvedDesign,
    amount: u8,
    ink: bool,
) -> Vec<PageOp> {
    match op {
        PageOp::Field(f) if f.name == id::CHAR_NAME => {
            let base = f.y + f.h / 1.3;
            design::sigil(
                d,
                amount,
                ink,
                (f.x + f.w + 1.0, base + 2.0 - HEADER_SIGIL),
                HEADER_SIGIL,
            )
        }
        PageOp::Text {
            x,
            y,
            size,
            style: Style::SerifBold,
            text,
            ..
        } if after_h1 && (*size - SLIM_NAME_SIZE).abs() < 0.01 => {
            let w = text_width(Style::SerifBold, text, *size);
            design::sigil(d, amount, ink, (x + w + 2.0, y + 2.5), SLIM_SIGIL)
        }
        _ => Vec::new(),
    }
}

fn lightness((r, g, b): Rgb) -> f32 {
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

/// Black ink, or `None` for paper and tints.
fn classic_fill(c: Rgb) -> Option<Rgb> {
    (lightness(c) <= TINT_LIGHTNESS).then_some(BLACK)
}

/// A white fill (a knock-out behind a mark) stays white; ink turns black; tints go.
fn keep_white_or_black(c: Rgb) -> Option<Rgb> {
    if c == WHITE {
        Some(c)
    } else {
        classic_fill(c)
    }
}

fn classic(op: PageOp, gold: Rgb) -> Option<PageOp> {
    match op {
        PageOp::Art { .. } | PageOp::DesignArt(_) => None,
        PageOp::Text {
            x,
            y,
            size,
            style,
            text,
            ..
        } => Some(PageOp::Text {
            x,
            y,
            size,
            style,
            color: BLACK,
            text,
        }),
        PageOp::Path { path, paint } => {
            if star_centre(&path, &paint, gold).is_some() {
                return None;
            }
            let fill = paint.fill.and_then(keep_white_or_black);
            let stroke = paint.stroke.map(|_| BLACK);
            (fill.is_some() || stroke.is_some()).then_some(PageOp::Path {
                path,
                paint: Paint {
                    fill,
                    stroke,
                    ..paint
                },
            })
        }
        PageOp::Line { .. } => Some(classic_line(op)),
        PageOp::Rect {
            x,
            y,
            w,
            h,
            fill,
            stroke,
            width,
        } => {
            let fill = fill.and_then(keep_white_or_black);
            let stroke = stroke.map(|_| BLACK);
            (fill.is_some() || stroke.is_some()).then_some(PageOp::Rect {
                x,
                y,
                w,
                h,
                fill,
                stroke,
                width,
            })
        }
        PageOp::Field(f) => {
            let mut f = recolour_field(f, |_| BLACK);
            if let Some(frame) = &mut f.frame {
                frame.paint.fill = None;
            }
            Some(PageOp::Field(f))
        }
        op => Some(op),
    }
}

fn classic_line(op: PageOp) -> PageOp {
    match op {
        PageOp::Line {
            x1,
            y1,
            x2,
            y2,
            width,
            ..
        } => PageOp::Line {
            x1,
            y1,
            x2,
            y2,
            color: BLACK,
            width,
        },
        op => op,
    }
}

#[cfg(test)]
#[path = "look_tests.rs"]
mod tests;
