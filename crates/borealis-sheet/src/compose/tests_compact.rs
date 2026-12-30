//! The built-in Compact (one page) layout: every fixture character prints on exactly one page,
//! on Letter and A4, in colour and ink, in both editions, with nothing continued, moved whole,
//! cut or left out, and no block's text below the size the editor warns about (spec §7). The
//! compact arrangements print the same fields as the arrangements they stand in for.

use super::tests::{
    block, compose_opts, compose_with, data, fixtures, header, layout_of, options, page, texts,
};
use super::tests_props::check;
use super::*;
use crate::model_fixtures as fx;
use crate::pdf_form::FieldKind;
use crate::sheet_layout::{builtin_for, LayoutEdition, PageRole, PrintRule, TEXT_WARN_PT};
use crate::{Paper, SheetOptions, SheetTheme};
use std::collections::BTreeMap;

fn compact() -> Layout {
    builtin_for("builtin:compact", LayoutEdition::Any).expect("compact")
}

/// The fixture characters, the busy level-20 Cleric 10 / Wizard 10 (with the sample extras) and
/// an empty 2024 character.
fn characters() -> Vec<(&'static str, SheetData)> {
    let mut out = fixtures();
    out.push((
        "busy_caster_2014",
        fx::with_sample_extras(data(&fx::busy_caster_2014())),
    ));
    out.push(("empty_2024", data(&fx::empty_2024())));
    out
}

/// Compose options for `paper` and `theme` in the general design at today's art amount.
fn options_for(paper: Paper, theme: SheetTheme) -> ComposeOptions {
    let o = SheetOptions {
        paper,
        theme,
        ..options()
    };
    ComposeOptions {
        art: Some(ArtLook::new(crate::design::catalogue::general(), 45, false)),
        ..compose_opts(&o)
    }
}

/// Whether a value cut with an ellipsis is a feature summary that ends in one in the data (the
/// summary arrangement prints the summary as it is).
fn summary_as_written(d: &SheetData, value: &str) -> bool {
    let squash = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
    let value = squash(value);
    d.features
        .iter()
        .any(|f| squash(&f.summary).ends_with(&value))
}

/// Text runs, labels and field values that end in an ellipsis.
fn cut(d: &SheetData, pages: &[crate::pdf::PdfPage]) -> Vec<String> {
    pages
        .iter()
        .flat_map(|p| &p.ops)
        .filter_map(|op| match op {
            PageOp::Text { text, .. } => Some(text.clone()),
            PageOp::Leaf {
                actual: Some(t), ..
            } => Some(t.clone()),
            PageOp::Field(f) => match &f.kind {
                FieldKind::Text(t) => Some(t.value.clone()),
                FieldKind::Check(_) => None,
            },
            _ => None,
        })
        .filter(|s| s.contains('\u{2026}') && !summary_as_written(d, s))
        .collect()
}

