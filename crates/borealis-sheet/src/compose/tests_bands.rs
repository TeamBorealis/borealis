//! Every ruled table row is its own band: its glyphs sit between the rule above it (the head's
//! rule for the first row) and its own rule, with clear paper on both sides, and the first row
//! drops from the head's rule exactly as far as the others drop from theirs.

use super::tests_text::{characters, composed, LAYOUTS};
use super::*;
use crate::fonts::{glyph, Style};
use crate::pdf::BASELINE;
use crate::pdf_form::{value_lines, FieldKind};
use crate::Paper;

/// Clear paper every glyph of a row keeps from the rules of its band, in points.
const CLEARANCE: f32 = 1.5;
/// How far the first row's drop from its rule may differ from another row's, in points.
const DROP_TOLERANCE: f32 = 0.5;
/// A rule spans the table when it is at least this share of the table's widest rule.
const SPAN_SHARE: f32 = 0.5;

/// One printed line of text: its style, where it starts, its baseline and how far its ink
/// reaches above and below.
#[derive(Debug, Clone)]
struct InkLine {
    text: String,
    style: Style,
    x: f32,
    base: f32,
    top: f32,
    bottom: f32,
}

/// The ink of `text` set in `style` at `size` on baseline `base` (each glyph's outline box).
fn ink(style: Style, size: f32, (x, base): (f32, f32), text: &str) -> Option<InkLine> {
    let mut reach: Option<(f32, f32)> = None;
    for g in text
        .chars()
        .filter(|c| !c.is_whitespace())
        .filter_map(|c| glyph(style, c))
    {
        let face = g.face;
        let Some(b) = face.parsed().glyph_bounding_box(ttf_parser::GlyphId(g.gid)) else {
            continue;
        };
        let k = size / face.units_per_em();
        let (top, bottom) = (base - f32::from(b.y_max) * k, base - f32::from(b.y_min) * k);
        reach = Some(reach.map_or((top, bottom), |(t, u)| (t.min(top), u.max(bottom))));
    }
    reach.map(|(top, bottom)| InkLine {
        text: text.to_string(),
        style,
        x,
        base,
        top,
        bottom,
    })
}

/// The printed lines of one op (a text run, or the lines a text field's value draws).
fn ink_lines(op: &PageOp) -> Vec<InkLine> {
    match op {
        PageOp::Text {
            x,
            y,
            size,
            style,
            text,
            ..
        } => ink(*style, *size, (*x, y + BASELINE * size), text)
            .into_iter()
            .collect(),
        PageOp::Field(f) => {
            let FieldKind::Text(t) = &f.kind else {
                return Vec::new();
            };
            if t.value.trim().is_empty() {
                return Vec::new();
            }
            value_lines(t, f.w, f.h)
                .0
                .iter()
                .filter_map(|l| ink(t.style, t.size, (f.x + l.x, f.y + l.base), &l.text))
                .collect()
        }
        _ => Vec::new(),
    }
}

/// The horizontal rules an op draws, with their lengths: a horizontal line, or the top and
/// bottom edges of a box (a spell level's band).
fn rules(op: &PageOp) -> Vec<(f32, f32)> {
    match op {
        PageOp::Line { x1, y1, x2, y2, .. } if (y1 - y2).abs() < 0.01 => {
            vec![(*y1, (x2 - x1).abs())]
        }
        PageOp::Rect { y, w, h, .. } => vec![(*y, *w), (y + h, *w)],
        _ => Vec::new(),
    }
}

/// One body row of a table (a `TR`, or a limited use's `LI`): its lines, and where the table's
/// rules stood when it started (its index into [`Table::rules`]).
#[derive(Debug, Default)]
struct Row {
    lines: Vec<InkLine>,
    start: usize,
    header: bool,
}

/// One table: its rows and every rule it draws, in drawing order.
#[derive(Debug, Default)]
struct Table {
    rows: Vec<Row>,
    rules: Vec<(f32, f32)>,
}

