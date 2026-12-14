//! Flexible edges: which edges can move, where the solver puts them, and what the Compact
//! layout does with them for a martial and a caster.

use super::*;
use crate::compose::tests::{block, compose_opts, data, header, layout_of, options, page};
use crate::compose::{compose, ComposeOptions, PageKind};
use crate::model_fixtures as fx;
use crate::model_fixtures_demo as demo;
use crate::sheet_layout::{builtin_for, Block, LayoutEdition, PageRole, PrintRule};
use serde_json::Value;

fn flexible(mut b: Block) -> Block {
    b.options.insert(FLEX.to_string(), Value::Bool(true));
    b
}

/// The rows of the moving edges of a one-page layout of `blocks` (under a slim header).
fn edge_rows(blocks: Vec<Block>) -> Vec<(u32, Vec<String>, Vec<String>)> {
    let d = data(&fx::wizard_2014());
    let mut all = vec![header("p1")];
    all.extend(blocks);
    let l = layout_of(vec![page("p1", PageRole::Core, PrintRule::Always, all)]);
    let o: ComposeOptions = compose_opts(&options());
    let env = Env {
        d: &d,
        layout: &l,
        o: &o,
        geo: crate::sheet_layout::GridGeometry::for_paper(o.lopts.paper),
        slots_placed: false,
    };
    let plan = super::super::plan::plan(&env);
    let blocks = &plan.pages[0].blocks;
    let ids = |v: &[usize]| v.iter().map(|&i| blocks[i].id.clone()).collect::<Vec<_>>();
    edges(&plan, blocks)
        .into_iter()
        .map(|e| (e.row, ids(&e.above), ids(&e.below)))
        .collect()
}

#[test]
fn an_edge_moves_only_across_a_straight_cut_of_flexible_blocks() {
    let a = flexible(block("a".into(), "notes", "lines", (0, 3, 8, 10)));
    let b = flexible(block("b".into(), "notes", "lines", (0, 13, 4, 10)));
    let c = flexible(block("c".into(), "notes", "lines", (4, 13, 4, 10)));
    let got = edge_rows(vec![a.clone(), b.clone(), c.clone()]);
    assert_eq!(
        got,
        vec![(13, vec!["a".into()], vec!["b".into(), "c".into()])]
    );
    // A block below that sticks out past the one above: not a straight cut.
    let wide = flexible(block("c".into(), "notes", "lines", (4, 13, 6, 10)));
    assert!(edge_rows(vec![a.clone(), b.clone(), wide]).is_empty());
    // A block that is not flexible holds its edges.
    let fixed = block("c".into(), "notes", "lines", (4, 13, 4, 10));
    assert!(edge_rows(vec![a, b, fixed]).is_empty());
}

/// Two blocks over the rows 0..20, split at designed row 10.
fn stack() -> (Vec<Member>, Vec<Edge>) {
    let members = vec![
        Member {
            block: 0,
            top: End::Fixed(0),
            bottom: End::Edge(0),
        },
        Member {
            block: 1,
            top: End::Edge(0),
            bottom: End::Fixed(20),
        },
    ];
    let edges = vec![Edge {
        row: 10,
        above: vec![0],
        below: vec![1],
    }];
    (members, edges)
}

#[test]
fn an_edge_stays_at_its_design_unless_a_need_moves_it() {
    let (m, e) = stack();
    let designed = [10];
    let keep = [Pull::Designed];
    assert_eq!(place(&m, &e, &designed, &[4, 6], &keep), Some(vec![10]));
    assert_eq!(place(&m, &e, &designed, &[4, 12], &keep), Some(vec![8]));
    assert_eq!(place(&m, &e, &designed, &[13, 4], &keep), Some(vec![13]));
    assert_eq!(place(&m, &e, &designed, &[12, 12], &keep), None);
    // A feature list below pulls the edge up as far as the block above allows.
    assert_eq!(
        place(&m, &e, &designed, &[4, 2], &[Pull::Up]),
        Some(vec![4])
    );
    assert_eq!(
        place(&m, &e, &designed, &[4, 2], &[Pull::Down]),
        Some(vec![18])
    );
}

fn compact() -> crate::sheet_layout::Layout {
    builtin_for("builtin:compact", LayoutEdition::Any).expect("compact")
}

#[test]
fn a_martials_spell_column_gives_its_rows_to_the_features() {
    let d = demo::brannoc_2014();
    let c = compose(&d, &compact(), &compose_opts(&options()));
    assert_eq!(c.kinds, [PageKind::Designed(0)]);
    let rows = |id: &str| {
        let r = c.blocks.iter().find(|r| r.block_id == id).expect(id);
        (r.rect.h / crate::sheet_layout::GridGeometry::for_paper(crate::Paper::Letter).row_pitch)
            .round() as u32
    };
    // The spells stand-in (notes) keeps its heading and two lines; the second features block
    // under it takes the rest of the column.
    assert!(
        rows("p1-spells") >= FILL_NEED - 1,
        "notes {}",
        rows("p1-spells")
    );
    assert!(
        rows("p1-features-more") > 10,
        "features {}",
        rows("p1-features-more")
    );
}

#[test]
fn a_casters_blocks_grow_to_what_they_hold() {
    let d = demo::seraphine_2024();
    let c = compose(&d, &compact(), &compose_opts(&options()));
    assert_eq!(c.kinds, [PageKind::Designed(0)]);
    for r in &c.blocks {
        assert!(
            r.printed_whole_on.is_none() && r.warnings.iter().all(|w| !w.contains("outside")),
            "{r:?}"
        );
    }
}
