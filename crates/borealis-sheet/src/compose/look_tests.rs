//! The look of composed pages: the general design at 45 is the plain chrome op for op, a class
//! design swaps in its pieces and accent, Classic is black on white without art.

use super::{finish, tint_card_outlines, Look};
use crate::design::{self, accent_rgb, card_outline_rgb};
use crate::layout::grid::Palette;
use crate::model_fixtures::{wizard_2014, wizard_2024};
use crate::model_types::SpellFactsMap;
use crate::pdf::{PageOp, PdfPage};
use crate::sheet_layout::{builtin_for, LayoutEdition, BOREALIS_ID};
use crate::Paper;

/// The Borealis layout's pages with the plain chrome (no design applied).
fn today(ink: bool, y2024: bool) -> Vec<PdfPage> {
    let (pair, edition) = if y2024 {
        (wizard_2024(), LayoutEdition::Y2024)
    } else {
        (wizard_2014(), LayoutEdition::Y2014)
    };
    let data = crate::sheet_data(&pair.0, &pair.1, &SpellFactsMap::new());
    let o = crate::SheetOptions {
        paper: Paper::Letter,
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
    crate::compose::compose(&data, &layout, &opts).pages
}

fn wizard() -> &'static design::ResolvedDesign {
    design::catalogue::find("class.wizard").expect("wizard design")
}

fn colours(ops: &[PageOp]) -> Vec<(f32, f32, f32)> {
    let mut out = Vec::new();
    for op in ops {
        match op {
            PageOp::Text { color, .. } | PageOp::Line { color, .. } => out.push(*color),
            PageOp::Path { paint, .. } => out.extend(paint.fill.into_iter().chain(paint.stroke)),
            PageOp::Rect { fill, stroke, .. } => {
                out.extend(fill.iter().chain(stroke.iter()).copied())
            }
            _ => {}
        }
    }
    out
}

#[test]
fn the_general_accent_from_15_is_todays_gold() {
    let g = design::catalogue::general();
    for ink in [false, true] {
        for amount in [15, 45, 100] {
            assert_eq!(
                accent_rgb(&g, amount, ink),
                Palette::new(ink).gold,
                "ink={ink} {amount}"
            );
        }
    }
}

#[test]
fn the_general_design_at_45_and_up_leaves_todays_pages_as_they_are() {
    let g = design::catalogue::general();
    for (ink, y2024) in [(false, false), (true, true)] {
        for page in today(ink, y2024) {
            for amount in [45, 100] {
                let look = Look::Design { d: &g, amount, ink };
                let after = finish(page.ops.clone(), look, ink);
                assert_eq!(format!("{after:?}"), format!("{:?}", page.ops));
            }
        }
    }
}

#[test]
fn a_class_design_draws_its_ornament_marks_sigils_and_accent() {
    let d = wizard();
    for ink in [false, true] {
        let page = today(ink, false).remove(0);
        let gold = Palette::new(ink).gold;
        let after = finish(page.ops.clone(), Look::Design { d, amount: 45, ink }, ink);
        // Today's divider and sigils are gone (the corners and frame come from the page art).
        let pieces = |ops: &[PageOp]| {
            ops.iter()
                .filter(|o| matches!(o, PageOp::Art { .. }))
                .count()
        };
        assert!(pieces(&after) < pieces(&page.ops));
        assert!(after.iter().any(|o| matches!(o, PageOp::DesignArt(_))));
        // No gold is left; the accent took its place.
        let accent = accent_rgb(d, 45, ink);
        assert!(!colours(&after).contains(&gold) || gold == accent);
        assert!(colours(&after).contains(&accent));
        // The class sigil sits right after the name field, inside the header's gap.
        let name = page
            .ops
            .iter()
            .find_map(|o| match o {
                PageOp::Field(f) if f.name == crate::model_ids::CHAR_NAME => Some(f.x + f.w),
                _ => None,
            })
            .expect("name field");
        let sigil = after.iter().filter_map(|o| match o {
            PageOp::DesignArt(p) => Some(p.x),
            _ => None,
        });
        assert!(
            sigil.into_iter().any(|x| (x - (name + 1.0)).abs() < 0.01),
            "header sigil"
        );
        // Below the sigils' range there is no ornament and the accent is grey.
        let plain = finish(page.ops.clone(), Look::Design { d, amount: 0, ink }, ink);
        assert!(!plain.iter().any(|o| matches!(o, PageOp::DesignArt(_))));
    }
}

#[test]
fn classic_is_black_on_white_without_art() {
    for ink in [false, true] {
        for page in today(ink, false) {
            let after = finish(page.ops, Look::Classic, ink);
            assert!(!after
                .iter()
                .any(|o| matches!(o, PageOp::Art { .. } | PageOp::DesignArt(_))));
            for c in colours(&after) {
                assert!(c == (0.0, 0.0, 0.0) || c == (1.0, 1.0, 1.0), "{c:?}");
            }
            for op in &after {
                if let PageOp::Field(f) = op {
                    assert!(
                        f.frame.is_none_or(|fr| fr.paint.fill.is_none()),
                        "no field tints"
                    );
                }
            }
        }
    }
}

#[test]
fn card_outlines_take_the_design_tint() {
    let d = wizard();
    let rule = Palette::new(false).rule;
    let mut ops = vec![PageOp::Path {
        path: crate::pdf_draw::Path::rounded_rect(10.0, 10.0, 180.0, 240.0, 6.0),
        paint: crate::pdf_draw::Paint {
            stroke: Some(rule),
            width: 0.8,
            ..crate::pdf_draw::Paint::default()
        },
    }];
    let tint = card_outline_rgb(d, 45, false);
    tint_card_outlines(&mut ops, tint, false);
    assert!(matches!(&ops[0], PageOp::Path { paint, .. } if paint.stroke == Some(tint)));
}
