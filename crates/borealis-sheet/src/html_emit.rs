//! The HTML emitter (#87, spec §13, milestone M4): the composed display list (the same
//! [`PdfPage`] ops the PDF writer serialises) as a self-contained HTML document.
//!
//! Each page is a paper-sized `<section>` holding one SVG in page points, so every op lands
//! exactly where the PDF puts it: text as `<text>` at its baseline in the embedded Noto subsets
//! ([`crate::html_emit_fonts`]), rules, boxes and paths as SVG shapes, form fields as groups
//! carrying `data-field` with their printed value, pictures as data URIs, and art pieces and
//! design layers as definitions written once per document and placed with `<use>`. Line breaking
//! and fitting were decided by the composer; the HTML only places. Structure markers become cheap
//! equivalents: headings carry `role="heading"`, tables and lists their ARIA roles, page
//! furniture `aria-hidden`. Every string from the character or the layout is escaped.

use crate::art::ArtPiece;
use crate::design::svg::{hex, num, path_svg};
use crate::fonts::Style;
use crate::html_emit_fonts::{style_class, FontUse};
use crate::image::{PdfImage, Samples};
use crate::pdf::{art_path_paint, snap_rule, PageOp, PdfPage, BASELINE};
use crate::pdf_draw::{Paint, Rgb};
use crate::pdf_form::{mark_shape, shape_path, value_lines, FieldKind, FormField};
use crate::Paper;
use std::collections::BTreeMap;
use std::fmt::Write as _;

/// One page to emit.
pub(crate) struct EmitPage<'a> {
    pub page: &'a PdfPage,
    /// Printed page number (1-based).
    pub number: usize,
    /// What the page is (`designed`, `continuation`, `cards`), for `data-kind`.
    pub kind: &'static str,
}

/// Document-wide settings.
pub(crate) struct EmitDoc<'a> {
    pub paper: Paper,
    /// BCP 47 language (anything unsafe falls back to `en`).
    pub lang: &'a str,
    /// Document title (escaped here).
    pub title: &'a str,
    /// The images [`PageOp::Image`] indexes.
    pub images: &'a [PdfImage],
}

/// Shared rules of the emitted document. Text draws with the embedded subsets only: no
/// kerning, ligatures or synthetic styles, so glyphs advance exactly as in the PDF.
const CSS: &str = "*{box-sizing:border-box}\
html{-webkit-print-color-adjust:exact;print-color-adjust:exact}\
body{margin:0;background:#8f8f8f}\
.desk{padding:16px 0}\
.page{position:relative;background:#fff;margin:0 auto 16px;box-shadow:0 2px 10px rgba(0,0,0,.35);overflow:hidden}\
.letter{width:612pt;height:792pt}.a4{width:595pt;height:842pt}\
.pg{position:absolute;left:0;top:0;width:100%;height:100%;display:block}image{image-orientation:none}\
text{white-space:pre;font-weight:400;font-style:normal;font-kerning:none;font-synthesis:none;\
font-variant-ligatures:none;font-feature-settings:\"kern\" 0,\"liga\" 0;text-rendering:geometricPrecision}\
@media print{body{background:none}.desk{padding:0}.page{margin:0;box-shadow:none;break-after:page}\
.page:last-child{break-after:auto}}";

/// Escape text for HTML content and attributes; control characters are dropped (a tab is a
/// space, as the PDF draws it).
pub(crate) fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            '\t' => out.push(' '),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out
}

/// Lang tags are restricted to ASCII letters, digits and `-`.
fn safe_lang(lang: &str) -> &str {
    let ok = !lang.is_empty()
        && lang.len() <= 35
        && lang.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    if ok {
        lang
    } else {
        "en"
    }
}

/// An element opened while walking a page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Open {
    /// A saved graphics state (no element of its own).
    Save,
    /// A `<g>` for a clip or an opacity (closed by the matching restore).
    State,
    /// A `<g>` for marked content (closed by [`PageOp::EndMarked`]).
    Marked,
    /// A `<g>` for a structure group (closed by [`PageOp::GroupEnd`]).
    Group,
}

/// Collected while the pages are written: what the head and the shared definitions need.
#[derive(Default)]
struct Emitter {
    fonts: FontUse,
    pieces: Vec<&'static ArtPiece>,
    forms: BTreeMap<String, String>,
    images: Vec<usize>,
    clips: usize,
    page_h: f32,
}

