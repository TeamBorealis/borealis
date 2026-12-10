//! Relayout timing (#87, spec §20 "Performance"): the editor re-lays a 4-page layout out on every
//! drop within 150 ms. Timed in a release build, so it is ignored in debug runs; CI runs it with
//! `cargo test -p borealis-sheet --release --test perf_compose -- --ignored`.

mod common;

use borealis_sheet::design::DesignChoice;
use borealis_sheet::sheet_layout::{builtin_for, LayoutEdition, BOREALIS_ID};
use borealis_sheet::{compose_preview, compose_report, SheetContent, SheetLook, SheetOptions};
use std::time::{Duration, Instant};

/// The relayout budget (§20).
const BUDGET: Duration = Duration::from_millis(150);
const RUNS: usize = 7;

/// The median of `RUNS` timed runs of `f`, after one warm-up run.
fn median(mut f: impl FnMut()) -> Duration {
    f();
    let mut times: Vec<Duration> = (0..RUNS)
        .map(|_| {
            let t = Instant::now();
            f();
            t.elapsed()
        })
        .collect();
    times.sort();
    times[RUNS / 2]
}

#[test]
#[ignore = "release-mode timing: cargo test -p borealis-sheet --release --test perf_compose -- --ignored"]
fn relayout_of_a_four_page_layout_is_within_budget() {
    let (c, snap) = common::cleric_wizard_2014();
    let layout = builtin_for(BOREALIS_ID, LayoutEdition::Y2014).expect("borealis 2014");
    let options = SheetOptions::default();
    let content = SheetContent::default();
    let look = SheetLook {
        design: DesignChoice::Auto,
        art_amount: 100,
    };
    let report = compose_report(&c, &snap, &options, &content, &layout, &look).expect("composes");
    assert!(report.page_count >= 4, "{} pages", report.page_count);
    let relayout = median(|| {
        compose_report(&c, &snap, &options, &content, &layout, &look).expect("composes");
    });
    let preview = median(|| {
        compose_preview(&c, &snap, &options, &content, &layout, &look).expect("previews");
    });
    println!(
        "{} pages: relayout {relayout:?}, relayout + HTML preview {preview:?}",
        report.page_count
    );
    assert!(relayout < BUDGET, "relayout took {relayout:?}");
    assert!(preview < BUDGET, "relayout and preview took {preview:?}");
}
