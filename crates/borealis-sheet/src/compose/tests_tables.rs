//! Tables and write-in lines read cleanly: an attack table's cells sit in their own columns on
//! one baseline per row, and no block draws outside the rectangle it printed in (a shrunk
//! Notes block rules only its own rows, so a block added under it sits on clean paper).

use super::geom::{field_text_bounds, op_bounds, Bounds};
use super::tests::{compose_opts, options};
use super::tests_text::{characters, composed, LAYOUTS};
use super::*;
use crate::model_fixtures_demo as demo;
use crate::pdf::BASELINE;
use crate::pdf_form::FieldKind;
use crate::sheet_layout::{builtin_for, Block, LayoutEdition};
use crate::{Paper, SheetOptions};

/// How far two baselines of one row may differ, in points.
const BASELINE_TOLERANCE: f32 = 0.5;
/// How far a cell may start before its column label (hairlines, rounding).
const COLUMN_TOLERANCE: f32 = 0.5;

/// One printed value of a table row: its field id (empty for plain text), where its text is
/// and its baseline.
#[derive(Debug, Clone)]
struct Cell {
    id: String,
    text: String,
    at: Bounds,
    base: f32,
}

/// A column label and where it printed.
#[derive(Debug, Clone)]
struct Label {
    text: String,
    at: Bounds,
}

/// One attack table: its column labels (left to right), the table's right edge and its rows.
#[derive(Debug, Default)]
struct Table {
    labels: Vec<Label>,
    rows: Vec<Vec<Cell>>,
}

fn cell_of(op: &PageOp) -> Option<Cell> {
    match op {
        PageOp::Field(f) => {
            let FieldKind::Text(t) = &f.kind else {
                return None;
            };
            let at = field_text_bounds(f)?;
            Some(Cell {
                id: f.name.clone(),
                text: t.value.clone(),
                base: at.y0 + BASELINE * t.size,
                at,
            })
        }
        PageOp::Text { text, size, .. } if !text.trim().is_empty() => {
            let at = op_bounds(op)?;
            Some(Cell {
                id: String::new(),
                text: text.clone(),
                base: at.y0 + BASELINE * size,
                at,
            })
        }
        _ => None,
    }
}

/// The attack tables of a page (a table whose rows carry `atk.N.range` fields).
fn attack_tables(p: &PdfPage) -> Vec<Table> {
    let mut out = Vec::new();
    let mut table: Option<Table> = None;
    let mut depth = 0usize;
    let mut row: Option<(usize, Vec<Cell>)> = None;
    let mut label: Option<Label> = None;
    for op in &p.ops {
        match op {
            PageOp::Group("Table") if table.is_none() => {
                table = Some(Table::default());
                depth = 1;
            }
            PageOp::Group(tag) if table.is_some() => {
                depth += 1;
                if *tag == "TR" && row.is_none() {
                    row = Some((depth, Vec::new()));
                }
            }
            PageOp::GroupEnd if table.is_some() => {
                if row.as_ref().is_some_and(|(d, _)| *d == depth) {
                    let (_, cells) = row.take().unwrap_or_default();
                    if let Some(t) = table.as_mut().filter(|_| !cells.is_empty()) {
                        t.rows.push(cells);
                    }
                }
                depth -= 1;
                if depth == 0 {
                    out.extend(table.take());
                }
            }
            PageOp::Leaf { tag: "TH", actual } if table.is_some() => {
                label = Some(Label {
                    text: actual.clone().unwrap_or_default(),
                    at: Bounds::rect(f32::MAX, f32::MAX, f32::MIN, f32::MIN),
                });
            }
            PageOp::EndMarked if label.is_some() => {
                if let (Some(l), Some(t)) = (label.take(), table.as_mut()) {
                    t.labels.push(l);
                }
            }
            _ if label.is_some() => {
                if let (Some(l), Some(b)) = (label.as_mut(), op_bounds(op)) {
                    l.at = Bounds {
                        x0: l.at.x0.min(b.x0),
                        y0: l.at.y0.min(b.y0),
                        x1: l.at.x1.max(b.x1),
                        y1: l.at.y1.max(b.y1),
                    };
                }
            }
            _ => {
                if let (Some((_, cells)), Some(c)) = (row.as_mut(), cell_of(op)) {
                    cells.push(c);
                }
            }
        }
    }
    out.into_iter()
        .filter(|t| {
            t.rows
                .iter()
                .flatten()
                .any(|c| c.id.starts_with("atk.") && c.id.ends_with(".range"))
        })
        .map(|mut t| {
            t.labels.sort_by(|a, b| a.at.x0.total_cmp(&b.at.x0));
            t
        })
        .collect()
}