/// Emit `pages` as one complete HTML document.
pub(crate) fn emit_document(doc: &EmitDoc<'_>, pages: &[EmitPage<'_>]) -> String {
    let mut e = Emitter {
        page_h: doc.paper.points().1,
        ..Emitter::default()
    };
    let body: String = pages.iter().map(|p| e.page(doc.paper, p)).collect();
    let size = match doc.paper {
        Paper::Letter => "letter",
        Paper::A4 => "A4",
    };
    format!(
        "<!doctype html><html lang=\"{}\"><head><meta charset=\"utf-8\">\
         <meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; img-src data:; style-src 'unsafe-inline'; font-src data:\">\
         <meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>{}</title>\
         <style>@page{{size:{size};margin:0}}{}{CSS}</style></head>\
         <body class=\"sheet\">{}<div class=\"desk\">{body}</div></body></html>",
        safe_lang(doc.lang),
        esc(doc.title),
        e.fonts.css(),
        e.defs(doc.images),
    )
}

fn paper_class(paper: Paper) -> &'static str {
    match paper {
        Paper::Letter => "letter",
        Paper::A4 => "a4",
    }
}

/// `role` (and `aria-level`) of a structure tag, when it has a cheap equivalent.
fn role_of(tag: &str) -> Option<String> {
    let role = match tag {
        "H1" | "H2" | "H3" | "H4" | "H5" | "H6" => {
            return Some(format!(
                " role=\"heading\" aria-level=\"{}\"",
                tag.trim_start_matches('H')
            ))
        }
        "Table" => "table",
        "TR" => "row",
        "TH" => "columnheader",
        "TD" => "cell",
        "L" => "list",
        "LI" => "listitem",
        _ => return None,
    };
    Some(format!(" role=\"{role}\""))
}

impl Emitter {
    fn page(&mut self, paper: Paper, p: &EmitPage<'_>) -> String {
        let (w, h) = paper.points();
        let mut out = format!(
            "<section class=\"page {}\" data-page=\"{}\" data-kind=\"{}\" aria-label=\"Page {}\">\
             <svg class=\"pg\" viewBox=\"0 0 {} {}\" xmlns=\"http://www.w3.org/2000/svg\">",
            paper_class(paper),
            p.number,
            p.kind,
            p.number,
            num(w),
            num(h)
        );
        let mut stack: Vec<Open> = Vec::new();
        for op in &p.page.ops {
            self.op(&mut out, &mut stack, op);
        }
        for open in stack.into_iter().rev() {
            if open != Open::Save {
                out.push_str("</g>");
            }
        }
        out.push_str("</svg></section>");
        out
    }

    /// Close open elements down to (and including) the innermost `until`.
    fn close(out: &mut String, stack: &mut Vec<Open>, until: Open) {
        if !stack.contains(&until) {
            return;
        }
        while let Some(open) = stack.pop() {
            if open != Open::Save {
                out.push_str("</g>");
            }
            if open == until {
                break;
            }
        }
    }

