//! M8 Classic polish: nothing on a Classic sheet is cut with an ellipsis (spec §7 rule 11), and a
//! spell level that runs into the next column repeats its level head there.

use super::items::{self, Item};
use super::tests::{compose_opts, data, fixtures};
use super::units::Unit;
use super::*;
use crate::model_fixtures as fx;
use crate::pdf_form::FieldKind;
use crate::sheet_layout::{builtin_for, LayoutEdition, CLASSIC_ID};
use crate::{Paper, SheetOptions};
use std::collections::{BTreeMap, VecDeque};

fn classic() -> Layout {
    builtin_for(CLASSIC_ID, LayoutEdition::Any).expect("classic")
}

fn composed(d: &SheetData, paper: Paper) -> Composed {
    let o = SheetOptions {
        paper,
        ..SheetOptions::default()
    };
    compose(d, &classic(), &compose_opts(&o))
}

/// Every string the pages show (text runs, labels and the values of text fields), each with
/// where it is (the field name, or "text").
fn shown(pages: &[crate::pdf::PdfPage]) -> Vec<(String, String)> {
    let text = |t: &String| ("text".to_string(), t.clone());
    pages
        .iter()
        .flat_map(|p| &p.ops)
        .filter_map(|op| match op {
            PageOp::Text { text: t, .. } => Some(text(t)),
            PageOp::Leaf {
                actual: Some(t), ..
            } => Some(text(t)),
            PageOp::Field(f) => match &f.kind {
                FieldKind::Text(t) => Some((f.name.clone(), t.value.clone())),
                FieldKind::Check(_) => None,
            },
            _ => None,
        })
        .collect()
}

#[test]
fn the_built_in_classic_cuts_no_label_or_value_on_either_paper() {
    let mut cases = fixtures();
    cases.push((
        "fighter_wizard_2014_extras",
        fx::with_sample_extras(data(&fx::fighter_wizard_2014())),
    ));
    for (name, d) in &cases {
        for paper in [Paper::Letter, Paper::A4] {
            let c = composed(d, paper);
            let cut: Vec<(String, String)> = shown(&c.pages)
                .into_iter()
                .filter(|(_, s)| s.contains('\u{2026}'))
                .collect();
            assert!(cut.is_empty(), "{name} {paper:?}: cut {cut:?}");
        }
    }
}

#[test]
fn a_classic_spell_row_resumes_under_a_continued_level_head() {
    let mut q = VecDeque::from([Item::U(Unit::ClassicSpell {
        caster: 2,
        index: 7,
        level: 3,
    })]);
    items::restart(&mut q);
    assert!(
        matches!(
            q.front(),
            Some(Item::U(Unit::ClassicLevel {
                caster: 2,
                level: 3,
                cont: true
            }))
        ),
        "{q:?}"
    );
    assert_eq!(q.len(), 2);
}

/// Spell name fields of a page by column (their x), with each row's top.
fn spell_columns(p: &crate::pdf::PdfPage) -> BTreeMap<i32, Vec<f32>> {
    let mut cols: BTreeMap<i32, Vec<f32>> = BTreeMap::new();
    for op in &p.ops {
        if let PageOp::Field(f) = op {
            if f.name.starts_with("spell.") && f.name.contains(".list.") && f.name.contains("name")
            {
                cols.entry(f.x.round() as i32).or_default().push(f.y);
            }
        }
    }
    cols
}

/// Tops of the level numbers drawn in the level box at the start of column `x` (name x).
fn level_heads(p: &crate::pdf::PdfPage, name_x: f32) -> Vec<f32> {
    p.ops
        .iter()
        .filter_map(|op| match op {
            PageOp::Text {
                x, y, text, style, ..
            } if *style == crate::fonts::Style::SerifBold
                && text.chars().all(|ch| ch.is_ascii_digit())
                && *x >= name_x - 10.0
                && *x <= name_x + 6.0 =>
            {
                Some(*y)
            }
            _ => None,
        })
        .collect()
}

#[test]
fn every_classic_spell_column_starts_with_a_level_head() {
    let d = data(&fx::cleric_wizard_2014());
    for paper in [Paper::Letter, Paper::A4] {
        let c = composed(&d, paper);
        let mut columns = 0;
        let mut continued = 0;
        for (i, p) in c.pages.iter().enumerate() {
            for (x, rows) in spell_columns(p) {
                columns += 1;
                let first_row = rows.iter().copied().fold(f32::MAX, f32::min);
                let heads = level_heads(p, x as f32);
                let first_head = heads.iter().copied().fold(f32::MAX, f32::min);
                assert!(
                    first_head < first_row,
                    "{paper:?} page {}: the column at {x} starts with a spell row",
                    i + 1
                );
            }
            continued += shown(std::slice::from_ref(p))
                .iter()
                .filter(|(_, s)| s == "CONTINUED")
                .count();
        }
        assert!(columns >= 3, "{paper:?}: {columns} spell columns");
        assert!(continued >= 1, "{paper:?}: no level continues");
    }
}

/// The text runs of a lone uses table `cols` wide holding `note` as the first use's recharge.
fn uses_texts(note: &str, cols: u32) -> Vec<String> {
    use super::tests::{block, compose_with, header, layout_of, page, texts};
    use crate::sheet_layout::{PageRole, PrintRule};
    let mut d = data(&fx::cleric_2014());
    let u = d.limited_uses.first_mut().expect("a limited use");
    u.recharge = note.to_string();
    u.rolled = None;
    let b = block("u".into(), "uses", "table", (0, 3, cols, 12));
    let l = layout_of(vec![page(
        "p1",
        PageRole::Core,
        PrintRule::Always,
        vec![header("p1"), b],
    )]);
    texts(&compose_with(&d, &l).pages)
}

#[test]
fn the_wide_uses_table_never_cuts_a_recharge_note() {
    let short = "Short Rest or Long Rest";
    let long = "Short Rest or Long Rest, or when you roll Initiative with none left";
    // 8 and 12 columns: the wide table (today's 64 pt recharge column).
    for cols in [8, 12] {
        let shown = uses_texts(short, cols);
        assert!(shown.iter().any(|t| t == short), "{cols}: {shown:?}");
        let shown = uses_texts(long, cols);
        assert!(
            !shown.iter().any(|t| t.contains('\u{2026}')),
            "{cols}: {shown:?}"
        );
        let words: Vec<&str> = shown.iter().flat_map(|t| t.split_whitespace()).collect();
        for w in long.split_whitespace() {
            assert!(words.contains(&w), "{cols}: {w:?} missing from {shown:?}");
        }
    }
}