/// Every `Table` of a page.
fn tables(p: &PdfPage) -> Vec<Table> {
    let mut out: Vec<Table> = Vec::new();
    let mut table: Option<Table> = None;
    let mut depth = 0usize;
    let mut row: Option<(usize, Row)> = None;
    for op in &p.ops {
        match op {
            PageOp::Group("Table") if table.is_none() => {
                table = Some(Table::default());
                depth = 1;
            }
            PageOp::Group(tag) if table.is_some() => {
                depth += 1;
                // A row is a `TR`, or an `LI` of a list set as a table (the limited uses).
                if matches!(*tag, "TR" | "LI") && row.is_none() {
                    let start = table.as_ref().map_or(0, |t| t.rules.len());
                    row = Some((
                        depth,
                        Row {
                            start,
                            ..Row::default()
                        },
                    ));
                }
            }
            PageOp::GroupEnd if table.is_some() => {
                if row.as_ref().is_some_and(|(d, _)| *d == depth) {
                    if let (Some((_, r)), Some(t)) = (row.take(), table.as_mut()) {
                        t.rows.push(r);
                    }
                }
                depth -= 1;
                if depth == 0 {
                    out.extend(table.take());
                }
            }
            PageOp::Leaf { tag: "TH", .. } => {
                if let Some((_, r)) = row.as_mut() {
                    r.header = true;
                }
            }
            _ => {
                let ruled = rules(op);
                if let Some(t) = table.as_mut() {
                    t.rules.extend(ruled.iter().copied());
                }
                if let (Some((_, r)), true) = (row.as_mut(), ruled.is_empty()) {
                    r.lines.extend(ink_lines(op));
                }
            }
        }
    }
    out
}

/// A ruled body row's band (the rule above it, the rule under it), its first baseline and its
/// kind (the style of its first cell: a spell level's band and a spell are different rows).
#[derive(Debug)]
struct Band<'a> {
    top: f32,
    bottom: f32,
    first: f32,
    kind: Style,
    lines: &'a [InkLine],
}

/// The bands of a table's body rows. A row's band runs from the rule the row above drew (or the
/// head's) to the first one below that drawn from its start to the next row's (its own, inside
/// its group or just after it). A row with nothing printed, one that draws no rule of its own, or
/// one under a row without a rule (a Classic list's lines are unruled) is not banded.
fn bands(t: &Table) -> Vec<Band<'_>> {
    let widest = t.rules.iter().map(|l| l.1).fold(0.0, f32::max);
    let spans = |l: &&(f32, f32)| l.1 >= widest * SPAN_SHARE;
    let ends: Vec<usize> = t
        .rows
        .iter()
        .skip(1)
        .map(|r| r.start)
        .chain([t.rules.len()])
        .collect();
    let begins: Vec<usize> = [0]
        .into_iter()
        .chain(t.rows.iter().map(|r| r.start))
        .collect();
    t.rows
        .iter()
        .zip(ends)
        .zip(begins)
        .filter(|((r, _), _)| !r.header && !r.lines.is_empty())
        .filter_map(|((r, end), begin)| {
            let top = t.rules[begin..r.start].iter().rev().find(spans)?.0;
            let bottom = t.rules[r.start..end.max(r.start)]
                .iter()
                .filter(spans)
                .map(|l| l.0)
                .find(|&y| y > top + 0.5)?;
            let first = r.lines.iter().map(|l| l.base).reduce(f32::min)?;
            let kind = r
                .lines
                .iter()
                .filter(|l| (l.base - first).abs() < DROP_TOLERANCE)
                .min_by(|a, b| a.x.total_cmp(&b.x))?
                .style;
            Some(Band {
                top,
                bottom,
                first,
                kind,
                lines: &r.lines,
            })
        })
        .collect()
}

/// What is wrong with the bands of one table.
fn band_problems(t: &Table) -> Vec<String> {
    let mut out = Vec::new();
    let bands = bands(t);
    for (i, b) in bands.iter().enumerate() {
        for l in b.lines {
            if l.top < b.top + CLEARANCE {
                out.push(format!(
                    "row {} {:?}: ink {:.2} pt under the rule above",
                    i + 1,
                    l.text,
                    l.top - b.top
                ));
            }
            if l.bottom > b.bottom - CLEARANCE {
                out.push(format!(
                    "row {} {:?}: ink {:.2} pt over its own rule",
                    i + 1,
                    l.text,
                    b.bottom - l.bottom
                ));
            }
        }
    }
    // The first row of each kind drops from the head's rule (or the row above) as far as the
    // others of its kind drop from theirs.
    for (i, b) in bands.iter().enumerate() {
        let Some(first) = bands.iter().find(|f| f.kind == b.kind) else {
            continue;
        };
        let (drop, other) = (first.first - first.top, b.first - b.top);
        if (other - drop).abs() > DROP_TOLERANCE {
            out.push(format!(
                "row {} ({:?}) drops {other:.2} pt from its rule, the first such row {drop:.2}",
                i + 1,
                b.kind
            ));
        }
    }
    out
}

