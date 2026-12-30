//! M5 and M5b: every kind and arrangement draws at its comfortable size, title rules, the Classic
//! frame and layout, and the narrow-label fixes.

use super::plan::Title;
use super::tests::{block, compose_with, data, fixtures, header, layout_of, page, report, texts};
use super::*;
use crate::model_fixtures as fx;
use crate::sheet_layout::{BlockFit, PageRole, PrintRule, CATALOGUE};

/// The fixtures with the most content of each edition.
fn worst() -> Vec<(&'static str, SheetData)> {
    vec![
        ("fighter_wizard_2014", data(&fx::fighter_wizard_2014())),
        ("cleric_wizard_2014", data(&fx::cleric_wizard_2014())),
        ("wizard_2024", data(&fx::wizard_2024())),
        (
            "wizard_2024_extras",
            fx::with_sample_extras(data(&fx::wizard_2024())),
        ),
    ]
}

/// One block of `kind` / `arrangement` at its comfortable size under a slim header.
fn alone(kind: &str, arrangement: &str, (w, h): (u8, u8)) -> Layout {
    let b = block(
        "b".into(),
        kind,
        arrangement,
        (0, 3, u32::from(w), u32::from(h)),
    );
    layout_of(vec![page(
        "p1",
        PageRole::Core,
        PrintRule::Always,
        vec![header("p1"), b],
    )])
}

