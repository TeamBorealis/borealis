//! The art amount (§9.9): layer strengths, nothing at 0, the frame weight, the veil, inset of every
//! layer, and the ink-use hint.

use super::amount::{edges_shown, frame_weight, veil_alpha};
use super::catalogue::designs;
use super::ink_use::sample_art_ops;
use super::page_art::{ability_sigil, heading_mark, ornament, page_art, sigil};
use super::{ink_use, layer_strength, ArtLayer, InkTier, ResolvedDesign};
use crate::pdf::PageOp;
use crate::pdf_draw::{Path, Seg, Transform};
use crate::Paper;

#[test]
fn strengths_are_zero_below_one_above_and_monotone_inside() {
    for layer in ArtLayer::ALL {
        let (a, b) = layer.range();
        for v in 0..=100u8 {
            let s = layer_strength(layer, v);
            if v <= a {
                assert_eq!(s, 0.0, "{layer:?} at {v}");
            }
            if v >= b {
                assert_eq!(s, 1.0, "{layer:?} at {v}");
            }
            if v > a && v < b {
                assert!(
                    s > layer_strength(layer, v - 1) && s < 1.0,
                    "{layer:?} rises at {v}"
                );
            }
        }
        assert_eq!(layer_strength(layer, 255), 1.0);
    }
}

#[test]
fn every_step_of_the_slider_changes_something() {
    for v in 0..100u8 {
        assert!(
            ArtLayer::ALL
                .iter()
                .any(|&l| layer_strength(l, v) != layer_strength(l, v + 1)),
            "{v} -> {}",
            v + 1
        );
    }
}

#[test]
fn todays_look_is_45() {
    for layer in [
        ArtLayer::Accent,
        ArtLayer::Frame,
        ArtLayer::Marks,
        ArtLayer::Corners,
        ArtLayer::Sigils,
        ArtLayer::Divider,
        ArtLayer::Band,
    ] {
        assert_eq!(layer_strength(layer, 45), 1.0, "{layer:?}");
    }
    for layer in [ArtLayer::Edges, ArtLayer::Background, ArtLayer::Texture] {
        assert_eq!(layer_strength(layer, 45), 0.0, "{layer:?}");
    }
}

#[test]
fn frame_weight_veil_and_edges_follow_their_layers() {
    assert_eq!(frame_weight(0), 0.5);
    assert_eq!(frame_weight(5), 0.5);
    assert_eq!(frame_weight(30), 1.0);
    for v in 0..=100 {
        assert!((veil_alpha(v) - 0.8 * layer_strength(ArtLayer::Background, v)).abs() < 1e-6);
    }
    assert_eq!(edges_shown(40, 45), (0, 0.0));
    assert_eq!(edges_shown(40, 70), (40, 0.0));
    let (full, part) = edges_shown(40, 57);
    assert!(full > 0 && full < 40 && (0.0..1.0).contains(&part));
}

fn modes() -> Vec<(Paper, bool)> {
    vec![
        (Paper::Letter, false),
        (Paper::Letter, true),
        (Paper::A4, false),
        (Paper::A4, true),
    ]
}

#[test]
fn nothing_is_drawn_at_amount_zero() {
    for d in designs() {
        for (paper, ink) in modes() {
            let art = page_art(paper, d, 0, ink);
            assert!(
                art.under.is_empty()
                    && art.over.is_empty()
                    && art.veil(0.0, 0.0, 9.0, 9.0).is_none(),
                "{}",
                d.id
            );
            assert!(sigil(d, 0, ink, (40.0, 40.0), 36.0).is_empty());
            assert!(ornament(d, 0, ink, (280.0, 76.0), 0.6).is_empty());
            assert!(ability_sigil(d, 0, ink, "str", (40.0, 120.0), 0.2).is_empty());
            assert!(heading_mark(d, 0, ink, (100.0, 100.0)).is_empty());
        }
    }
}

#[test]
fn every_design_draws_every_layer_at_100() {
    for d in designs() {
        for (paper, ink) in modes() {
            let art = page_art(paper, d, 100, ink);
            let forms = |ops: &[PageOp]| {
                ops.iter()
                    .filter(|o| matches!(o, PageOp::DesignArt(_)))
                    .count()
            };
            // Under: background (+ texture in colour).
            assert_eq!(forms(&art.under), if ink { 1 } else { 2 }, "{} under", d.id);
            assert!(!art.over.is_empty(), "{}", d.id);
            assert!(!ornament(d, 100, ink, (280.0, 76.0), 0.6).is_empty());
            assert!(!heading_mark(d, 100, ink, (100.0, 100.0)).is_empty());
            assert_eq!(
                sigil(d, 100, ink, (40.0, 40.0), 36.0).is_empty(),
                d.is_general(),
                "{}",
                d.id
            );
        }
    }
}