/// The table rows of every built-in layout, test character and paper.
fn all_problems() -> (usize, Vec<String>) {
    let (mut banded, mut problems) = (0, Vec::new());
    for (name, d) in characters() {
        for id in LAYOUTS {
            for paper in [Paper::Letter, Paper::A4] {
                let c = composed(&d, id, paper);
                for (n, p) in c.pages.iter().enumerate() {
                    if !matches!(c.kinds.get(n), Some(PageKind::Designed(_))) {
                        continue;
                    }
                    for t in tables(p) {
                        banded += bands(&t).len();
                        for s in band_problems(&t) {
                            problems.push(format!("{name} {id} {paper:?} page {}: {s}", n + 1));
                        }
                    }
                }
            }
        }
    }
    (banded, problems)
}

#[test]
fn every_table_row_keeps_its_ink_inside_its_band() {
    let (banded, problems) = all_problems();
    assert!(banded > 0, "no ruled table rows found");
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// Seraphine's attack table: two rows with a second line (Dagger's off-hand damage, Fire Bolt's
/// class) among one-line rows. Each row starts the same way and only grows by its second line.
#[test]
fn seraphine_attack_rows_share_their_top_padding_and_grow_by_their_second_line() {
    let d = crate::model_fixtures_demo::seraphine_2024();
    for paper in [Paper::Letter, Paper::A4] {
        let c = composed(&d, "builtin:borealis", paper);
        let attacks: Vec<Table> = c
            .pages
            .iter()
            .flat_map(tables)
            .filter(|t| {
                t.rows
                    .iter()
                    .flat_map(|r| &r.lines)
                    .any(|l| l.text.contains("Off-hand"))
            })
            .collect();
        assert_eq!(attacks.len(), 1, "{paper:?}: one attack table");
        let bands = bands(&attacks[0]);
        assert!(bands.len() >= 4, "{paper:?}: {bands:#?}");
        let one_line = |b: &Band| {
            let mut bases: Vec<f32> = b.lines.iter().map(|l| l.base).collect();
            bases.sort_by(f32::total_cmp);
            bases.dedup_by(|a, b| (*a - *b).abs() < 0.5);
            bases.len() == 1
        };
        let tall: Vec<&Band> = bands.iter().filter(|b| !one_line(b)).collect();
        let short: Vec<&Band> = bands.iter().filter(|b| one_line(b)).collect();
        assert_eq!(
            tall.len(),
            2,
            "{paper:?}: Dagger and Fire Bolt have two lines"
        );
        let h = |b: &&Band| b.bottom - b.top;
        let base_h = h(&short[0]);
        for b in &short {
            assert!((h(b) - base_h).abs() < 0.01, "{paper:?}: {b:#?}");
        }
        for b in &tall {
            let second = b.lines.iter().map(|l| l.base).fold(f32::MIN, f32::max);
            let grown = h(b) - base_h;
            assert!(
                (grown - (second - b.first)).abs() < 0.01,
                "{paper:?}: a two-line row grows by its second line only: {b:#?}"
            );
        }
        assert!(band_problems(&attacks[0]).is_empty());
    }
}

/// `BOREALIS_BANDS_SAMPLE=/dir cargo test -p borealis-sheet bands_sample` writes Seraphine's
/// Borealis pages (Letter and A4) as PDFs, to look at the tables (`pdftoppm -r 200 -png`).
#[test]
fn bands_sample() {
    let Ok(dir) = std::env::var("BOREALIS_BANDS_SAMPLE") else {
        return;
    };
    std::fs::create_dir_all(&dir).expect("output folder");
    let d = crate::model_fixtures_demo::seraphine_2024();
    for (paper, tag) in [(Paper::Letter, "letter"), (Paper::A4, "a4")] {
        let c = composed(&d, "builtin:borealis", paper);
        let o = crate::SheetOptions {
            paper,
            ..super::tests::options()
        };
        let pdf = crate::layout::write(
            c.pages,
            Vec::new(),
            &d,
            &crate::sheet_render::layout_options(&o),
        );
        std::fs::write(format!("{dir}/seraphine-borealis-{tag}.pdf"), pdf).expect("writes");
    }
}