/// The column a cell belongs to, by its field (`atk.N.bonus` is the hit / DC column, the notes
/// are the range's second line), else by where it starts.
fn column_of(t: &Table, c: &Cell) -> Option<usize> {
    let by_id = match c.id.rsplit('.').next() {
        Some("name") => Some(0),
        Some("bonus") => Some(1),
        Some("damage") => Some(2),
        Some("range" | "notes") => Some(3),
        Some("mastery") => Some(4),
        _ => None,
    };
    by_id.filter(|&k| k < t.labels.len()).or_else(|| {
        t.labels
            .iter()
            .rposition(|l| l.at.x0 <= c.at.x0 + COLUMN_TOLERANCE)
    })
}

/// What is wrong with the rows of attack table `t` that ends at `right`.
fn table_problems(t: &Table, right: f32) -> Vec<String> {
    let mut out = Vec::new();
    for row in &t.rows {
        let first = |c: &&Cell| !c.id.ends_with(".notes");
        let lines: Vec<&Cell> = row
            .iter()
            .filter(first)
            .filter(|c| !c.text.trim().is_empty())
            .collect();
        if let Some(b) = lines.first().map(|c| c.base) {
            for c in lines
                .iter()
                .filter(|c| (c.base - b).abs() > BASELINE_TOLERANCE)
            {
                out.push(format!(
                    "{:?} sits at {:.1}, the row at {b:.1}",
                    c.text, c.base
                ));
            }
        }
        for c in row.iter().filter(|c| !c.text.trim().is_empty()) {
            let Some(k) = column_of(t, c) else {
                out.push(format!("{:?} starts before the first column", c.text));
                continue;
            };
            let label = &t.labels[k];
            let next = t.labels.get(k + 1).map_or(right, |l| l.at.x0);
            let second = c.id.ends_with(".notes");
            if k == 1 {
                // Hit / DC is set flush right under its label, clear of the name.
                let name_end = row
                    .iter()
                    .filter(|n| n.id.ends_with(".name"))
                    .map(|n| n.at.x1)
                    .fold(f32::MIN, f32::max);
                if c.at.x1 > label.at.x1 + COLUMN_TOLERANCE || c.at.x0 < name_end {
                    out.push(format!("{:?} leaves the {} column", c.text, label.text));
                }
                continue;
            }
            if c.at.x0 < label.at.x0 - COLUMN_TOLERANCE {
                out.push(format!("{:?} starts before {}", c.text, label.text));
            }
            // A second line may run on under the next column only where that column has nothing
            // under its own first line.
            let clash = row
                .iter()
                .filter(|o| !std::ptr::eq(*o, c) && !o.text.trim().is_empty())
                .any(|o| overlaps(o.at, c.at));
            if (!second && c.at.x1 > next) || (second && (c.at.x1 > right || clash)) {
                out.push(format!("{:?} runs past the {} column", c.text, label.text));
            }
            if c.text.contains('\u{2026}') {
                out.push(format!("{:?} is cut", c.text));
            }
        }
    }
    out
}

fn overlaps(a: Bounds, b: Bounds) -> bool {
    a.x0 < b.x1 && b.x0 < a.x1 && a.y0 < b.y1 && b.y0 < a.y1
}