#[test]
fn compact_prints_every_fixture_on_one_page_without_continuing_moving_or_cutting() {
    let l = compact();
    let mut problems = Vec::new();
    for (name, d) in characters() {
        for paper in [Paper::Letter, Paper::A4] {
            for theme in [SheetTheme::Colour, SheetTheme::Ink] {
                let at = format!("{name} {paper:?} {theme:?}");
                let c = compose(&d, &l, &options_for(paper, theme));
                if c.kinds != [PageKind::Designed(0)] {
                    problems.push(format!("{at}: pages {:?}", c.kinds));
                }
                for r in &c.blocks {
                    // The feature list goes on in its second block on the same page.
                    let elsewhere = r.continues_on.is_some_and(|to| to != r.page);
                    if r.printed_whole_on.is_some() || elsewhere {
                        problems.push(format!("{at}: {} does not fit: {r:?}", r.block_id));
                    }
                    if r.fitted_size < TEXT_WARN_PT - 0.01 {
                        problems.push(format!("{at}: {} at {} pt", r.block_id, r.fitted_size));
                    }
                    if !r.warnings.is_empty() {
                        problems.push(format!("{at}: {} {:?}", r.block_id, r.warnings));
                    }
                }
                if !c.not_on_sheet.is_empty() {
                    problems.push(format!("{at}: leaves out {:?}", c.not_on_sheet));
                }
                for s in cut(&d, &c.pages) {
                    problems.push(format!("{at}: cut {s:?}"));
                }
            }
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn compact_prints_every_value_of_every_fixture() {
    let l = compact();
    let mut problems = Vec::new();
    for (name, d) in characters() {
        for paper in [Paper::Letter, Paper::A4] {
            let at = format!("{name} {paper:?}");
            problems.extend(check(&at, &d, &l, &options_for(paper, SheetTheme::Colour)));
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// Every field a lone `kind` block in `arrangement` prints (name → value).
fn fields_of(d: &SheetData, kind: &str, arrangement: &str) -> BTreeMap<String, String> {
    let b = block("b".into(), kind, arrangement, (0, 3, 6, 30));
    let l = layout_of(vec![page(
        "p1",
        PageRole::Core,
        PrintRule::Always,
        vec![header("p1"), b],
    )]);
    let c = compose(d, &l, &compose_opts(&options()));
    let mut out = BTreeMap::new();
    let (mut depth, mut blocks) = (0usize, 0usize);
    for op in &c.pages[0].ops {
        match op {
            PageOp::Group(_) => {
                if depth == 0 {
                    blocks += 1;
                }
                depth += 1;
            }
            PageOp::GroupEnd => depth = depth.saturating_sub(1),
            // The header is the first block; only the second one's fields count.
            PageOp::Field(f) if depth > 0 && blocks == 2 => {
                let v = match &f.kind {
                    FieldKind::Text(t) => t.value.clone(),
                    FieldKind::Check(c) => c.checked.to_string(),
                };
                out.insert(f.name.clone(), v);
            }
            _ => {}
        }
    }
    out
}

#[test]
fn the_compact_arrangements_print_the_fields_of_the_row_arrangements() {
    for (name, d) in characters() {
        for (kind, row, compact) in [("slots", "row", "compact"), ("coins", "row", "strip")] {
            let a = fields_of(&d, kind, row);
            let b = fields_of(&d, kind, compact);
            let names = |m: &BTreeMap<String, String>| m.keys().cloned().collect::<Vec<_>>();
            assert_eq!(names(&a), names(&b), "{name}: {kind} {compact} fields");
            for (field, v) in &a {
                // The row arrangement's strip may cut a long value; the compact one does not.
                let w = &b[field];
                let stem = v.trim_end_matches('\u{2026}');
                assert!(
                    v == w || (v.ends_with('\u{2026}') && w.starts_with(stem)),
                    "{name}: {field} {v:?} / {w:?}"
                );
            }
        }
    }
}

#[test]
fn spells_by_level_name_each_caster_and_lead_each_level() {
    let d = data(&fx::cleric_wizard_2014());
    let b = block("b".into(), "spells", "by-level", (0, 3, 6, 40));
    let l = layout_of(vec![page(
        "p1",
        PageRole::Core,
        PrintRule::Always,
        vec![header("p1"), b],
    )]);
    let c = compose_with(&d, &l);
    let shown = texts(&c.pages);
    assert!(shown.iter().any(|t| t == "Cantrips & spells"), "{shown:?}");
    for k in &d.spellcasting.casters {
        assert!(shown.contains(&k.class), "{}: {shown:?}", k.class);
    }
    assert_eq!(
        shown.iter().filter(|t| *t == "spells").count(),
        d.spellcasting.casters.len()
    );
    // The names of a level start beside it, on its line.
    let runs: Vec<(f32, f32, f32, &str)> = c.pages[0]
        .ops
        .iter()
        .filter_map(|op| match op {
            PageOp::Text {
                x, y, size, text, ..
            } => Some((*x, *y, *size, text.as_str())),
            _ => None,
        })
        .collect();
    let i = runs
        .iter()
        .position(|r| r.3 == "Cantrips")
        .expect("cantrips");
    let (lx, ly, ls, _) = runs[i];
    let (nx, ny, ns, names) = runs[i + 1];
    let base = |y: f32, size: f32| y + crate::pdf::BASELINE * size;
    assert!(nx > lx, "{names:?} starts at {nx}, the level at {lx}");
    assert!((base(ny, ns) - base(ly, ls)).abs() < 0.01, "{names:?}");
}

/// The tallest stretch, in grid rows, of a grid column under the header with nothing drawn by a
/// block (page art and the footer aside), and the column it is in.
fn tallest_gap(c: &Composed, paper: Paper) -> (f32, u32) {
    use crate::sheet_layout::{GridGeometry, GRID_COLUMNS, GRID_ROWS};
    let geo = GridGeometry::for_paper(paper);
    let mut inked: Vec<super::geom::Bounds> = Vec::new();
    let mut depth = 0usize;
    for op in &c.pages[0].ops {
        match op {
            PageOp::Group(_) => depth += 1,
            PageOp::GroupEnd => depth = depth.saturating_sub(1),
            _ if depth > 0 => inked.extend(super::geom::op_bounds(op)),
            _ => {}
        }
    }
    let top = geo.cell_rect(0, HEADER_ROWS, 1, 1).y;
    let bottom = geo.cell_rect(0, GRID_ROWS - 1, 1, 1);
    let bottom = bottom.y + bottom.h;
    let mut worst = (0.0_f32, 0);
    for col in 0..GRID_COLUMNS {
        let r = geo.cell_rect(col, 0, 1, 1);
        let mut spans: Vec<(f32, f32)> = inked
            .iter()
            .filter(|b| b.x1.min(r.x + r.w) - b.x0.max(r.x) > 1.0)
            .map(|b| (b.y0.max(top), b.y1.min(bottom)))
            .filter(|(a, b)| b >= a)
            .collect();
        spans.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut reached = top;
        let mut gap = 0.0_f32;
        for (a, b) in spans {
            gap = gap.max(a - reached);
            reached = reached.max(b);
        }
        gap = gap.max(bottom - reached);
        let rows = gap / geo.row_pitch;
        if rows > worst.0 {
            worst = (rows, col);
        }
    }
    worst
}

/// Rows of Compact's slim header.
const HEADER_ROWS: u32 = 3;

/// Tallest stretch of a grid column a Compact page may leave with nothing on it, in rows.
const MAX_GAP_ROWS: f32 = 5.0;

#[test]
fn compact_leaves_no_large_empty_region_for_casters_or_martials() {
    let l = compact();
    let mut problems = Vec::new();
    for (name, d) in characters() {
        for paper in [Paper::Letter, Paper::A4] {
            let c = compose(&d, &l, &options_for(paper, SheetTheme::Colour));
            let (rows, col) = tallest_gap(&c, paper);
            if rows > MAX_GAP_ROWS {
                problems.push(format!(
                    "{name} {paper:?}: {rows:.1} empty rows in column {col}"
                ));
            }
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn a_block_with_nothing_for_the_character_prints_its_stand_in() {
    let mut b = block("b".into(), "spells", "by-level", (0, 3, 6, 20));
    b.options.insert(
        super::plan::EMPTY_AS.into(),
        serde_json::json!({"kind": "notes", "title": "Notes"}),
    );
    let l = layout_of(vec![page(
        "p1",
        PageRole::Core,
        PrintRule::Always,
        vec![header("p1"), b],
    )]);
    let fighter = data(&fx::feat_fighter_2024("ID_2024_FEAT_GRAPPLER"));
    let c = compose_with(&fighter, &l);
    let r = c.blocks.iter().find(|r| r.block_id == "b").expect("report");
    assert_eq!(
        (r.name.as_str(), r.arrangement.as_str()),
        ("Notes", "lines")
    );
    assert!(texts(&c.pages).iter().any(|t| t == "Notes"));
    let caster = data(&fx::wizard_2024());
    let c = compose_with(&caster, &l);
    let shown = texts(&c.pages);
    assert!(shown.iter().any(|t| t == "Cantrips & spells"), "{shown:?}");
    assert!(!shown.iter().any(|t| t == "Notes"), "{shown:?}");
}

#[test]
fn compact_features_print_full_text_where_it_fits_at_the_same_size() {
    let l = compact();
    let mut summaries_only = l.clone();
    for b in &mut summaries_only.pages[0].blocks {
        b.options.remove("summaries");
    }
    for (name, d) in [
        (
            "busy_caster_2014",
            fx::with_sample_extras(data(&fx::busy_caster_2014())),
        ),
        ("cleric_2014", data(&fx::cleric_2014())),
    ] {
        for paper in [Paper::Letter, Paper::A4] {
            let o = options_for(paper, SheetTheme::Colour);
            let size = |l: &Layout| {
                let c = compose(&d, l, &o);
                c.blocks
                    .iter()
                    .find(|r| r.block_id == "p1-features")
                    .map(|r| r.fitted_size)
                    .expect("features")
            };
            assert!(size(&l) >= size(&summaries_only), "{name} {paper:?}");
        }
    }
    // The busy caster has room for every feature in full.
    let d = fx::with_sample_extras(data(&fx::busy_caster_2014()));
    let c = compose(&d, &l, &options_for(Paper::Letter, SheetTheme::Colour));
    let values: Vec<String> = c.pages[0]
        .ops
        .iter()
        .filter_map(|op| match op {
            PageOp::Field(f) if f.name.starts_with("feat.") => match &f.kind {
                FieldKind::Text(t) => Some(t.value.clone()),
                FieldKind::Check(_) => None,
            },
            _ => None,
        })
        .collect();
    let squash = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
    let all = squash(&values.join(" "));
    for i in super::content::summarisable(&d, crate::layout::page_features::Groups::All) {
        let f = &d.features[i];
        if !f.tables.is_empty() {
            // Its text prints around its table; the table shows it is in full.
            continue;
        }
        let start: String = squash(&f.text).chars().take(60).collect();
        assert!(all.contains(&start), "{} prints its summary", f.name);
    }
}

#[test]
fn compact_stat_labels_keep_clear_of_their_boxes() {
    let l = compact();
    for (name, d) in characters() {
        for paper in [Paper::Letter, Paper::A4] {
            let c = compose(&d, &l, &options_for(paper, SheetTheme::Colour));
            let r = c
                .blocks
                .iter()
                .find(|r| r.block_id == "p1-stats")
                .expect("stats")
                .rect;
            let n = if d.edition == crate::model_types::Edition::Dnd2024 {
                6.0
            } else {
                3.0
            };
            let gap = 4.0;
            let cw = (r.w - (n - 1.0) * gap) / n;
            for (label, b) in super::tests_m5::label_boxes(&c.pages[0]) {
                if b.y0 < r.y || b.y1 > r.y + 12.0 || b.x0 < r.x || b.x1 > r.x + r.w {
                    continue;
                }
                let i = ((b.x0 - r.x) / (cw + gap)).floor();
                let (left, right) = (r.x + i * (cw + gap), r.x + i * (cw + gap) + cw);
                let pad = (b.x0 - left).min(right - b.x1);
                assert!(
                    pad >= 2.5,
                    "{name} {paper:?}: {label:?} {pad:.1} pt from its box"
                );
            }
        }
    }
}
