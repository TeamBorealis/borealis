//! GitHub #142: text that shrinks as far as the user lets it, blocks placed more than once,
//! feature blocks for one group, the actions block and the trackers block.

use super::tests::{block, compose_with, data, header, layout_of, page, report, texts};
use super::*;
use crate::model_fixtures as fx;
use crate::sheet_layout::{Block, BlockTextFit, PageRole, PrintRule, TEXT_FLOOR_PT};
use serde_json::json;

fn one_page(blocks: Vec<Block>) -> Layout {
    let mut all = vec![header("p1")];
    all.extend(blocks);
    layout_of(vec![page("p1", PageRole::Core, PrintRule::Always, all)])
}

fn with_min(mut b: Block, min: f32) -> Block {
    b.fit = Some(BlockTextFit {
        min: Some(min),
        ..BlockTextFit::default()
    });
    b
}

fn with_option(mut b: Block, key: &str, value: serde_json::Value) -> Block {
    b.options.insert(key.to_string(), value);
    b
}

fn wizard() -> SheetData {
    data(&fx::wizard_2024())
}

/// A character with a feature of every group.
fn every_group() -> SheetData {
    use crate::model_types::FeatureGroup as G;
    let mut d = fx::with_sample_extras(data(&fx::cleric_wizard_2014()));
    for (i, group) in [(1, G::Species), (2, G::Feat), (3, G::Species)] {
        d.features[i].group = group;
    }
    d
}

/// Names of the features whose name field is on the pages.
fn feature_names(c: &Composed) -> Vec<String> {
    field_values(c, |n| n.starts_with("feat.") && n.contains(".name"))
}

fn field_values(c: &Composed, wanted: impl Fn(&str) -> bool) -> Vec<String> {
    c.pages
        .iter()
        .flat_map(|p| &p.ops)
        .filter_map(|op| match op {
            PageOp::Field(f) if wanted(&f.name) => match &f.kind {
                crate::pdf_form::FieldKind::Text(t) => Some(t.value.clone()),
                _ => None,
            },
            _ => None,
        })
        .collect()
}

#[test]
fn a_block_shrinks_below_the_old_floor_when_its_minimum_allows() {
    let d = fx::with_sample_extras(data(&fx::cleric_wizard_2014()));
    let rows = (0, 3, 6, 14);
    let at = |min| {
        let l = one_page(vec![with_min(
            block("f".into(), "features", "full", rows),
            min,
        )]);
        let c = compose_with(&d, &l);
        let r = report(&c, "f").clone();
        (r.overflow, r.fitted_size)
    };
    let (over, _) = at(5.5);
    assert!(over > 0, "the sample must not fit at 5.5 pt");
    let (over, size) = at(TEXT_FLOOR_PT);
    assert_eq!(over, 0, "everything fits once the text may go smaller");
    assert!((TEXT_FLOOR_PT..5.5).contains(&size), "{size}");
}

#[test]
fn gaps_between_features_close_up_with_small_text_only() {
    use crate::layout::page_features::features_flow::{block_gap, BLOCK_GAP, BODY};
    for size in [10.0, 7.4, 6.0, 5.5] {
        assert_eq!(block_gap(size / BODY, false), BLOCK_GAP, "{size} pt");
    }
    assert!(block_gap(4.0 / BODY, false) < BLOCK_GAP);
    assert!(block_gap(3.0 / BODY, false) < block_gap(4.0 / BODY, false));
    assert!(block_gap(1.0, true) < BLOCK_GAP, "tight spacing");
}

#[test]
fn tight_spacing_fits_more_text_at_the_same_size() {
    let d = fx::with_sample_extras(data(&fx::cleric_wizard_2014()));
    let shown = |spacing: Option<&str>| {
        let mut b = with_min(block("f".into(), "features", "full", (0, 3, 6, 18)), 5.5);
        if let Some(s) = spacing {
            b = with_option(b, "spacing", json!(s));
        }
        report(&compose_with(&d, &one_page(vec![b])), "f").overflow
    };
    assert!(shown(Some("tight")) < shown(None));
}

#[test]
fn a_repeated_block_shows_everything_again() {
    let d = wizard();
    for (kind, arrangement, (w, h)) in [
        ("skills", "one-column", (3, 20)),
        ("saves", "column", (3, 8)),
        ("senses", "list", (4, 5)),
        ("proficiencies", "list", (4, 10)),
        ("personality", "column", (6, 30)),
        ("stats", "row", (6, 4)),
        ("vitals", "row", (6, 7)),
    ] {
        let l = one_page(vec![
            block("a".into(), kind, arrangement, (0, 3, w, h)),
            block("b".into(), kind, arrangement, (6, 3, w, h)),
        ]);
        let c = compose_with(&d, &l);
        let (a, b) = (report(&c, "a"), report(&c, "b"));
        assert!(a.placed > 0, "{kind}");
        assert_eq!(a.placed, b.placed, "{kind}: the copy shows the same");
        assert_eq!((a.overflow, b.overflow), (0, 0), "{kind}");
    }
}

