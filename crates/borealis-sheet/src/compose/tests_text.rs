//! Text on composed pages reads cleanly (spec §7 rules 7 and 11): a "(continued)" heading always
//! follows the start of what it continues, no two texts overlap (an ability's name stops short
//! of its big number), the header's class and level are never cut, and a block's text and field
//! values stay inside its box, after a swap too.

use super::geom::{field_text_bounds, op_bounds, Bounds};
use super::tests::{compose_opts, fixtures, options};
use super::*;
use crate::model_fixtures_demo as demo;
use crate::model_fixtures_sweep as sweep;
use crate::model_types::Edition;
use crate::pdf_form::FieldKind;
use crate::sheet_layout::{builtin_for, LayoutEdition};
use crate::{Paper, SheetOptions};
use borealis_content::Ruleset;

/// The fixtures, the two showcase characters, and the 2024 Sorcerer 20 whose Classic
/// continuation page used to lose its "Feats" heading.
pub(super) fn characters() -> Vec<(String, SheetData)> {
    let mut out: Vec<(String, SheetData)> = fixtures()
        .into_iter()
        .map(|(n, d)| (n.to_string(), d))
        .collect();
    out.push(("Brannoc".into(), demo::brannoc_2014()));
    out.push(("Seraphine".into(), demo::seraphine_2024()));
    out.push((
        "Sorcerer 20 (2024)".into(),
        sweep::single(Ruleset::Dnd2024, "SORCERER", 20),
    ));
    out
}

fn edition(d: &SheetData) -> LayoutEdition {
    match d.edition {
        Edition::Dnd2014 => LayoutEdition::Y2014,
        Edition::Dnd2024 => LayoutEdition::Y2024,
    }
}

pub(super) const LAYOUTS: [&str; 3] = ["builtin:borealis", "builtin:compact", "builtin:classic"];

/// `d` printed from built-in layout `id` on `paper`.
pub(super) fn composed(d: &SheetData, id: &str, paper: Paper) -> Composed {
    let l = builtin_for(id, edition(d)).expect("built-in layout");
    let o = SheetOptions { paper, ..options() };
    let o = ComposeOptions {
        art: Some(ArtLook::new(
            crate::design::catalogue::general(),
            45,
            id == "builtin:classic",
        )),
        ..compose_opts(&o)
    };
    compose(d, &l, &o)
}

/// Every text run and field value of a page with where it prints.
fn texts(p: &PdfPage) -> Vec<(String, Bounds)> {
    p.ops
        .iter()
        .filter_map(|op| match op {
            PageOp::Text { text, .. } => op_bounds(op).map(|b| (text.clone(), b)),
            PageOp::Field(f) => match &f.kind {
                FieldKind::Text(t) => field_text_bounds(f).map(|b| (t.value.clone(), b)),
                FieldKind::Check(_) => None,
            },
            _ => None,
        })
        .collect()
}

/// "X (continued)" headings with no "X" printed before them.
fn stray_continued(pages: &[PdfPage]) -> Vec<String> {
    let mut seen: Vec<String> = Vec::new();
    let mut out = Vec::new();
    for (i, p) in pages.iter().enumerate() {
        for (t, _) in texts(p) {
            let t = t.trim().to_string();
            if let Some(start) = t.strip_suffix(" (continued)") {
                if !seen.iter().any(|s| s == start) {
                    out.push(format!("page {}: {t:?}", i + 1));
                }
            }
            seen.push(t);
        }
    }
    out
}

