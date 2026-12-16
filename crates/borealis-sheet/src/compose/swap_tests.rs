//! Swap on drop (spec §20 "Swap"): every swap succeeds and exchanges exactly two rectangles,
//! each block takes the best-measuring arrangement of the layout's family, and the editor's
//! wording; the Alt+arrow neighbour choice.

use super::swap::{adapt_swap, better_arrangement, nearest_neighbour, Direction, SwapError};
use super::tests::{compose_opts, data, options};
use super::tests_props::{check, random_layout, Rng};
use crate::model_fixtures as fx;
use crate::sheet_layout::{
    builtin_for, check_layout, Layout, LayoutEdition, BOREALIS_ID, CLASSIC_ID,
};

fn borealis(y2024: bool) -> Layout {
    let ed = if y2024 {
        LayoutEdition::Y2024
    } else {
        LayoutEdition::Y2014
    };
    builtin_for(BOREALIS_ID, ed).expect("borealis")
}

/// The rectangles were exchanged exactly and nothing else changed but the two arrangements.
fn assert_exact(before: &Layout, after: &Layout, page: usize, a: &str, b: &str) {
    assert_eq!(before.pages.len(), after.pages.len());
    for (pi, (p, q)) in before.pages.iter().zip(&after.pages).enumerate() {
        assert_eq!(p.blocks.len(), q.blocks.len());
        for (x, y) in p.blocks.iter().zip(&q.blocks) {
            assert_eq!(x.id, y.id);
            let other = if x.id == a { b } else { a };
            if pi == page && (x.id == a || x.id == b) {
                let o = p.blocks.iter().find(|o| o.id == other).expect("other");
                assert_eq!(
                    (y.x, y.y, y.w, y.h),
                    (o.x, o.y, o.w, o.h),
                    "{} takes {}'s rectangle",
                    x.id,
                    other
                );
                let mut same = y.clone();
                same.arrangement.clone_from(&x.arrangement);
                (same.x, same.y, same.w, same.h) = (x.x, x.y, x.w, x.h);
                assert_eq!(&same, x, "only the rectangle and arrangement change");
            } else {
                assert_eq!(x, y, "{} is untouched", x.id);
            }
        }
    }
    check_layout(after).expect("the swapped layout is valid");
}

#[test]
fn weapons_and_skills_trade_places_and_adapt() {
    let d = data(&fx::wizard_2014());
    let layout = borealis(false);
    let o = compose_opts(&options());
    let out = adapt_swap(&d, &layout, &o, (0, "p1-attacks", "p1-skills")).expect("swap");
    assert_exact(&layout, &out.layout, 0, "p1-attacks", "p1-skills");
    let [a, s] = &out.blocks;
    assert_eq!(a.arrangement, "compact", "{a:?}");
    assert_eq!(s.arrangement, "three-columns", "{s:?}");
    assert_eq!(a.cells, (0, 38, 4, 20));
    assert!(
        a.detail.starts_with("\u{2192} name, hit, damage"),
        "{}",
        a.detail
    );
    assert!(
        s.badge.starts_with("Skills: \u{2192} 3 columns"),
        "{}",
        s.badge
    );
    assert!(out.toast.starts_with("Swapped "), "{}", out.toast);
    assert!(
        out.toast.contains("(\u{2192} name, hit, damage"),
        "{}",
        out.toast
    );
    assert!(
        out.toast.contains("Skills (\u{2192} 3 columns"),
        "{}",
        out.toast
    );
}

/// The notes block at the grid's comfortable size (6 x 10): the row of six fits there too, at the
/// same text size, but its comfortable size (12 x 5) is further from the rectangle.
#[test]
fn abilities_and_notes_trade_places_and_the_abilities_take_the_grid() {
    use super::tests::{block, header, layout_of, page};
    use crate::sheet_layout::{PageRole, PrintRule};
    let d = data(&fx::wizard_2024());
    let layout = layout_of(vec![page(
        "p1",
        PageRole::Core,
        PrintRule::Always,
        vec![
            header("p1"),
            block("abil".into(), "abilities", "nested", (0, 3, 4, 50)),
            block("notes".into(), "notes", "lines", (4, 3, 6, 10)),
        ],
    )]);
    let o = compose_opts(&options());
    let out = adapt_swap(&d, &layout, &o, (0, "abil", "notes")).expect("swap");
    assert_exact(&layout, &out.layout, 0, "abil", "notes");
    assert_eq!(out.blocks[0].arrangement, "grid", "{:?}", out.blocks[0]);
    assert_eq!(out.blocks[0].arrangement_name, "Grid 3 x 2");
    assert!(
        out.blocks[0]
            .badge
            .starts_with("Ability scores: \u{2192} grid 3 x 2"),
        "{}",
        out.blocks[0].badge
    );
}

