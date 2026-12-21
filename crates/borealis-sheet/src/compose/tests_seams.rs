//! The engine seams of run 2: the legacy spellcasting setting, the companion portrait and custom
//! titles on kinds that draw their own headings.

use super::tests::{borealis, compose_opts, compose_with, data, options, texts};
use super::units::COMPANION_SLOT;
use super::*;
use crate::model_fixtures as fx;
use crate::SheetOptions;

#[test]
fn legacy_spellcasting_prints_full_spell_tables_as_basic_rows() {
    let d = data(&fx::wizard_2014());
    let layout = borealis(&d);
    let spells = |legacy: bool| -> Vec<String> {
        let o = SheetOptions {
            legacy_spellcasting: legacy,
            ..options()
        };
        compose(&d, &layout, &compose_opts(&o))
            .blocks
            .iter()
            .filter(|b| b.block_id.contains("spells"))
            .map(|b| b.arrangement.clone())
            .collect()
    };
    let today = spells(false);
    assert!(
        !today.is_empty() && today.iter().all(|a| a == "full"),
        "{today:?}"
    );
    let legacy = spells(true);
    assert!(legacy.iter().all(|a| a == "basic"), "{legacy:?}");
    // The basic rows are a different drawing, not just a different report.
    let o = SheetOptions {
        legacy_spellcasting: true,
        ..options()
    };
    let a = compose(&d, &layout, &compose_opts(&options()));
    let b = compose(&d, &layout, &compose_opts(&o));
    assert_ne!(format!("{:?}", a.pages), format!("{:?}", b.pages));
}

fn companion_frames(c: &Composed) -> Vec<(f32, f32)> {
    c.pages
        .iter()
        .flat_map(|p| &p.ops)
        .filter_map(|op| match op {
            PageOp::Image { w, h, index, .. } if *index == COMPANION_SLOT => Some((*w, *h)),
            _ => None,
        })
        .collect()
}

#[test]
fn the_companion_block_holds_the_companion_portrait() {
    for pair in [fx::wizard_2014(), fx::wizard_2024()] {
        let mut d = data(&pair);
        assert!(companion_frames(&compose_with(&d, &borealis(&d))).is_empty());
        // A portrait alone adds no companion page (character-sheet.md §5)...
        d.extras.companions = vec![crate::model_types::CompanionData {
            sheet: None,
            has_portrait: true,
        }];
        assert!(companion_frames(&compose_with(&d, &borealis(&d))).is_empty());
        // ...with a stat block, the portrait goes in its frame in the companion block.
        d.extras.companions[0].sheet = Some(crate::CompanionSheet {
            creature: "Wolf".into(),
            ..crate::CompanionSheet::default()
        });
        let c = compose_with(&d, &borealis(&d));
        let frames = companion_frames(&c);
        assert_eq!(frames.len(), 1, "{frames:?}");
        let (w, h) = frames[0];
        assert!((w - crate::layout::page_features::features_flow::PORTRAIT_W).abs() < 0.01);
        assert!((h - crate::layout::page_features::features_flow::PORTRAIT_H).abs() < 0.01);
    }
}

#[test]
fn custom_titles_print_over_kinds_that_draw_their_own_headings() {
    let d = data(&fx::wizard_2014());
    let mut layout = borealis(&d);
    for b in &mut layout.pages[0].blocks {
        match b.kind.as_str() {
            "abilities" => b.title = Some(Some("Raw talent".into())),
            "vitals" => b.title = Some(Some("Staying alive".into())),
            "senses" => b.title = Some(Some("Perception & defences".into())),
            _ => {}
        }
    }
    let c = compose_with(&d, &layout);
    let all = texts(&c.pages);
    for t in ["Raw talent", "Staying alive", "Perception & defences"] {
        assert!(all.iter().any(|s| s == t), "{t} is printed");
    }
    // Without a custom title nothing is added.
    let plain = compose_with(&d, &borealis(&d));
    assert!(!texts(&plain.pages).iter().any(|s| s == "Raw talent"));
    // A title heads the block: it is tagged as a heading (on whichever page the block printed).
    let ops: Vec<&PageOp> = c.pages.iter().flat_map(|p| &p.ops).collect();
    let heading = ops.windows(2).any(|w| {
        (matches!(w[0], PageOp::Leaf { tag: "H2", .. })
            || matches!(w[0], PageOp::BeginTag { tag, .. } if tag == "H2"))
            && matches!(w[1], PageOp::Text { text, .. } if text == "Raw talent")
    });
    assert!(heading);
}

