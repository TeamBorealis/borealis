//! D1 acceptance: the general design at art amount 45 draws exactly the plain chrome (frame,
//! corners, aurora ribbon, divider ornament, heading stars, ability sigils), on both papers, in
//! colour and ink; and its re-slotted pieces in the art library are today's pieces.

use super::catalogue::general;
use super::page_art::{ability_sigil, heading_mark, ornament, page_art};
use super::pieces::{piece, Tone};
use crate::art::{self, ArtId, ArtSet};
use crate::layout::grid::{Canvas, Palette};
use crate::layout::{chrome, Grid, LayoutOptions};
use crate::model_fixtures::{wizard_2014, wizard_2024};
use crate::model_types::SpellFactsMap;
use crate::pdf::PageOp;
use crate::pdf_draw::Seg;
use crate::sheet_layout::{builtin_for, LayoutEdition, BOREALIS_ID};
use crate::Paper;

const MODES: [(Paper, bool); 4] = [
    (Paper::Letter, false),
    (Paper::Letter, true),
    (Paper::A4, false),
    (Paper::A4, true),
];

/// Page 1 of the Borealis layout drawn with the plain chrome (no design applied): the
/// drawers' own divider, ability sigils and heading stars.
fn today_page1(paper: Paper, ink: bool, edition_2024: bool) -> Vec<PageOp> {
    let (pair, edition) = if edition_2024 {
        (wizard_2024(), LayoutEdition::Y2024)
    } else {
        (wizard_2014(), LayoutEdition::Y2014)
    };
    let data = crate::sheet_data(&pair.0, &pair.1, &SpellFactsMap::new());
    let o = crate::SheetOptions {
        paper,
        theme: if ink {
            crate::SheetTheme::Ink
        } else {
            crate::SheetTheme::Colour
        },
        ..crate::SheetOptions::default()
    };
    let layout = builtin_for(BOREALIS_ID, edition).expect("borealis");
    let opts = crate::compose::ComposeOptions {
        lopts: crate::sheet_render::layout_options(&o),
        pages: o.pages,
        include_unprepared: o.include_non_prepared_spells,
        legacy_spellcasting: o.legacy_spellcasting,
        art: None,
    };
    let mut c = crate::compose::compose(&data, &layout, &opts);
    c.pages.remove(0).ops
}

/// Today's page furniture: the aurora ribbon, frame and corners (`chrome::furniture`), one
/// `/Artifact` sequence.
fn furniture(paper: Paper, ink: bool) -> Vec<PageOp> {
    let o = LayoutOptions {
        paper,
        ink,
        ..LayoutOptions::default()
    };
    let g = Grid::new(paper);
    let mut c = Canvas::new(Palette::new(ink), g.w);
    chrome::furniture(&mut c, &g, &o);
    c.ops
}

fn dbg(ops: &[PageOp]) -> String {
    format!("{ops:#?}")
}

#[test]
fn page_layers_at_45_equal_todays_furniture() {
    let d = general();
    for (paper, ink) in MODES {
        let today = furniture(paper, ink);
        let art = page_art(paper, &d, 45, ink);
        assert!(
            art.under.is_empty(),
            "{paper:?} ink={ink}: nothing under the blocks at 45"
        );
        assert_eq!(art.veil_alpha, 0.0);
        assert_eq!(dbg(&art.over), dbg(&today), "{paper:?} ink={ink}");
    }
}

#[test]
fn page_layers_above_45_keep_todays_furniture_and_add_layers() {
    let d = general();
    for (paper, ink) in MODES {
        let base = furniture(paper, ink);
        let art = page_art(paper, &d, 100, ink);
        // Ribbon, frame and corners stay today's ops, in order; the edge details go between frame
        // and corners.
        let over: Vec<String> = art.over.iter().map(|o| format!("{o:?}")).collect();
        let mut at = 0;
        for k in base.iter().map(|o| format!("{o:?}")) {
            let found = over[at..].iter().position(|o| *o == k);
            assert!(
                found.is_some(),
                "{paper:?} ink={ink}: today's op missing at 100: {}",
                &k[..k.len().min(200)]
            );
            at += found.unwrap_or(0) + 1;
        }
        assert!(
            art.over.iter().any(|o| matches!(o, PageOp::DesignArt(_))),
            "edges at 100"
        );
        assert!(!art.under.is_empty(), "background at 100");
        assert!(art.veil_alpha > 0.79);
    }
}

