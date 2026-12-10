//! Design art as inline SVG for the HTML preview (spec §13: the preview draws the same display
//! list as the PDF). One [`PageOp::DesignArt`] becomes one `<g>` in page points with the layer's
//! opacity on the group, so overlapping fills inside a layer do not darken (as in the PDF).

use std::fmt::Write as _;

use crate::pdf::PageOp;
use crate::pdf_art::{ArtForm, FormPlacement};
use crate::pdf_draw::{Paint, Path, Seg};

pub(crate) fn hex(c: crate::pdf_draw::Rgb) -> String {
    let b = |v: f32| (v * 255.0).round().clamp(0.0, 255.0) as u8;
    format!("#{:02X}{:02X}{:02X}", b(c.0), b(c.1), b(c.2))
}

pub(crate) fn d_attr(path: &Path) -> String {
    let t = path.transform;
    let mut d = String::new();
    let p = |x: f32, y: f32| {
        let (x, y) = t.apply(x, y);
        format!("{} {}", num(x), num(y))
    };
    for seg in path.segs.iter() {
        let _ = match *seg {
            Seg::Move(x, y) => write!(d, "M{}", p(x, y)),
            Seg::Line(x, y) => write!(d, "L{}", p(x, y)),
            Seg::Cubic(a, b, c, e, x, y) => write!(d, "C{} {} {}", p(a, b), p(c, e), p(x, y)),
            Seg::Close => write!(d, "Z"),
        };
    }
    d
}

/// Number with at most two decimals and no trailing zeros (`1.5`, `12`, `-0.25`).
pub(crate) fn num(v: f32) -> String {
    let s = format!("{v:.2}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" {
        "0".to_string()
    } else {
        s.to_string()
    }
}

/// Paint attributes mirroring the PDF writer's `paint_path`: fill then stroke, the opacity on
/// each (an ExtGState sets `ca` and `CA`), round caps and joins only when asked.
pub(crate) fn paint_attrs(paint: &Paint) -> String {
    let mut a = String::new();
    match paint.fill {
        Some(f) => {
            let _ = write!(a, " fill=\"{}\"", hex(f));
            if paint.even_odd {
                a.push_str(" fill-rule=\"evenodd\"");
            }
            if paint.opacity < 1.0 {
                let _ = write!(a, " fill-opacity=\"{:.3}\"", paint.opacity);
            }
        }
        None => a.push_str(" fill=\"none\""),
    }
    if let Some(s) = paint.stroke {
        let _ = write!(
            a,
            " stroke=\"{}\" stroke-width=\"{}\"",
            hex(s),
            num(paint.width)
        );
        if paint.round {
            a.push_str(" stroke-linecap=\"round\" stroke-linejoin=\"round\"");
        }
        if let Some([on, off]) = paint.dash {
            let _ = write!(a, " stroke-dasharray=\"{} {}\"", num(on), num(off));
        }
        if paint.opacity < 1.0 {
            let _ = write!(a, " stroke-opacity=\"{:.3}\"", paint.opacity);
        }
    }
    a
}

/// One painted path (nothing when the paint has neither fill nor stroke, as in the PDF).
pub(crate) fn path_svg(out: &mut String, path: &Path, paint: &Paint) {
    if paint.fill.is_none() && paint.stroke.is_none() {
        return;
    }
    let _ = write!(out, "<path d=\"{}\"{}/>", d_attr(path), paint_attrs(paint));
}

/// A short stable id for `form` (clip paths and patterns need one).
pub(crate) fn form_id(form: &ArtForm) -> String {
    // FNV-1a over the key: stable across runs and platforms.
    let h = form.key.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    });
    format!("da{h:016x}")
}

fn form_svg(out: &mut String, form: &ArtForm) {
    let id = form_id(form);
    let clip = form.clip.map(|(x, y, w, h)| {
        let _ = write!(
            out,
            "<defs><clipPath id=\"{id}c\"><rect x=\"{x:.2}\" y=\"{y:.2}\" width=\"{w:.2}\" height=\"{h:.2}\"/></clipPath></defs>"
        );
        format!(" clip-path=\"url(#{id}c)\"")
    });
    let _ = write!(out, "<g{}>", clip.unwrap_or_default());
    for (path, paint) in &form.paths {
        path_svg(out, path, paint);
    }
    if let Some(t) = &form.tile {
        let _ = write!(
            out,
            "<defs><pattern id=\"{id}p\" width=\"{:.2}\" height=\"{:.2}\" patternUnits=\"userSpaceOnUse\">",
            t.w, t.h
        );
        for (path, paint) in &t.paths {
            path_svg(out, path, paint);
        }
        let (x, y, w, h) = t.area;
        let _ = write!(
            out,
            "</pattern></defs><rect x=\"{x:.2}\" y=\"{y:.2}\" width=\"{w:.2}\" height=\"{h:.2}\" fill=\"url(#{id}p)\"/>"
        );
    }
    out.push_str("</g>");
}

/// SVG markup (page points, y down) of a design art op, for an `<svg>` covering the page.
/// `None` for any other op.
#[cfg_attr(not(test), allow(dead_code))] // the emitter reuses forms through `placement_use`
pub(crate) fn placement_svg(op: &PageOp) -> Option<String> {
    let PageOp::DesignArt(FormPlacement {
        form,
        x,
        y,
        sx,
        sy,
        alpha,
    }) = op
    else {
        return None;
    };
    let mut out = format!(
        "<g transform=\"matrix({sx:.4} 0 0 {sy:.4} {x:.2} {y:.2})\" opacity=\"{alpha:.3}\">"
    );
    form_svg(&mut out, form);
    out.push_str("</g>");
    Some(out)
}

/// The reusable definition of `form` (one per document): a `<g>` with the form's id, for
/// [`placement_use`] to reference.
pub(crate) fn form_def(form: &ArtForm) -> String {
    let mut out = format!("<g id=\"{}\">", form_id(form));
    form_svg(&mut out, form);
    out.push_str("</g>");
    out
}

/// A design art op as a `<use>` of its form's definition ([`form_def`]), with the layer's
/// opacity on the use (a group, as the PDF's transparency group). `None` for any other op.
pub(crate) fn placement_use(op: &PageOp) -> Option<(&ArtForm, String)> {
    let PageOp::DesignArt(FormPlacement {
        form,
        x,
        y,
        sx,
        sy,
        alpha,
    }) = op
    else {
        return None;
    };
    let use_el = format!(
        "<use href=\"#{}\" transform=\"matrix({sx:.4} 0 0 {sy:.4} {} {})\" opacity=\"{alpha:.3}\"/>",
        form_id(form),
        num(*x),
        num(*y)
    );
    Some((form, use_el))
}