#[test]
fn every_pair_swaps_exactly_and_prints_everything() {
    let o = compose_opts(&options());
    let mut cases: Vec<(crate::model_types::SheetData, Layout)> =
        vec![(data(&fx::wizard_2014()), borealis(false))];
    for seed in 0..2 {
        cases.push((data(&fx::busy_caster_2014()), random_layout(9000 + seed)));
    }
    let mut rng = Rng::new(87);
    for (d, layout) in &cases {
        let blocks = &layout.pages[0].blocks;
        let mut pairs: Vec<(usize, usize)> = (0..blocks.len())
            .flat_map(|i| (i + 1..blocks.len()).map(move |j| (i, j)))
            .collect();
        // A seeded sample of the pairs (each swap composes every candidate arrangement).
        pairs.retain(|_| rng.below(4) == 0);
        for (i, j) in pairs {
            let (a, b) = (blocks[i].id.as_str(), blocks[j].id.as_str());
            let out = adapt_swap(d, layout, &o, (0, a, b)).expect("a swap always succeeds");
            assert_exact(layout, &out.layout, 0, a, b);
            for (s, id) in out.blocks.iter().zip([a, b]) {
                assert_eq!(s.block_id, id);
                let block = out.layout.pages[0]
                    .blocks
                    .iter()
                    .find(|x| x.id == id)
                    .expect("block");
                if let Some(kind) = block.catalogue_kind() {
                    let arr = kind
                        .arrangement(&s.arrangement)
                        .expect("an arrangement of its kind");
                    let family = kind.arrangements.iter().any(|x| !x.is_classic());
                    assert!(
                        !family || !arr.is_classic(),
                        "{id}: Borealis layouts keep Borealis arrangements"
                    );
                }
                assert!(!s.badge.is_empty() && s.fitted_size >= 5.5);
            }
        }
        // Nothing placed is lost after a swap (one sample per layout: the check composes twice).
        let (a, b) = (&blocks[1].id, &blocks[blocks.len() - 1].id);
        let out = adapt_swap(d, layout, &o, (0, a, b)).expect("swap");
        let problems = check("swap", d, &out.layout, &o);
        assert!(problems.is_empty(), "{problems:#?}");
    }
}

#[test]
fn classic_layouts_prefer_classic_arrangements() {
    let d = data(&fx::wizard_2014());
    let layout = builtin_for(CLASSIC_ID, LayoutEdition::Y2014).expect("classic");
    let o = compose_opts(&options());
    let out = adapt_swap(&d, &layout, &o, (0, "p1-skills", "p1-saves")).expect("swap");
    assert_eq!(out.blocks[0].arrangement, "classic");
    assert_eq!(out.blocks[1].arrangement, "classic");
    // A kind without Classic arrangements uses its own.
    let out = adapt_swap(&d, &layout, &o, (0, "p1-features", "p1-personality")).expect("swap");
    assert!(!out.blocks[0].arrangement.starts_with("classic"));
}

#[test]
fn unknown_pages_and_blocks_are_reported() {
    let d = data(&fx::wizard_2014());
    let layout = borealis(false);
    let o = compose_opts(&options());
    assert_eq!(
        adapt_swap(&d, &layout, &o, (9, "a", "b")).unwrap_err(),
        SwapError::NoPage(9)
    );
    assert!(matches!(
        adapt_swap(&d, &layout, &o, (0, "p1-skills", "nope")),
        Err(SwapError::NoBlock { .. })
    ));
    assert_eq!(
        adapt_swap(&d, &layout, &o, (0, "p1-skills", "p1-skills")).unwrap_err(),
        SwapError::SameBlock
    );
}