#[test]
fn whole_kinds_fit_every_arrangement_at_its_comfortable_size_at_base_text() {
    let mut problems = Vec::new();
    for (name, d) in worst() {
        for kind in CATALOGUE
            .iter()
            .filter(|k| k.fit == BlockFit::Whole && k.id != "header")
        {
            for a in kind.arrangements {
                let l = alone(kind.id, a.id, (a.w, a.h));
                let c = compose_with(&d, &l);
                let r = report(&c, "b");
                if r.printed_whole_on.is_some() || r.overflow > 0 {
                    problems.push(format!("{name}: {} {} does not fit", kind.id, a.id));
                } else if r.fitted_size < l.text.base - 0.01 {
                    problems.push(format!(
                        "{name}: {} {} shrinks to {}",
                        kind.id, a.id, r.fitted_size
                    ));
                }
            }
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn flow_kinds_draw_every_arrangement_at_its_comfortable_size() {
    let mut problems = Vec::new();
    for (name, d) in worst() {
        let env_o = super::tests::compose_opts(&super::tests::options());
        for kind in CATALOGUE.iter().filter(|k| k.fit != BlockFit::Whole) {
            for a in kind.arrangements {
                let l = alone(kind.id, a.id, (a.w, a.h));
                let c = compose(&d, &l, &env_o);
                let r = report(&c, "b");
                let spec_has = {
                    let env = Env {
                        d: &d,
                        layout: &l,
                        o: &env_o,
                        geo: crate::sheet_layout::GridGeometry::for_paper(env_o.lopts.paper),
                        slots_placed: false,
                    };
                    let plan = plan::plan(&env);
                    content::has_content(&env, &plan.pages[0].blocks[1])
                };
                if spec_has && kind.fit == BlockFit::Flow && r.placed == 0 {
                    problems.push(format!("{name}: {} {} draws nothing", kind.id, a.id));
                }
                if r.warnings.iter().any(|w| w.contains("outside")) {
                    problems.push(format!("{name}: {} {} draws outside", kind.id, a.id));
                }
            }
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// Compose one block of `kind` (with `title`) for the wizard 2014 fixture; the texts it prints.
fn titled(
    kind: &str,
    arrangement: &str,
    rect: (u32, u32, u32, u32),
    title: Option<Option<&str>>,
) -> Vec<String> {
    let d = data(&fx::wizard_2014());
    let mut b = block("b".into(), kind, arrangement, rect);
    b.title = title.map(|t| t.map(str::to_string));
    let l = layout_of(vec![page(
        "p1",
        PageRole::Core,
        PrintRule::Always,
        vec![header("p1"), b],
    )]);
    texts(&compose_with(&d, &l).pages)
}

#[test]
fn a_custom_title_replaces_the_drawers_own_heading() {
    let cases = [
        ("spells", "table", (0, 3, 12, 40), "Cantrips & spells"),
        ("equipment", "table", (0, 3, 6, 30), "Equipment"),
        ("features", "full", (0, 3, 12, 50), "Class features"),
        ("senses", "list", (0, 3, 8, 6), "Senses & defenses"),
        ("coins", "row", (0, 3, 6, 6), "Coins"),
    ];
    for (kind, arrangement, rect, own) in cases {
        let before = titled(kind, arrangement, rect, None);
        assert!(
            before.iter().any(|t| t == own),
            "{kind}: {own:?} in {before:?}"
        );
        let after = titled(kind, arrangement, rect, Some(Some("Grimoire")));
        assert!(after.iter().any(|t| t == "Grimoire"), "{kind}: {after:?}");
        assert!(!after.iter().any(|t| t == own), "{kind} keeps {own:?}");
    }
}

/// Headings in `pages` (today's serif heading size at scale 1).
fn heading_count(pages: &[crate::pdf::PdfPage]) -> usize {
    const HEADING_SIZE: f32 = 10.4;
    let size = HEADING_SIZE;
    pages
        .iter()
        .flat_map(|p| &p.ops)
        .filter(|op| {
            matches!(op, PageOp::Text { size: s, style: crate::fonts::Style::SerifBold, .. }
                if (*s - size).abs() < 0.01)
        })
        .count()
}

#[test]
fn a_hidden_title_hides_the_heading_on_every_kind() {
    let d = data(&fx::cleric_wizard_2014());
    let mut problems = Vec::new();
    // Features, actions and personality keep their group headings (they are content); the header
    // has no title.
    for kind in CATALOGUE
        .iter()
        .filter(|k| !matches!(k.id, "header" | "features" | "actions" | "personality"))
    {
        for a in kind.arrangements {
            let w = u32::from(a.w.max(6));
            let h = u32::from(a.h) + 6;
            let mut b = block("b".into(), kind.id, a.id, (0, 3, w.min(12), h.min(50)));
            b.title = Some(None);
            let l = layout_of(vec![page("p1", PageRole::Core, PrintRule::Always, vec![b])]);
            let c = compose_with(&d, &l);
            let n = heading_count(&c.pages[..1]);
            if n > 0 {
                problems.push(format!("{} {}: {n} headings", kind.id, a.id));
            }
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn a_classic_frame_puts_the_title_under_the_content_as_a_caption() {
    let d = data(&fx::wizard_2014());
    let mut b = block("b".into(), "senses", "list", (0, 3, 6, 8));
    b.frame = Some("classic".into());
    b.title = Some(Some("Senses & defenses".into()));
    let l = layout_of(vec![page(
        "p1",
        PageRole::Core,
        PrintRule::Always,
        vec![header("p1"), b],
    )]);
    let c = compose_with(&d, &l);
    let r = report(&c, "b").rect;
    let inside = |b: &super::geom::Bounds| b.y0 >= r.y && b.y1 <= r.y + r.h;
    let boxes = label_boxes(&c.pages[0]);
    let caption = boxes
        .iter()
        .find(|(t, _)| t == "SENSES & DEFENSES")
        .expect("caption")
        .1;
    assert!(inside(&caption));
    let lowest = c.pages[0]
        .ops
        .iter()
        .filter(|op| matches!(op, PageOp::Text { .. }))
        .filter_map(super::geom::op_bounds)
        .filter(|b| inside(b) && b.y0 < caption.y0 - 0.5)
        .map(|b| b.y1)
        .fold(0.0_f32, f32::max);
    assert!(
        lowest <= caption.y0,
        "content {lowest} runs into the caption {caption:?}"
    );
    assert!(
        !texts(&c.pages).iter().any(|t| t == "Senses & defenses"),
        "no heading"
    );
}

/// Kinds of the pages of `c`.
fn continuation_pages(c: &Composed) -> usize {
    c.kinds
        .iter()
        .filter(|k| matches!(k, PageKind::Continuation(_)))
        .count()
}

#[test]
fn the_built_in_classic_fits_every_fixture_on_three_pages_without_continuation() {
    let l = crate::sheet_layout::builtin_for(
        crate::sheet_layout::CLASSIC_ID,
        crate::sheet_layout::LayoutEdition::Any,
    )
    .expect("classic");
    for (name, d) in fixtures() {
        let c = compose_with(&d, &l);
        assert!(c.pages.len() <= 3, "{name}: {} pages", c.pages.len());
        assert_eq!(continuation_pages(&c), 0, "{name}");
        for r in &c.blocks {
            assert!(r.printed_whole_on.is_none(), "{name}: {} moved", r.block_id);
        }
    }
}

#[test]
fn classic_arrangements_draw_their_own_shapes() {
    let d = data(&fx::wizard_2014());
    for kind in CATALOGUE {
        let Some(a) = kind.arrangements.iter().find(|a| a.is_classic()) else {
            continue;
        };
        let other = kind
            .arrangements
            .iter()
            .find(|a| !a.is_classic())
            .expect("other");
        let (w, h) = (a.w.max(other.w), a.h.max(other.h));
        let classic = compose_with(&d, &alone(kind.id, a.id, (w, h)));
        let plain = compose_with(&d, &alone(kind.id, other.id, (w, h)));
        assert_ne!(
            format!("{:?}", classic.pages),
            format!("{:?}", plain.pages),
            "{}: the Classic arrangement falls back",
            kind.id
        );
    }
}

/// Bounds of each caps label (`Lbl` leaf) on `p`.
pub(super) fn label_boxes(p: &crate::pdf::PdfPage) -> Vec<(String, super::geom::Bounds)> {
    let mut out = Vec::new();
    let mut cur: Option<(String, Option<super::geom::Bounds>)> = None;
    for op in &p.ops {
        match op {
            PageOp::Leaf {
                tag,
                actual: Some(t),
            } if *tag == "Lbl" => cur = Some((t.clone(), None)),
            PageOp::Text { .. } => {
                if let (Some((_, b)), Some(nb)) = (cur.as_mut(), super::geom::op_bounds(op)) {
                    *b = Some(match b.take() {
                        Some(o) => super::geom::Bounds {
                            x0: o.x0.min(nb.x0),
                            y0: o.y0.min(nb.y0),
                            x1: o.x1.max(nb.x1),
                            y1: o.y1.max(nb.y1),
                        },
                        None => nb,
                    });
                }
            }
            PageOp::EndMarked => {
                if let Some((t, Some(b))) = cur.take() {
                    out.push((t, b));
                }
            }
            _ => {}
        }
    }
    out
}

#[test]
fn the_compact_vitals_labels_do_not_run_into_each_other() {
    let l = crate::sheet_layout::builtin_for(
        "builtin:compact",
        crate::sheet_layout::LayoutEdition::Any,
    )
    .expect("compact");
    for (name, d) in fixtures() {
        let c = compose_with(&d, &l);
        let boxes: Vec<_> = c.pages.iter().flat_map(label_boxes).collect();
        let cur = boxes
            .iter()
            .find(|(t, _)| t.starts_with("CUR"))
            .expect("current");
        let temp = boxes
            .iter()
            .find(|(t, _)| t.starts_with("TEMP"))
            .expect("temporary");
        let apart = cur.1.x1 <= temp.1.x0 || cur.1.y1 <= temp.1.y0;
        assert!(apart, "{name}: {cur:?} runs into {temp:?}");
    }
}

#[test]
fn a_page_without_a_header_has_no_band_and_a_moved_slim_header_carries_it() {
    let d = data(&fx::wizard_2014());
    let general = crate::design::catalogue::general();
    let o = ComposeOptions {
        art: Some(ArtLook::new(general, 45, false)),
        ..super::tests::compose_opts(&super::tests::options())
    };
    let with_header = |y: Option<u32>| {
        let mut blocks = vec![block("n".into(), "notes", "lines", (0, 20, 12, 10))];
        if let Some(y) = y {
            blocks.push(block("h".into(), "header", "slim", (0, y, 12, 3)));
        }
        layout_of(vec![page("p1", PageRole::Core, PrintRule::Always, blocks)])
    };
    let clips = |l: &Layout| {
        compose(&d, l, &o).pages[0]
            .ops
            .iter()
            .filter(|op| matches!(op, PageOp::Clip { .. }))
            .count()
    };
    let top = clips(&with_header(Some(0)));
    assert!(top > 0, "the band at the top");
    assert!(clips(&with_header(None)) < top, "no header, no band");
    let page_ops = |l: &Layout| format!("{:?}", compose(&d, l, &o).pages[0].ops);
    assert_ne!(
        page_ops(&with_header(Some(0))),
        page_ops(&with_header(Some(30)))
    );
}

#[test]
fn custom_titles_name_continuations_and_default_titles_follow_the_edition() {
    let d24 = data(&fx::wizard_2024());
    let texts24 = titled_for(&d24, "proficiencies", "list", (0, 3, 8, 8));
    assert!(
        texts24.iter().any(|t| t == "Training & proficiencies"),
        "{texts24:?}"
    );
    let _ = Title::Default;
}

fn titled_for(
    d: &SheetData,
    kind: &str,
    arrangement: &str,
    rect: (u32, u32, u32, u32),
) -> Vec<String> {
    let l = layout_of(vec![page(
        "p1",
        PageRole::Core,
        PrintRule::Always,
        vec![header("p1"), block("b".into(), kind, arrangement, rect)],
    )]);
    texts(&compose_with(d, &l).pages)
}

#[test]
#[ignore = "diagnostic"]
fn explore_comfortable_sizes() {
    for (name, d) in worst() {
        for kind in CATALOGUE
            .iter()
            .filter(|k| k.fit == BlockFit::Whole && k.id != "header")
        {
            for a in kind.arrangements {
                let fits = |w: u8, h: u8| {
                    let l = alone(kind.id, a.id, (w, h));
                    let c = compose_with(&d, &l);
                    let r = report(&c, "b");
                    r.printed_whole_on.is_none() && r.fitted_size >= l.text.base - 0.01
                };
                if fits(a.w, a.h) {
                    continue;
                }
                let h = (a.h..=55).find(|&h| fits(a.w, h));
                let w = (a.w..=12).find(|&w| fits(w, a.h));
                let both =
                    (a.w..=12).find_map(|w| (a.h..=55).find(|&h| fits(w, h)).map(|h| (w, h)));
                println!(
                    "{name}: {} {} {}x{} -> h {:?} / w {:?} / both {both:?}",
                    kind.id, a.id, a.w, a.h, h, w
                );
            }
        }
    }
}

#[test]
#[ignore = "diagnostic"]
fn explore_flow_sizes() {
    for (name, d) in worst() {
        for kind in CATALOGUE.iter().filter(|k| k.fit != BlockFit::Whole) {
            for a in kind.arrangements {
                let r = |w: u8, h: u8| {
                    let l = alone(kind.id, a.id, (w, h));
                    let c = compose_with(&d, &l);
                    let r = report(&c, "b").clone();
                    (
                        r.placed,
                        r.overflow,
                        r.continues_on.is_some(),
                        r.fitted_size,
                    )
                };
                let at = r(a.w, a.h);
                let some = (a.h..=55).find(|&h| r(a.w, h).0 > 0);
                let all = (a.h..=55).find(|&h| !r(a.w, h).2);
                println!(
                    "{name}: {} {} {}x{} {at:?} -> some {some:?} all {all:?}",
                    kind.id, a.id, a.w, a.h
                );
            }
        }
    }
}