#[test]
fn header_and_block_pieces_at_45_equal_todays() {
    let d = general();
    for (paper, ink) in MODES {
        let today = today_page1(paper, ink, false);
        let (mut dividers, mut sigils, mut stars) = (0, 0, 0);
        for op in &today {
            match op {
                PageOp::Art {
                    piece, x, y, sx, ..
                } => {
                    let set = if ink { ArtSet::Ink } else { ArtSet::Colour };
                    if std::ptr::eq(*piece, art::piece(set, ArtId::Divider)) {
                        dividers += 1;
                        assert_eq!(
                            dbg(&ornament(&d, 45, ink, (*x, *y), *sx)),
                            dbg(std::slice::from_ref(op))
                        );
                    }
                    for (key, id) in [
                        ("str", ArtId::SigilStr),
                        ("dex", ArtId::SigilDex),
                        ("con", ArtId::SigilCon),
                        ("int", ArtId::SigilInt),
                        ("wis", ArtId::SigilWis),
                        ("cha", ArtId::SigilCha),
                    ] {
                        if std::ptr::eq(*piece, art::piece(set, id)) {
                            sigils += 1;
                            let mine = ability_sigil(&d, 45, ink, key, (*x, *y), *sx);
                            assert_eq!(dbg(&mine), dbg(std::slice::from_ref(op)));
                        }
                    }
                }
                PageOp::Path { path, .. } if path.segs.len() == 9 => {
                    // Today's heading star: an 8-point polygon; its centre is the mean of the points.
                    let pts: Vec<(f32, f32)> = path
                        .segs
                        .iter()
                        .filter_map(|s| match s {
                            Seg::Move(x, y) | Seg::Line(x, y) => Some((*x, *y)),
                            _ => None,
                        })
                        .collect();
                    if pts.len() != 8 {
                        continue;
                    }
                    let cx = pts[0].0; // (cx, cy - r)
                    let cy = pts[2].1; // (cx + r, cy)
                    let mine = heading_mark(&d, 45, ink, (cx, cy));
                    if dbg(&mine) == dbg(std::slice::from_ref(op)) {
                        stars += 1;
                    }
                }
                _ => {}
            }
        }
        assert_eq!(dividers, 1, "{paper:?} ink={ink}: the divider was compared");
        assert_eq!(
            sigils, 6,
            "{paper:?} ink={ink}: six ability sigils compared"
        );
        assert!(
            stars >= 3,
            "{paper:?} ink={ink}: heading stars matched ({stars})"
        );
    }
}

/// The re-slotted general pieces in the art library are today's pieces: same geometry (to the
/// 0.01-unit precision of both tables; circles are rebuilt from centre and radius) and, with the general tones, the same colours.
#[test]
fn general_library_pieces_are_todays_pieces() {
    let pairs = [
        ("general.frame.letter", ArtId::FrameLetter),
        ("general.frame.a4", ArtId::FrameA4),
        ("general.corner", ArtId::Corner),
        ("general.band", ArtId::BorealisRibbon),
        ("general.ornament", ArtId::Divider),
        ("ability.str", ArtId::SigilStr),
        ("ability.dex", ArtId::SigilDex),
        ("ability.con", ArtId::SigilCon),
        ("ability.int", ArtId::SigilInt),
        ("ability.wis", ArtId::SigilWis),
        ("ability.cha", ArtId::SigilCha),
    ];
    for (set, sfx) in [(ArtSet::Colour, ""), (ArtSet::Ink, ".ink")] {
        for (name, id) in pairs {
            let name = name.replacen("general.frame", &format!("general.frame{sfx}"), 1);
            let name = if name.starts_with("general.frame") {
                name
            } else {
                format!("{name}{sfx}")
            };
            let mine = piece(&name).unwrap_or_else(|| panic!("{name} in the library"));
            let today = art::piece(set, id);
            assert_eq!(mine.items.len(), today.paths.len(), "{name}");
            for (a, b) in mine.items.iter().zip(today.paths) {
                let ops: Vec<Seg> = b.ops().map(to_seg).collect();
                assert_eq!(a.segs.len(), ops.len(), "{name}");
                for (s, t) in a.segs.iter().zip(&ops) {
                    assert!(seg_close(s, t), "{name}: {s:?} vs {t:?}");
                }
                assert!((a.alpha - b.alpha).abs() < 1e-6, "{name} alpha");
                assert_eq!(a.stroke.is_some(), b.stroke.is_some(), "{name}");
                if let (Some(w), Some(s)) = (a.stroke, b.stroke) {
                    assert!((w - s.width).abs() < 1e-6, "{name} width");
                }
                let rgb = b.fill.or(b.stroke.map(|s| s.rgb)).expect("painted");
                assert_eq!(
                    general_tone(a.tone, set == ArtSet::Ink),
                    rgb,
                    "{name} colour"
                );
            }
        }
    }
}

fn general_tone(t: Tone, ink: bool) -> [u8; 3] {
    // tools/sheet-art/build.mjs SETS
    match (t, ink) {
        (Tone::Ink, false) => [0x1F, 0x27, 0x2B],
        (Tone::Accent, false) => [0xB3, 0x80, 0x00],
        (Tone::Wash, false) => [0x30, 0x57, 0x54],
        (Tone::Mid, false) => [0x4E, 0x58, 0x5D],
        (Tone::Light, false) => [0xCF, 0xC9, 0xBC],
        (Tone::Ink | Tone::Accent, true) => [0; 3],
        (Tone::Wash, true) => [0x55; 3],
        (Tone::Mid, true) => [0x59; 3],
        (Tone::Light, true) => [0x8C; 3],
        (Tone::Paper, _) => [255; 3],
    }
}

fn seg_close(a: &Seg, b: &Seg) -> bool {
    let c = |x: f32, y: f32| (x - y).abs() <= 0.02;
    match (*a, *b) {
        (Seg::Move(x, y), Seg::Move(u, v)) | (Seg::Line(x, y), Seg::Line(u, v)) => {
            c(x, u) && c(y, v)
        }
        (Seg::Cubic(a1, a2, a3, a4, a5, a6), Seg::Cubic(b1, b2, b3, b4, b5, b6)) => {
            c(a1, b1) && c(a2, b2) && c(a3, b3) && c(a4, b4) && c(a5, b5) && c(a6, b6)
        }
        (Seg::Close, Seg::Close) => true,
        _ => false,
    }
}

fn to_seg(o: art::Op) -> Seg {
    match o {
        art::Op::Move(x, y) => Seg::Move(x, y),
        art::Op::Line(x, y) => Seg::Line(x, y),
        art::Op::Cubic(a, b, c, d, x, y) => Seg::Cubic(a, b, c, d, x, y),
        art::Op::Close => Seg::Close,
    }
}
