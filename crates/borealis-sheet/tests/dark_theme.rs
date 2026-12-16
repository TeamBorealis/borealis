//! S17: the Dark sheet as files. Every page of the PDF starts with the dark page fill (margins
//! and card pages included), every glyph the PDF shows (page content, flattened values and the
//! widgets' appearance streams) stands at least 4.5:1 against the dark page, and every widget
//! types in the light ink over a transparent box (`/DA`, `/MK`). The HTML preview draws the same:
//! a dark page and only readable text colours.

mod common;

use borealis_sheet::{
    render_html_with, render_pdf_with, CardKinds, Paper, SheetContent, SheetEdition, SheetOptions,
    SheetTheme,
};
use lopdf::content::Content;
use lopdf::{Document, Object};

type Rgb = (f32, f32, f32);

/// The Dark palette's page (#21292D) and ink (#E6E6E6).
const PAGE: Rgb = (33.0 / 255.0, 41.0 / 255.0, 45.0 / 255.0);
const INK: Rgb = (230.0 / 255.0, 230.0 / 255.0, 230.0 / 255.0);
/// WCAG AA for body text.
const TEXT_CONTRAST: f32 = 4.5;
/// Operands carry three decimals.
const SAME: f32 = 0.004;

fn lin(v: f32) -> f32 {
    if v <= 0.039_28 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

fn contrast(a: Rgb, b: Rgb) -> f32 {
    let l = |c: Rgb| 0.2126 * lin(c.0) + 0.7152 * lin(c.1) + 0.0722 * lin(c.2);
    let (la, lb) = (l(a), l(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

fn same(a: Rgb, b: Rgb) -> bool {
    (a.0 - b.0).abs() < SAME && (a.1 - b.1).abs() < SAME && (a.2 - b.2).abs() < SAME
}

fn num(o: &Object) -> f32 {
    match o {
        Object::Integer(i) => *i as f32,
        Object::Real(r) => *r,
        _ => f32::NAN,
    }
}

fn options(paper: Paper, edition: SheetEdition, fillable: bool) -> SheetOptions {
    SheetOptions {
        theme: SheetTheme::Dark,
        paper,
        edition,
        form_fillable: fillable,
        cards: CardKinds {
            spell: true,
            item: true,
            attack: true,
            feature: true,
        },
        ..SheetOptions::default()
    }
}

/// Glyphs shown in a colour that does not read on the dark page; whether the stream's first
/// fill is the page (`page` is `Some(size)` for page content).
fn stream_problems(label: &str, bytes: &[u8], page: Option<(f32, f32)>) -> Vec<String> {
    let content = Content::decode(bytes).expect("content decodes");
    let mut fill: Rgb = (0.0, 0.0, 0.0);
    let mut stack = Vec::new();
    let mut rect = None;
    let mut first_fill = None;
    let mut out = Vec::new();
    for op in &content.operations {
        let v: Vec<f32> = op.operands.iter().map(num).collect();
        match op.operator.as_str() {
            "q" => stack.push(fill),
            "Q" => fill = stack.pop().unwrap_or(fill),
            "rg" if v.len() == 3 => fill = (v[0], v[1], v[2]),
            "g" if v.len() == 1 => fill = (v[0], v[0], v[0]),
            "re" if v.len() == 4 => rect = Some((v[2], v[3])),
            "f" | "F" | "f*" if first_fill.is_none() => first_fill = Some((fill, rect)),
            "Tj" | "TJ" | "'" | "\"" => {
                let r = contrast(fill, PAGE);
                if r < TEXT_CONTRAST {
                    out.push(format!("{label}: text in {fill:?} is {r:.2}:1"));
                }
            }
            _ => {}
        }
    }
    if let Some((w, h)) = page {
        let ok =
            matches!(first_fill, Some((c, Some((rw, rh)))) if same(c, PAGE) && rw >= w && rh >= h);
        if !ok {
            out.push(format!(
                "{label}: the page does not start dark ({first_fill:?})"
            ));
        }
    }
    out
}

fn widget_problems(label: &str, doc: &Document) -> (usize, Vec<String>) {
    let mut out = Vec::new();
    let mut widgets = 0;
    for (id, obj) in &doc.objects {
        let Ok(d) = obj.as_dict() else { continue };
        if !d
            .get(b"Subtype")
            .and_then(Object::as_name)
            .is_ok_and(|s| s == b"Widget")
        {
            continue;
        }
        widgets += 1;
        let at = format!("{label} widget {}", id.0);
        match d.get(b"MK").and_then(Object::as_dict) {
            Ok(mk) => {
                for key in [b"BG".as_slice(), b"BC".as_slice()] {
                    let empty = mk
                        .get(key)
                        .and_then(Object::as_array)
                        .is_ok_and(Vec::is_empty);
                    if !empty {
                        out.push(format!(
                            "{at}: /MK {} is not transparent",
                            String::from_utf8_lossy(key)
                        ));
                    }
                }
            }
            Err(_) => out.push(format!("{at}: no /MK")),
        }
        if d.get(b"FT")
            .and_then(Object::as_name)
            .is_ok_and(|s| s == b"Tx")
        {
            let da = d
                .get(b"DA")
                .and_then(Object::as_str)
                .map(|s| String::from_utf8_lossy(s).into_owned())
                .unwrap_or_default();
            let parts: Vec<&str> = da.split_whitespace().collect();
            let rgb = parts
                .iter()
                .position(|p| *p == "rg")
                .filter(|&i| i >= 3)
                .map(|i| {
                    let f = |s: &str| s.parse::<f32>().unwrap_or(f32::NAN);
                    (f(parts[i - 3]), f(parts[i - 2]), f(parts[i - 1]))
                });
            match rgb {
                Some(c) if contrast(c, PAGE) >= TEXT_CONTRAST => {}
                _ => out.push(format!("{at}: /DA {da:?} does not type in a light ink")),
            }
        }
    }
    (widgets, out)
}

fn pdf_problems(label: &str, pdf: &[u8], paper: Paper) -> (usize, Vec<String>) {
    let mut doc = Document::load_mem(pdf).expect("parses");
    doc.decompress();
    let mut out = Vec::new();
    for (n, id) in doc.get_pages() {
        let bytes = doc.get_page_content(id);
        out.extend(stream_problems(
            &format!("{label} p{n}"),
            &bytes,
            Some(paper.points()),
        ));
    }
    for (id, obj) in &doc.objects {
        let Ok(stream) = obj.as_stream() else {
            continue;
        };
        let form = stream
            .dict
            .get(b"Subtype")
            .and_then(Object::as_name)
            .is_ok_and(|s| s == b"Form");
        if form {
            out.extend(stream_problems(
                &format!("{label} xobject {}", id.0),
                &stream.content,
                None,
            ));
        }
    }
    let (widgets, w) = widget_problems(label, &doc);
    out.extend(w);
    (widgets, out)
}

/// `#rrggbb` to a colour.
fn hex(s: &str) -> Option<Rgb> {
    let v = u32::from_str_radix(s.get(1..7)?, 16).ok()?;
    let c = |shift: u32| ((v >> shift) & 0xff) as f32 / 255.0;
    Some((c(16), c(8), c(0)))
}

fn html_problems(label: &str, html: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut texts = 0;
    for chunk in html.split("<text ").skip(1) {
        let Some(head) = chunk.split('>').next() else {
            continue;
        };
        let Some(fill) = head
            .split("fill=\"")
            .nth(1)
            .and_then(|f| f.split('"').next())
        else {
            continue;
        };
        texts += 1;
        match hex(fill) {
            Some(c) if contrast(c, PAGE) >= TEXT_CONTRAST => {}
            _ => out.push(format!("{label}: HTML text in {fill}")),
        }
    }
    if texts == 0 {
        out.push(format!("{label}: no HTML text"));
    }
    let pages = html.matches("<section class=\"page").count();
    let filled =
        html.matches("fill=\"#21292D\"").count() + html.matches("fill=\"#21292d\"").count();
    if filled < pages {
        out.push(format!("{label}: {pages} pages, {filled} dark page fills"));
    }
    out
}

#[test]
fn the_dark_pdf_and_html_read_light_on_dark() {
    let fixtures = [
        ("wizard_2014", common::wizard_2014(), SheetEdition::Y2014),
        ("wizard_2024", common::wizard_2024(), SheetEdition::Y2024),
        ("cleric_2014", common::cleric_2014(), SheetEdition::Y2014),
    ];
    let mut found = Vec::new();
    for (name, (c, snap), edition) in &fixtures {
        for paper in [Paper::Letter, Paper::A4] {
            for fillable in [true, false] {
                let label = format!("{name} {paper:?} fillable={fillable}");
                let o = options(paper, *edition, fillable);
                let pdf = render_pdf_with(c, snap, &o, &SheetContent::default()).expect("renders");
                let (widgets, p) = pdf_problems(&label, &pdf, paper);
                found.extend(p);
                if fillable && widgets == 0 {
                    found.push(format!("{label}: no widgets"));
                }
            }
            let o = options(paper, *edition, true);
            let html = render_html_with(c, snap, &o, &SheetContent::default()).expect("renders");
            found.extend(html_problems(&format!("{name} {paper:?} html"), &html));
        }
    }
    found.dedup();
    assert!(
        found.is_empty(),
        "{} problems:\n{}",
        found.len(),
        found.join("\n")
    );
    // The test's palette is the engine's.
    assert!(contrast(INK, PAGE) > 11.0);
}