/// Page-space bounds of an op's ink (strokes included); a form's clip bounds it.
fn op_bounds(op: &PageOp) -> Option<(f32, f32, f32, f32)> {
    let path_bounds = |path: &Path, t: Transform, half: f32| -> Option<(f32, f32, f32, f32)> {
        let t = t.then_after(path.transform);
        let mut b: Option<(f32, f32, f32, f32)> = None;
        for s in path.segs.iter() {
            let pts: Vec<(f32, f32)> = match *s {
                Seg::Move(x, y) | Seg::Line(x, y) => vec![(x, y)],
                Seg::Cubic(a, c, d, e, x, y) => vec![(a, c), (d, e), (x, y)],
                Seg::Close => vec![],
            };
            for (x, y) in pts {
                let (x, y) = t.apply(x, y);
                b = Some(match b {
                    None => (x - half, y - half, x + half, y + half),
                    Some(q) => (
                        q.0.min(x - half),
                        q.1.min(y - half),
                        q.2.max(x + half),
                        q.3.max(y + half),
                    ),
                });
            }
        }
        b
    };
    let union = |a: Option<(f32, f32, f32, f32)>, b: Option<(f32, f32, f32, f32)>| match (a, b) {
        (Some(a), Some(b)) => Some((a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3))),
        (a, b) => a.or(b),
    };
    match op {
        PageOp::DesignArt(p) => {
            let t = Transform::place(p.x, p.y, p.sx, p.sy);
            let scale = (p.sx.abs() + p.sy.abs()) / 2.0;
            let mut b = None;
            for (path, paint) in &p.form.paths {
                let half = if paint.stroke.is_some() {
                    paint.width * scale / 2.0
                } else {
                    0.0
                };
                b = union(b, path_bounds(path, t, half));
            }
            if let Some(tile) = &p.form.tile {
                let (x, y, w, h) = tile.area;
                b = union(b, Some((x, y, x + w, y + h)));
            }
            match (b, p.form.clip) {
                (Some(b), Some((x, y, w, h))) => {
                    let (a0, a1) = (t.apply(x, y), t.apply(x + w, y + h));
                    Some((
                        b.0.max(a0.0.min(a1.0)),
                        b.1.max(a0.1.min(a1.1)),
                        b.2.min(a0.0.max(a1.0)),
                        b.3.min(a0.1.max(a1.1)),
                    ))
                }
                (b, _) => b,
            }
        }
        PageOp::Art {
            piece,
            x,
            y,
            sx,
            sy,
        } => {
            let t = Transform::place(*x, *y, *sx, *sy);
            let mut b = None;
            for p in piece.paths {
                let (path, paint) = crate::pdf::art_path_paint(p, (sx.abs() + sy.abs()) / 2.0);
                let half = if paint.stroke.is_some() {
                    paint.width / 2.0
                } else {
                    0.0
                };
                b = union(b, path_bounds(&path, t, half));
            }
            b
        }
        PageOp::Path { path, paint } => {
            let half = if paint.stroke.is_some() {
                paint.width / 2.0
            } else {
                0.0
            };
            path_bounds(path, Transform::IDENTITY, half)
        }
        _ => None,
    }
}

#[test]
fn all_art_stays_twelve_points_inside_the_page_at_every_amount() {
    for d in designs() {
        for (paper, ink) in modes() {
            let (w, h) = paper.points();
            for amount in [20, 45, 60, 100] {
                let art = page_art(paper, d, amount, ink);
                // The general ribbon is clipped to its header box: use the clip.
                let mut clip: Option<(f32, f32, f32, f32)> = None;
                for op in art.under.iter().chain(&art.over) {
                    if let PageOp::Clip { path, .. } = op {
                        clip = op_bounds(&PageOp::Path {
                            path: path.clone(),
                            paint: crate::pdf_draw::Paint::default(),
                        });
                        continue;
                    }
                    if matches!(op, PageOp::Restore) {
                        clip = None;
                    }
                    let Some(mut b) = op_bounds(op) else { continue };
                    if let Some(c) = clip {
                        b = (b.0.max(c.0), b.1.max(c.1), b.2.min(c.2), b.3.min(c.3));
                    }
                    assert!(
                        b.0 >= 11.99 && b.1 >= 11.99 && b.2 <= w - 11.99 && b.3 <= h - 11.99,
                        "{} {paper:?} ink={ink} at {amount}: {b:?}",
                        d.id
                    );
                }
            }
        }
    }
}

#[test]
fn ink_use_rises_with_the_amount_and_names_a_tier() {
    let d: &ResolvedDesign = designs()
        .iter()
        .find(|d| d.id == "class.wizard")
        .expect("wizard");
    let zero = ink_use(Paper::Letter, d, 0, false);
    assert_eq!(zero.percent, 0.0);
    assert_eq!(zero.tier, InkTier::Low);
    assert!(zero.pdf_kb < 0.01, "{}", zero.pdf_kb);
    let mut last = 0.0;
    for v in (0..=100).step_by(5) {
        let u = ink_use(Paper::Letter, d, v, false);
        assert!(u.percent + 1e-4 >= last, "{v}");
        last = u.percent;
    }
    let full = ink_use(Paper::Letter, d, 100, false);
    assert!(full.percent > ink_use(Paper::Letter, d, 45, false).percent);
    assert!(full.pdf_kb > ink_use(Paper::Letter, d, 45, false).pdf_kb);
    assert!(full.pdf_kb <= 200.0, "{}", full.pdf_kb);
}

#[test]
fn art_size_budget_holds_for_every_design() {
    // §9.9: background <= 150 KB, texture <= 10 KB, all art at 100 <= +200 KB over 0.
    for d in designs() {
        for (paper, ink) in modes() {
            let all = super::ink_use::art_bytes(&sample_art_ops(paper, d, 100, ink));
            assert!(
                all <= 200 * 1024,
                "{} {paper:?} ink={ink}: {all} bytes",
                d.id
            );
            let art = page_art(paper, d, 100, ink);
            for op in &art.under {
                let b = super::ink_use::art_bytes(std::slice::from_ref(op));
                let is_tex = matches!(op, PageOp::DesignArt(p) if p.form.tile.is_some());
                let cap = if is_tex { 10 * 1024 } else { 150 * 1024 };
                assert!(b <= cap, "{} {paper:?} ink={ink}: layer of {b} bytes", d.id);
            }
        }
    }
}
