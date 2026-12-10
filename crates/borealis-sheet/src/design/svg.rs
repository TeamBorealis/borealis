//! Design art as inline SVG for the HTML preview (spec §13: the preview draws the same display
//! list as the PDF). One [`PageOp::DesignArt`] becomes one `<g>` in page points with the layer's
//! opacity on the group, so overlapping fills inside a layer do not darken (as in the PDF).

use std::fmt::Write as _;

use crate::pdf::PageOp;
use crate::pdf_art::{ArtForm, FormPlacement};
use crate::pdf_draw::{Paint, Path, Seg};

fn hex(c: crate::pdf_draw::Rgb) -> String {
    let b = |v: f32| (v * 255.0).round().clamp(0.0, 255.0) as u8;
    format!("#{:02X}{:02X}{:02X}", b(c.0), b(c.1), b(c.2))
}

fn d_attr(path: &Path) -> String {
    let t = path.transform;
    let mut d = String::new();
    let p = |x: f32, y: f32| {
        let (x, y) = t.apply(x, y);
        format!("{x:.2} {y:.2}")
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

fn path_svg(out: &mut String, path: &Path, paint: &Paint) {
    let opacity = if paint.opacity < 1.0 {
        format!(" opacity=\"{:.3}\"", paint.opacity)
    } else {
        String::new()
    };
    let d = d_attr(path);
    let _ = match (paint.fill, paint.stroke) {
        (Some(f), _) => write!(out, "<path d=\"{d}\" fill=\"{}\"{opacity}/>", hex(f)),
        (None, Some(s)) => write!(
            out,
            "<path d=\"{d}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{:.2}\" stroke-linecap=\"round\" stroke-linejoin=\"round\"{opacity}/>",
            hex(s),
            paint.width
        ),
        (None, None) => Ok(()),
    };
}

/// A short stable id for `form` (clip paths and patterns need one).
fn form_id(form: &ArtForm) -> String {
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