fn art_opts(design: crate::design::ResolvedDesign, amount: u8, classic: bool) -> ComposeOptions {
    ComposeOptions {
        art: Some(ArtLook::new(design, amount, classic)),
        ..compose_opts(&options())
    }
}

/// Tops of the clip rectangles on a page (the general band is clipped to its box).
fn clip_tops(p: &PdfPage) -> Vec<f32> {
    p.ops
        .iter()
        .filter_map(|op| match op {
            PageOp::Clip { path, .. } => path
                .segs
                .iter()
                .filter_map(|s| match s {
                    crate::pdf_draw::Seg::Move(_, y) | crate::pdf_draw::Seg::Line(_, y) => Some(*y),
                    _ => None,
                })
                .reduce(f32::min),
            _ => None,
        })
        .collect()
}

#[test]
fn the_header_band_follows_the_header_block() {
    let d = data(&fx::wizard_2014());
    let general = crate::design::catalogue::general();
    let o = art_opts(general, 45, false);
    // At the top: where it was (the band of the page art).
    let c = compose(&d, &borealis(&d), &o);
    assert!(
        clip_tops(&c.pages[0]).contains(&24.0),
        "{:?}",
        clip_tops(&c.pages[0])
    );
    let r0 = c
        .blocks
        .iter()
        .find(|b| b.block_id == "p1-header")
        .expect("header")
        .rect;
    // Ten rows down: the band moves with it.
    let mut layout = borealis(&d);
    let blocks = &mut layout.pages[0].blocks;
    blocks.retain(|b| b.kind == "header");
    blocks[0].y = 10;
    let c = compose(&d, &layout, &o);
    let r = c
        .blocks
        .iter()
        .find(|b| b.block_id == "p1-header")
        .expect("header")
        .rect;
    let tops = clip_tops(&c.pages[0]);
    assert!(
        tops.iter().any(|t| (t - (24.0 + r.y - r0.y)).abs() < 0.01),
        "{tops:?} for {r:?}"
    );
    assert!(!tops.contains(&24.0));
}

#[test]
fn classic_layouts_print_black_on_white_without_art() {
    let d = data(&fx::wizard_2014());
    let layout = crate::sheet_layout::builtin_for(
        crate::sheet_layout::CLASSIC_ID,
        crate::sheet_layout::LayoutEdition::Y2014,
    )
    .expect("classic");
    let wizard = crate::design::catalogue::find("class.wizard")
        .expect("wizard")
        .clone();
    let c = compose(&d, &layout, &art_opts(wizard, 100, true));
    for op in c.pages.iter().flat_map(|p| &p.ops) {
        assert!(
            !matches!(op, PageOp::Art { .. } | PageOp::DesignArt(_)),
            "{op:?}"
        );
        if let PageOp::Text { color, .. } = op {
            assert_eq!(*color, (0.0, 0.0, 0.0));
        }
    }
}

#[test]
fn not_on_sheet_lists_core_content_nothing_shows() {
    use super::tests::{block, header, layout_of, page};
    use crate::sheet_layout::{PageRole, PrintRule};
    let blocks = |extra: Vec<crate::sheet_layout::Block>| {
        let mut v = vec![header("p1")];
        v.extend(extra);
        layout_of(vec![page("p1", PageRole::Core, PrintRule::Always, v)])
    };
    // A character without spells: they are not "left out".
    let fighter = data(&fx::empty_2024());
    let c = compose_with(&fighter, &blocks(vec![]));
    assert!(
        !c.not_on_sheet.iter().any(|k| k.contains("Spell")),
        "{:?}",
        c.not_on_sheet
    );
    assert!(
        c.not_on_sheet.iter().any(|k| k == "Skills"),
        "{:?}",
        c.not_on_sheet
    );
    // Skills nested in the abilities are on the sheet.
    let nested = blocks(vec![block(
        "a".into(),
        "abilities",
        "nested",
        (0, 3, 4, 40),
    )]);
    let c = compose_with(&fighter, &nested);
    assert!(
        !c.not_on_sheet
            .iter()
            .any(|k| k == "Skills" || k == "Ability scores"),
        "{:?}",
        c.not_on_sheet
    );
    // A wizard's slots print in a spell table.
    let wizard = data(&fx::wizard_2014());
    let c = compose_with(
        &wizard,
        &blocks(vec![block("s".into(), "spells", "full", (0, 3, 12, 40))]),
    );
    assert!(
        !c.not_on_sheet.iter().any(|k| k.contains("Spell")),
        "{:?}",
        c.not_on_sheet
    );
}