    fn op(&mut self, out: &mut String, stack: &mut Vec<Open>, op: &PageOp) {
        match op {
            PageOp::Text {
                x,
                y,
                size,
                style,
                color,
                text,
            } => self.text(
                out,
                (*x, y + size * BASELINE),
                (*size, *style, *color),
                text,
            ),
            PageOp::Rect {
                x,
                y,
                w,
                h,
                fill,
                stroke,
                width,
            } => rect(out, (*x, *y, *w, *h), *fill, *stroke, *width),
            PageOp::Line {
                x1,
                y1,
                x2,
                y2,
                color,
                width,
            } => {
                let (ya, yb) = snap_rule(self.page_h, (*y1, *y2), *width);
                let _ = write!(
                    out,
                    "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{}\" stroke-width=\"{}\"/>",
                    num(*x1),
                    num(self.page_h - ya),
                    num(*x2),
                    num(self.page_h - yb),
                    hex(*color),
                    num(*width)
                );
            }
            PageOp::Path { path, paint } => path_svg(out, path, paint),
            PageOp::Image {
                x,
                y,
                w,
                h,
                index,
                alt,
            } => self.image(out, (*x, *y, *w, *h), *index, alt),
            PageOp::Art {
                piece,
                x,
                y,
                sx,
                sy,
            } => {
                let n = match self.pieces.iter().position(|q| std::ptr::eq(*q, *piece)) {
                    Some(n) => n,
                    None => {
                        self.pieces.push(piece);
                        self.pieces.len() - 1
                    }
                };
                let _ = write!(
                    out,
                    "<use href=\"#ap{n}\" transform=\"matrix({sx:.4} 0 0 {sy:.4} {} {})\"/>",
                    num(*x),
                    num(*y)
                );
            }
            PageOp::DesignArt(_) => {
                if let Some((form, use_el)) = crate::design::svg::placement_use(op) {
                    let id = crate::design::svg::form_id(form);
                    self.forms
                        .entry(id)
                        .or_insert_with(|| crate::design::svg::form_def(form));
                    out.push_str(&use_el);
                }
            }
            PageOp::Field(f) => self.field(out, f),
            PageOp::Save => stack.push(Open::Save),
            PageOp::Restore => Self::close(out, stack, Open::Save),
            PageOp::Clip { path, even_odd } => {
                let id = self.clips;
                self.clips += 1;
                let rule = if *even_odd {
                    " clip-rule=\"evenodd\""
                } else {
                    ""
                };
                let _ = write!(
                    out,
                    "<clipPath id=\"c{id}\"><path d=\"{}\"{rule}/></clipPath><g clip-path=\"url(#c{id})\">",
                    crate::design::svg::d_attr(path)
                );
                stack.push(Open::State);
            }
            PageOp::Opacity(a) => {
                let _ = write!(out, "<g opacity=\"{a:.3}\">");
                stack.push(Open::State);
            }
            PageOp::BeginArtifact => {
                out.push_str("<g aria-hidden=\"true\">");
                stack.push(Open::Marked);
            }
            PageOp::Leaf { tag, actual } => {
                let role = role_of(tag);
                let label = actual.as_deref().map(esc);
                match (role, label) {
                    (Some(r), Some(l)) => {
                        let _ = write!(out, "<g{r} aria-label=\"{l}\">");
                    }
                    (Some(r), None) => {
                        let _ = write!(out, "<g{r}>");
                    }
                    (None, Some(l)) => {
                        let _ = write!(out, "<g role=\"img\" aria-label=\"{l}\">");
                    }
                    (None, None) => out.push_str("<g>"),
                }
                stack.push(Open::Marked);
            }
            PageOp::BeginTag { .. } => {
                out.push_str("<g>");
                stack.push(Open::Marked);
            }
            PageOp::EndMarked => Self::close(out, stack, Open::Marked),
            PageOp::Group(tag) => {
                let _ = write!(out, "<g{}>", role_of(tag).unwrap_or_default());
                stack.push(Open::Group);
            }
            PageOp::GroupEnd => Self::close(out, stack, Open::Group),
        }
    }

    /// One line of text with its baseline at `(x, base)`.
    fn text(
        &mut self,
        out: &mut String,
        (x, base): (f32, f32),
        (size, style, color): (f32, Style, Rgb),
        text: &str,
    ) {
        if text.chars().all(|c| c.is_whitespace() || c.is_control()) {
            return;
        }
        self.fonts.record(style, text);
        let _ = write!(
            out,
            "<text x=\"{}\" y=\"{}\" font-size=\"{}\" class=\"{}\" fill=\"{}\">{}</text>",
            num(x),
            num(base),
            num(size),
            style_class(style),
            hex(color),
            esc(text)
        );
    }

    fn image(&mut self, out: &mut String, (x, y, w, h): (f32, f32, f32, f32), i: usize, alt: &str) {
        if !self.images.contains(&i) {
            self.images.push(i);
        }
        let _ = write!(
            out,
            "<use href=\"#im{i}\" transform=\"matrix({} 0 0 {} {} {})\" role=\"img\" aria-label=\"{}\"/>",
            num(w),
            num(h),
            num(x),
            num(y),
            esc(alt)
        );
    }