#[test]
fn alt_arrow_picks_the_nearest_neighbour() {
    let layout = borealis(false);
    // Page 1: abilities (0,5,4,33) touch every block of columns 4-12 down to row 38; the attacks
    // (rows 15-24) share the most rows with them. The stats (4,12,8,3) sit under the vitals.
    assert_eq!(
        nearest_neighbour(&layout, 0, "p1-abilities", Direction::Right).as_deref(),
        Some("p1-attacks")
    );
    assert_eq!(
        nearest_neighbour(&layout, 0, "p1-vitals", Direction::Down).as_deref(),
        Some("p1-stats")
    );
    assert_eq!(
        nearest_neighbour(&layout, 0, "p1-vitals", Direction::Up).as_deref(),
        Some("p1-header")
    );
    assert_eq!(
        nearest_neighbour(&layout, 0, "p1-vitals", Direction::Left).as_deref(),
        Some("p1-abilities")
    );
    assert_eq!(
        nearest_neighbour(&layout, 0, "p1-header", Direction::Up),
        None
    );
    assert_eq!(
        nearest_neighbour(&layout, 0, "p1-skills", Direction::Left),
        None
    );
    // Several blocks right of the skills (4..12 cols, rows 38-58): the largest overlap at the
    // nearest gap wins, here the conditions (rows 36-42 overlap 4) lose to the uses (42-48, 6).
    assert_eq!(
        nearest_neighbour(&layout, 0, "p1-skills", Direction::Right).as_deref(),
        Some("p1-uses")
    );
    assert_eq!(
        nearest_neighbour(&layout, 7, "p1-skills", Direction::Right),
        None
    );
}

/// The sheet-layouts tutorial (2026-12-16): Seraphine's 2024 Borealis layout with Notes resized to
/// 8 x 5 and moved to the bottom of page 1 (rows 53-57), then Attacks dropped on it.
fn tutorial_layout() -> Layout {
    let mut l = borealis(true);
    let notes = l.pages[0]
        .blocks
        .iter_mut()
        .find(|b| b.id == "p1-notes")
        .expect("notes");
    (notes.y, notes.h) = (53, 5);
    l
}

#[test]
fn attacks_swapped_into_an_8_by_5_slot_take_the_arrangement_nearer_to_fitting() {
    use crate::model_fixtures_demo as demo;
    use crate::{Paper, SheetOptions};
    let d = demo::seraphine_2024();
    let layout = tutorial_layout();
    for paper in [Paper::A4, Paper::Letter] {
        let o = compose_opts(&SheetOptions { paper, ..options() });
        // Before the swap the menu already says which arrangement fits that slot better.
        let mut moved = layout.clone();
        for b in &mut moved.pages[0].blocks {
            match b.id.as_str() {
                "p1-attacks" => (b.y, b.h) = (53, 5),
                "p1-notes" => (b.y, b.h) = (15, 10),
                _ => {}
            }
        }
        assert_eq!(
            better_arrangement(&d, &moved, &o, (0, "p1-attacks")).expect("block"),
            Some("compact".to_string()),
            "{paper:?}: the menu marks Name, hit, damage"
        );
        let out = adapt_swap(&d, &layout, &o, (0, "p1-attacks", "p1-notes")).expect("swap");
        assert_exact(&layout, &out.layout, 0, "p1-attacks", "p1-notes");
        let [a, _] = &out.blocks;
        assert_eq!(a.cells, (4, 53, 8, 5), "{paper:?}");
        // Neither arrangement shows every attack in 5 rows at the layout's 7.4 pt (it never shrinks),
        // so the same number continue; the narrow table needs fewer rows for all of them.
        assert_eq!(a.arrangement, "compact", "{paper:?}: {}", out.toast);
        assert!(a.arrangement_changed, "{paper:?}");
        assert!(
            out.toast
                .starts_with("Swapped Weapons & damage cantrips (\u{2192} name, hit, damage, +"),
            "{paper:?}: {}",
            out.toast
        );
        // After the swap the block is on the best one: nothing is marked.
        assert_eq!(
            better_arrangement(&d, &out.layout, &o, (0, "p1-attacks")).expect("block"),
            None,
            "{paper:?}"
        );
    }
}

#[test]
fn a_block_that_fits_at_its_base_size_gets_no_suggestion() {
    let d = data(&fx::wizard_2014());
    let layout = borealis(false);
    let o = compose_opts(&options());
    for b in &layout.pages[0].blocks {
        let better = better_arrangement(&d, &layout, &o, (0, &b.id)).expect("block");
        let report = super::measure(&d, &layout, &o)
            .into_iter()
            .find(|r| r.block_id == b.id);
        let base = b
            .fit
            .as_ref()
            .and_then(|f| f.base)
            .unwrap_or(layout.text.base);
        if report.is_some_and(|r| {
            r.overflow == 0 && r.printed_whole_on.is_none() && r.fitted_size >= base - 0.05
        }) {
            assert_eq!(better, None, "{} fits as it is", b.id);
        }
    }
    assert!(matches!(
        better_arrangement(&d, &layout, &o, (0, "nope")),
        Err(SwapError::NoBlock { .. })
    ));
}