#[test]
fn attack_table_cells_share_the_row_baseline_and_keep_to_their_columns() {
    let mut problems = Vec::new();
    let mut tables = 0;
    for (name, d) in characters() {
        for id in LAYOUTS {
            for paper in [Paper::Letter, Paper::A4] {
                let c = composed(&d, id, paper);
                for (n, p) in c.pages.iter().enumerate() {
                    for t in attack_tables(p) {
                        tables += 1;
                        let right = table_right(&c, n + 1, &t);
                        for s in table_problems(&t, right) {
                            problems.push(format!("{name} {id} {paper:?} page {}: {s}", n + 1));
                        }
                    }
                }
            }
        }
    }
    assert!(tables > 0, "no attack tables found");
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// The right edge of the block table `t` printed in on page `page` (the page's width on a
/// continuation page, where the table runs across the page).
fn table_right(c: &Composed, page: usize, t: &Table) -> f32 {
    let Some(first) = t.labels.first() else {
        return f32::MAX;
    };
    c.blocks
        .iter()
        .filter(|r| r.page == page)
        .map(|r| r.rect)
        .find(|r| {
            (r.x..=r.x + r.w).contains(&first.at.x0) && (r.y..=r.y + r.h).contains(&first.at.y0)
        })
        .map_or(f32::MAX, |r| r.x + r.w)
}

/// Marks of each block of the designed pages (lines, boxes, text, field values) that leave the
/// block's printed rectangle.
fn drawn_outside(c: &Composed) -> Vec<String> {
    let mut out = Vec::new();
    for (n, p) in c.pages.iter().enumerate() {
        if !matches!(c.kinds.get(n), Some(PageKind::Designed(_))) {
            continue;
        }
        let reports: Vec<&BlockReport> = c.blocks.iter().filter(|r| r.page == n + 1).collect();
        let (mut depth, mut block) = (0usize, 0usize);
        for op in &p.ops {
            match op {
                PageOp::Group(_) => {
                    if depth == 0 {
                        block += 1;
                    }
                    depth += 1;
                }
                PageOp::GroupEnd => depth = depth.saturating_sub(1),
                _ if depth > 0 => {
                    let Some(r) = block.checked_sub(1).and_then(|b| reports.get(b)) else {
                        continue;
                    };
                    let rect = Bounds::rect(r.rect.x, r.rect.y, r.rect.w, r.rect.h);
                    let b = match op {
                        PageOp::Field(f) => field_text_bounds(f).or_else(|| op_bounds(op)),
                        _ => op_bounds(op),
                    };
                    if b.is_some_and(|b| !b.within(&rect)) {
                        out.push(format!("page {}: {} {op:?}", n + 1, r.block_id));
                    }
                }
                _ => {}
            }
        }
    }
    out
}

#[test]
fn no_block_draws_outside_its_printed_rectangle() {
    let mut problems = Vec::new();
    for (name, d) in characters() {
        for id in LAYOUTS {
            for paper in [Paper::Letter, Paper::A4] {
                for s in drawn_outside(&composed(&d, id, paper)) {
                    problems.push(format!("{name} {id} {paper:?} {s}"));
                }
            }
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// The showcase edit: Attacks swapped into the Notes slot, Notes (now 10 rows) shrunk to 6 and
/// Passive scores added in the rows it freed.
#[test]
fn a_shrunk_notes_block_rules_only_its_own_rows() {
    let d = demo::seraphine_2024();
    let l = builtin_for("builtin:borealis", LayoutEdition::Y2024).expect("borealis");
    for paper in [Paper::Letter, Paper::A4] {
        let o = compose_opts(&SheetOptions { paper, ..options() });
        let mut l = swap::adapt_swap(&d, &l, &o, (0, "p1-attacks", "p1-notes"))
            .expect("swap")
            .layout;
        let notes = l.pages[0]
            .blocks
            .iter_mut()
            .find(|b| b.id == "p1-notes")
            .expect("notes");
        assert_eq!(notes.h, 10, "Notes takes the Attacks slot");
        notes.h = 6;
        let (x, y, w) = (notes.x, notes.y + 6, notes.w);
        let shrunk = compose(&d, &l, &o);
        assert!(
            drawn_outside(&shrunk).is_empty(),
            "{paper:?}: {:#?}",
            drawn_outside(&shrunk)
        );
        let passives: Block = serde_json::from_value(serde_json::json!({
            "id": "p1-passives", "kind": "passives", "x": x, "y": y, "w": w.min(3), "h": 4
        }))
        .expect("block");
        l.pages[0].blocks.push(passives);
        let added = compose(&d, &l, &o);
        let rect = |id: &str| {
            let r = added
                .blocks
                .iter()
                .find(|r| r.block_id == id)
                .expect("block")
                .rect;
            Bounds::rect(r.x, r.y, r.w, r.h)
        };
        let passives = rect("p1-passives");
        let notes = rect("p1-notes");
        let crossing: Vec<&PageOp> = added.pages[0]
            .ops
            .iter()
            .filter(|op| matches!(op, PageOp::Line { .. }))
            .filter(|op| op_bounds(op).is_some_and(|b| b.within(&notes) && overlaps(b, passives)))
            .collect();
        assert!(
            crossing.is_empty(),
            "{paper:?}: Notes lines under Passive scores: {crossing:?}"
        );
        assert!(
            drawn_outside(&added).is_empty(),
            "{paper:?}: {:#?}",
            drawn_outside(&added)
        );
    }
}