    /// A form field: its frame, then its printed value (a filled play field or a ticked box),
    /// clipped to the field as the PDF clips it.
    fn field(&mut self, out: &mut String, f: &FormField) {
        let _ = write!(out, "<g data-field=\"{}\">", esc(&f.name));
        if let Some(frame) = &f.frame {
            let path = shape_path(frame.shape, (f.x, f.y, f.w, f.h), frame.radius);
            path_svg(out, &path, &frame.paint);
        }
        let inner = match &f.kind {
            FieldKind::Text(t) if !t.value.trim().is_empty() => {
                let mut s = String::new();
                for line in value_lines(t, f.w, f.h).0 {
                    self.text(
                        &mut s,
                        (line.x, line.base),
                        (t.size, t.style, t.color),
                        &line.text,
                    );
                }
                s
            }
            FieldKind::Check(c) if c.checked => {
                let (path, paint) = mark_shape(c, f.w, f.h);
                let mut s = String::new();
                path_svg(&mut s, &path, &paint);
                s
            }
            _ => String::new(),
        };
        if !inner.is_empty() {
            let _ = write!(
                out,
                "<svg x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\">{inner}</svg>",
                num(f.x),
                num(f.y),
                num(f.w.max(0.0)),
                num(f.h.max(0.0))
            );
        }
        out.push_str("</g>");
    }

    /// The shared definitions: art pieces, design layers and pictures, each once.
    fn defs(&self, images: &[PdfImage]) -> String {
        let mut out = String::from(
            "<svg width=\"0\" height=\"0\" style=\"position:absolute\" aria-hidden=\"true\"><defs>",
        );
        for (n, piece) in self.pieces.iter().enumerate() {
            let _ = write!(out, "<g id=\"ap{n}\">");
            for p in piece.paths {
                let (path, paint) = art_path_paint(p, 1.0);
                path_svg(&mut out, &path, &paint);
            }
            out.push_str("</g>");
        }
        for def in self.forms.values() {
            out.push_str(def);
        }
        for &i in &self.images {
            if let Some(uri) = images.get(i).and_then(image_uri) {
                let _ = write!(
                    out,
                    "<image id=\"im{i}\" width=\"1\" height=\"1\" preserveAspectRatio=\"none\" href=\"{uri}\"/>"
                );
            }
        }
        out.push_str("</defs></svg>");
        out
    }
}

fn rect(
    out: &mut String,
    (x, y, w, h): (f32, f32, f32, f32),
    fill: Option<Rgb>,
    stroke: Option<Rgb>,
    width: f32,
) {
    let (x, w) = if w < 0.0 { (x + w, -w) } else { (x, w) };
    let (y, h) = if h < 0.0 { (y + h, -h) } else { (y, h) };
    let paint = Paint {
        fill,
        stroke,
        width,
        ..Paint::default()
    };
    if fill.is_none() && stroke.is_none() {
        return;
    }
    let _ = write!(
        out,
        "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"{}/>",
        num(x),
        num(y),
        num(w),
        num(h),
        crate::design::svg::paint_attrs(&paint)
    );
}

/// A picture as a data URI: JPEG as it is, decoded samples as PNG (alpha kept).
fn image_uri(img: &PdfImage) -> Option<String> {
    let (mime, bytes) = match img.samples {
        Samples::Jpeg => ("image/jpeg", img.data.clone()),
        Samples::Raw => ("image/png", png_bytes(img)?),
    };
    Some(format!(
        "data:{mime};base64,{}",
        crate::base64::encode(&bytes)
    ))
}

fn png_bytes(img: &PdfImage) -> Option<Vec<u8>> {
    let comps = usize::from(img.components.max(1));
    let (color, data) = match &img.alpha {
        None if comps == 1 => (png::ColorType::Grayscale, img.data.clone()),
        None => (png::ColorType::Rgb, img.data.clone()),
        Some(alpha) => {
            let interleaved = img
                .data
                .chunks(comps)
                .zip(alpha)
                .flat_map(|(px, a)| px.iter().copied().chain(std::iter::once(*a)))
                .collect();
            let color = if comps == 1 {
                png::ColorType::GrayscaleAlpha
            } else {
                png::ColorType::Rgba
            };
            (color, interleaved)
        }
    };
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, img.width, img.height);
        enc.set_color(color);
        enc.set_depth(png::BitDepth::Eight);
        let mut w = enc.write_header().ok()?;
        w.write_image_data(&data).ok()?;
    }
    Some(out)
}
