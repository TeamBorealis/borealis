//! Display-list geometry for the composer: moving drawn ops and measuring what they cover.

use crate::fonts::text_width;
use crate::pdf::PageOp;
use crate::pdf_draw::{Path, Seg, Transform};

/// How far drawing may stray past a box edge before it counts as outside (hairlines, rounding).
pub(crate) const EDGE_TOLERANCE: f32 = 0.75;

/// An axis-aligned box `x0..x1` by `y0..y1` in page points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Bounds {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
}

impl Bounds {
    /// The box `(x, y, w, h)`; a negative size is kept as given, so [`Bounds::is_sane`] catches it.
    pub fn rect(x: f32, y: f32, w: f32, h: f32) -> Bounds {
        Bounds {
            x0: x,
            y0: y,
            x1: x + w,
            y1: y + h,
        }
    }

    fn join(self, o: Bounds) -> Bounds {
        Bounds {
            x0: self.x0.min(o.x0),
            y0: self.y0.min(o.y0),
            x1: self.x1.max(o.x1),
            y1: self.y1.max(o.y1),
        }
    }

    /// Whether the box has no negative extent.
    pub fn is_sane(&self) -> bool {
        self.x1 >= self.x0 && self.y1 >= self.y0
    }

    /// Whether this box lies inside `outer` (with [`EDGE_TOLERANCE`]).
    pub fn within(&self, outer: &Bounds) -> bool {
        self.x0 >= outer.x0 - EDGE_TOLERANCE
            && self.y0 >= outer.y0 - EDGE_TOLERANCE
            && self.x1 <= outer.x1 + EDGE_TOLERANCE
            && self.y1 <= outer.y1 + EDGE_TOLERANCE
    }
}

/// Move every op by `(dx, dy)`.
pub(crate) fn translate(ops: &mut [PageOp], dx: f32, dy: f32) {
    let shift = Transform::place(dx, dy, 1.0, 1.0);
    for op in ops {
        match op {
            PageOp::Text { x, y, .. }
            | PageOp::Rect { x, y, .. }
            | PageOp::Image { x, y, .. }
            | PageOp::Art { x, y, .. } => {
                *x += dx;
                *y += dy;
            }
            PageOp::Line { x1, y1, x2, y2, .. } => {
                *x1 += dx;
                *x2 += dx;
                *y1 += dy;
                *y2 += dy;
            }
            PageOp::Path { path, .. } | PageOp::Clip { path, .. } => {
                path.transform = shift.then_after(path.transform);
            }
            PageOp::Field(f) => {
                f.x += dx;
                f.y += dy;
            }
            _ => {}
        }
    }
}

fn path_bounds(path: &Path) -> Option<Bounds> {
    let t = path.transform;
    let mut out: Option<Bounds> = None;
    let mut add = |x: f32, y: f32| {
        let (px, py) = t.apply(x, y);
        let b = Bounds::rect(px, py, 0.0, 0.0);
        out = Some(out.map_or(b, |o| o.join(b)));
    };
    for seg in path.segs.iter() {
        match *seg {
            Seg::Move(x, y) | Seg::Line(x, y) => add(x, y),
            Seg::Cubic(a, b, c, d, e, f) => {
                add(a, b);
                add(c, d);
                add(e, f);
            }
            Seg::Close => {}
        }
    }
    out
}

/// The box one op covers (`None` for markers, graphics state and art pieces, which are
/// decoration placed by the chrome).
pub(crate) fn op_bounds(op: &PageOp) -> Option<Bounds> {
    match op {
        PageOp::Text {
            x,
            y,
            size,
            style,
            text,
            ..
        } => Some(Bounds::rect(*x, *y, text_width(*style, text, *size), *size)),
        PageOp::Rect { x, y, w, h, .. } | PageOp::Image { x, y, w, h, .. } => {
            Some(Bounds::rect(*x, *y, *w, *h))
        }
        PageOp::Line { x1, y1, x2, y2, .. } => Some(Bounds {
            x0: x1.min(*x2),
            y0: y1.min(*y2),
            x1: x1.max(*x2),
            y1: y1.max(*y2),
        }),
        PageOp::Path { path, .. } => path_bounds(path),
        PageOp::Field(f) => Some(Bounds::rect(f.x, f.y, f.w, f.h)),
        _ => None,
    }
}

/// What a run of ops covers; `Err` when some op has a negative extent (a drawer was given less
/// room than it can draw in).
pub(crate) fn bounds(ops: &[PageOp]) -> Result<Option<Bounds>, ()> {
    let mut out: Option<Bounds> = None;
    for op in ops {
        if let Some(b) = op_bounds(op) {
            if !b.is_sane() {
                return Err(());
            }
            out = Some(out.map_or(b, |o| o.join(b)));
        }
    }
    Ok(out)
}

/// Where a field's value prints: the text of a one-line text field (its alignment, padding and
/// baseline), the box of a multi-line one; `None` for an empty value or a check box.
pub(crate) fn field_text_bounds(f: &crate::pdf_form::FormField) -> Option<Bounds> {
    use crate::pdf_form::{FieldKind, TextAlign};
    let FieldKind::Text(t) = &f.kind else {
        return None;
    };
    if t.value.trim().is_empty() {
        return None;
    }
    if t.multiline {
        return Some(Bounds::rect(f.x, f.y, f.w, f.h));
    }
    let w = text_width(t.style, &t.value, t.size);
    let x = match t.align {
        TextAlign::Start => f.x + t.pad,
        TextAlign::Center => f.x + (f.w - w) / 2.0,
        TextAlign::End => f.x + f.w - t.pad - w,
    };
    let base = f.y + t.baseline.unwrap_or((f.h + CAP_HEIGHT * t.size) / 2.0);
    Some(Bounds::rect(
        x,
        base - crate::pdf::BASELINE * t.size,
        w,
        t.size,
    ))
}

/// Cap height of the sheet fonts, as a share of the size (a one-line field centres it).
const CAP_HEIGHT: f32 = 0.7;