#[test]
fn a_continued_heading_always_follows_the_start_of_what_it_continues() {
    let mut problems = Vec::new();
    for (name, d) in characters() {
        for id in LAYOUTS {
            for paper in [Paper::Letter, Paper::A4] {
                let c = composed(&d, id, paper);
                for s in stray_continued(&c.pages) {
                    problems.push(format!("{name} {id} {paper:?}: {s}"));
                }
            }
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn no_two_texts_overlap_on_a_designed_page() {
    let mut problems = Vec::new();
    for (name, d) in characters() {
        for id in LAYOUTS {
            for paper in [Paper::Letter, Paper::A4] {
                let c = composed(&d, id, paper);
                for (n, p) in c.pages.iter().enumerate() {
                    if !matches!(c.kinds.get(n), Some(PageKind::Designed(_))) {
                        continue;
                    }
                    let t = texts(p);
                    for (i, (a, ba)) in t.iter().enumerate() {
                        for (b, bb) in &t[i + 1..] {
                            let ox = ba.x1.min(bb.x1) - ba.x0.max(bb.x0);
                            let oy = ba.y1.min(bb.y1) - ba.y0.max(bb.y0);
                            let words = a.chars().count() > 1 && b.chars().count() > 1;
                            if words && ox > 0.5 && oy > 0.5 {
                                problems.push(format!(
                                    "{name} {id} {paper:?} page {}: {a:?} overlaps {b:?}",
                                    n + 1
                                ));
                            }
                        }
                    }
                }
            }
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn an_ability_name_stops_short_of_its_big_number() {
    let d = demo::seraphine_2024();
    for paper in [Paper::Letter, Paper::A4] {
        let c = composed(&d, "builtin:borealis", paper);
        let t = texts(&c.pages[0]);
        for name in ["Constitution", "Intelligence"] {
            let (_, nb) = t.iter().find(|(s, _)| s == name).expect(name);
            let next = t
                .iter()
                .filter(|(s, b)| s != name && b.x0 >= nb.x0 && b.y0 < nb.y1 && b.y1 > nb.y0)
                .map(|(_, b)| b.x0)
                .fold(f32::MAX, f32::min);
            assert!(
                next - nb.x1 >= 3.5,
                "{paper:?}: {name} ends {:.1} pt from the number",
                next - nb.x1
            );
        }
    }
}

#[test]
fn the_header_never_cuts_the_class_and_level() {
    let mut problems = Vec::new();
    for (name, d) in characters() {
        for paper in [Paper::Letter, Paper::A4] {
            let c = composed(&d, "builtin:borealis", paper);
            let class = c.pages[0].ops.iter().find_map(|op| match op {
                PageOp::Field(f) if f.name == crate::model_ids::CHAR_CLASS => match &f.kind {
                    FieldKind::Text(t) => Some(t.value.clone()),
                    FieldKind::Check(_) => None,
                },
                _ => None,
            });
            if class.as_deref() != Some(d.identity.class_label.as_str()) {
                problems.push(format!("{name} {paper:?}: class prints as {class:?}"));
            }
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// The identity line's values: species to origin feat.
const IDENTITY: [&str; 9] = [
    crate::model_ids::RACE,
    crate::model_ids::SUBRACE,
    crate::model_ids::SPECIES,
    crate::model_ids::LINEAGE,
    crate::model_ids::CHAR_ALIGNMENT,
    crate::model_ids::CHAR_CLASS,
    crate::model_ids::CHAR_SUBCLASS,
    crate::model_ids::CHAR_BACKGROUND,
    crate::model_ids::ORIGIN_FEAT,
];

/// The identity values of page 1 (field id, value) and whether the word "background" printed.
fn identity_line(c: &Composed) -> (Vec<(String, String)>, bool) {
    let mut values = Vec::new();
    let mut word = false;
    for op in &c.pages[0].ops {
        match op {
            PageOp::Field(f) if IDENTITY.contains(&f.name.as_str()) => {
                if let FieldKind::Text(t) = &f.kind {
                    values.push((f.name.clone(), t.value.clone()));
                }
            }
            PageOp::Text { text, .. } if text == " background" => word = true,
            _ => {}
        }
    }
    (values, word)
}

#[test]
fn the_header_prints_the_whole_identity_line_when_it_can() {
    let mut problems = Vec::new();
    for (name, d) in characters() {
        for paper in [Paper::Letter, Paper::A4] {
            let (values, _) = identity_line(&composed(&d, "builtin:borealis", paper));
            for (id, v) in values.iter().filter(|(_, v)| v.contains('\u{2026}')) {
                problems.push(format!("{name} {paper:?}: {id} cut to {v:?}"));
            }
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
    // Seraphine's line is too long for A4 at full size: the label "background" goes first and
    // her origin feat prints whole on both papers.
    let d = demo::seraphine_2024();
    for paper in [Paper::Letter, Paper::A4] {
        let (values, word) = identity_line(&composed(&d, "builtin:borealis", paper));
        let feat = values
            .iter()
            .find(|(id, _)| id == crate::model_ids::ORIGIN_FEAT);
        assert_eq!(
            feat.map(|(_, v)| v.as_str()),
            Some("Magic Initiate"),
            "{paper:?}"
        );
        assert!(
            !word || paper == Paper::Letter,
            "{paper:?}: the word \"background\" goes first"
        );
    }
}

/// Text and field values of each block of the designed pages that leave the block's box.
fn outside(c: &Composed) -> Vec<String> {
    let mut out = Vec::new();
    for (n, p) in c.pages.iter().enumerate() {
        if !matches!(c.kinds.get(n), Some(PageKind::Designed(_))) {
            continue;
        }
        let reports: Vec<&BlockReport> = c.blocks.iter().filter(|r| r.page == n + 1).collect();
        let (mut depth, mut block, mut art) = (0usize, 0usize, 0usize);
        for op in &p.ops {
            match op {
                PageOp::Group(_) => {
                    if depth == 0 {
                        block += 1;
                    }
                    depth += 1;
                }
                PageOp::GroupEnd => depth = depth.saturating_sub(1),
                PageOp::BeginArtifact => art += 1,
                PageOp::EndMarked => art = art.saturating_sub(1),
                _ if depth > 0 && art == 0 => {
                    let Some(r) = block.checked_sub(1).and_then(|b| reports.get(b)) else {
                        continue;
                    };
                    let b = match op {
                        PageOp::Text { .. } => op_bounds(op),
                        PageOp::Field(f) => field_text_bounds(f),
                        _ => None,
                    };
                    let rect = Bounds::rect(r.rect.x, r.rect.y, r.rect.w, r.rect.h);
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
fn attacks_swapped_into_the_notes_slot_fit_inside_it() {
    let d = demo::seraphine_2024();
    let l = builtin_for("builtin:borealis", LayoutEdition::Y2024).expect("borealis");
    for paper in [Paper::Letter, Paper::A4] {
        let o = compose_opts(&SheetOptions { paper, ..options() });
        let out = swap::adapt_swap(&d, &l, &o, (0, "p1-attacks", "p1-notes")).expect("swap");
        let c = compose(&d, &out.layout, &o);
        let r = c
            .blocks
            .iter()
            .find(|r| r.block_id == "p1-attacks")
            .expect("attacks");
        let fits = out.blocks[0].detail.ends_with("fits");
        assert_eq!(
            fits,
            r.overflow == 0 && r.continues_on.is_none() && r.warnings.is_empty(),
            "{paper:?}: the toast ({}) matches the block ({r:?})",
            out.toast
        );
        let escaped = outside(&c);
        assert!(escaped.is_empty(), "{paper:?}: {escaped:#?}");
    }
}

#[test]
fn every_block_of_the_built_in_layouts_keeps_its_text_inside() {
    let mut problems = Vec::new();
    for (name, d) in characters() {
        for id in LAYOUTS {
            for paper in [Paper::Letter, Paper::A4] {
                for s in outside(&composed(&d, id, paper)) {
                    problems.push(format!("{name} {id} {paper:?} {s}"));
                }
            }
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn swapped_blocks_keep_their_text_inside_their_boxes() {
    let mut rng = super::tests_props::Rng::new(1606);
    let mut problems = Vec::new();
    for d in [demo::seraphine_2024(), demo::brannoc_2014()] {
        let l = builtin_for("builtin:borealis", edition(&d)).expect("borealis");
        let o = compose_opts(&options());
        let ids: Vec<&str> = l.pages[0].blocks.iter().map(|b| b.id.as_str()).collect();
        for (i, a) in ids.iter().enumerate() {
            for b in &ids[i + 1..] {
                // A seeded sample of the pairs (each swap composes every candidate arrangement).
                if rng.below(3) != 0 {
                    continue;
                }
                let out = swap::adapt_swap(&d, &l, &o, (0, a, b)).expect("swap");
                for s in outside(&compose(&d, &out.layout, &o)) {
                    problems.push(format!("{} {a} <-> {b}: {s}", d.identity.name));
                }
            }
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}