#[test]
fn a_repeated_list_still_goes_on_where_the_first_stopped() {
    let d = fx::with_sample_extras(data(&fx::cleric_wizard_2014()));
    let l = one_page(vec![
        with_min(block("a".into(), "features", "full", (0, 3, 6, 20)), 7.0),
        with_min(block("b".into(), "features", "full", (6, 3, 6, 20)), 7.0),
    ]);
    let names = feature_names(&compose_with(&d, &l));
    let mut unique = names.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(names.len(), unique.len(), "no feature prints twice");
}

#[test]
fn a_features_block_can_show_one_group() {
    use crate::model_types::FeatureGroup as G;
    let d = every_group();
    let expected = |groups: &[G]| -> Vec<String> {
        let mut v: Vec<String> = d
            .features
            .iter()
            .filter(|f| groups.contains(&f.group))
            .map(|f| f.shown_name())
            .collect();
        v.sort();
        v
    };
    for (group, groups) in [
        ("class", &[G::Class, G::Subclass][..]),
        ("species", &[G::Species]),
        ("feats", &[G::Feat]),
        ("other", &[G::Background, G::Other]),
    ] {
        let b = with_option(
            block("f".into(), "features", "full", (0, 3, 12, 55)),
            "groups",
            json!(group),
        );
        let mut got = feature_names(&compose_with(&d, &one_page(vec![b])));
        got.sort();
        got.dedup();
        assert_eq!(got, expected(groups), "{group}");
    }
}

#[test]
fn group_blocks_do_not_chain_with_the_catch_all_block() {
    let d = every_group();
    let species = with_option(
        block("s".into(), "features", "summary", (6, 3, 6, 50)),
        "groups",
        json!("species"),
    );
    let all = block("a".into(), "features", "summary", (0, 3, 6, 50));
    let c = compose_with(&d, &one_page(vec![all, species]));
    assert!(report(&c, "s").placed > 0);
    assert!(report(&c, "a").placed > report(&c, "s").placed);
}

#[test]
fn only_blocks_for_every_group_cover_the_features() {
    let part = |id: &str, g: &str, x| {
        with_option(
            block(id.into(), "features", "summary", (x, 3, 3, 20)),
            "groups",
            json!(g),
        )
    };
    let missing = |l: &Layout| {
        crate::sheet_layout::core_kinds_left_out(l)
            .iter()
            .any(|k| k.id == "features")
    };
    let mut blocks = vec![
        part("a", "class", 0),
        part("b", "species", 3),
        part("c", "feats", 6),
    ];
    assert!(
        missing(&one_page(blocks.clone())),
        "background is on no block"
    );
    blocks.push(part("d", "other", 9));
    assert!(!missing(&one_page(blocks)));
}

#[test]
fn the_actions_block_lists_features_by_what_they_take() {
    let mut d = data(&fx::cleric_wizard_2014());
    assert!(!d.actions.is_empty(), "the sample can act");
    d.actions = vec![
        crate::model_types::ActionData {
            kind: crate::model_types::ActionKind::Reaction,
            name: "Parry".into(),
            text: "Halve the damage.".into(),
        },
        crate::model_types::ActionData {
            kind: crate::model_types::ActionKind::Action,
            name: "Turn Undead".into(),
            text: "(1/Short Rest) Undead flee.".into(),
        },
    ];
    for arrangement in ["summary", "names"] {
        let l = one_page(vec![block(
            "x".into(),
            "actions",
            arrangement,
            (0, 3, 6, 20),
        )]);
        let c = compose_with(&d, &l);
        let r = report(&c, "x");
        assert_eq!((r.placed, r.overflow), (2, 0), "{arrangement}");
        let all = format!("{:?}{:?}", texts(&c.pages), field_values(&c, |_| true));
        let at = |s: &str| {
            all.find(s)
                .unwrap_or_else(|| panic!("{arrangement}: no {s}"))
        };
        assert!(at("Turn Undead") > 0 && at("Parry") > 0);
        assert!(all.contains("Reactions") && !all.contains("Bonus actions"));
    }
}

#[test]
fn the_trackers_block_prints_the_play_tab_trackers() {
    use borealis_engine::state::{CustomTracker, TrackerReset};
    let (mut character, snap) = fx::wizard_2024();
    let tracker = |name: &str, max, reset| CustomTracker {
        id: name.to_string(),
        name: name.to_string(),
        max,
        used: 1,
        reset,
        counts_up: false,
        extra: Default::default(),
    };
    character.build.play.trackers = vec![
        tracker("Luck tokens", 3, TrackerReset::LongRest),
        tracker("Doom", 200, TrackerReset::Never),
    ];
    let d = data(&(character, snap));
    let l = one_page(vec![block("t".into(), "trackers", "table", (0, 3, 6, 12))]);
    let c = compose_with(&d, &l);
    let r = report(&c, "t");
    assert_eq!((r.placed, r.overflow), (2, 0));
    assert_eq!(
        field_values(&c, |n| n.starts_with("track.")),
        ["Luck tokens", "Doom"]
    );
    let words = texts(&c.pages).join(" | ");
    assert!(
        words.contains("Long Rest") && words.contains("Max 200"),
        "{words}"
    );
}
