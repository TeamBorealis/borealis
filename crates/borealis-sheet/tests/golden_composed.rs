//! Goldens of sheets composed from layouts (spec §20): structure summaries for the Borealis
//! layouts (2014/2024 × Letter/A4 × colour/ink × fillable/flattened) plus the Compact and Blank
//! layouts, and rasters of page 1. The fixed-page goldens stay as they are. Update with
//! `BOREALIS_UPDATE_GOLDEN=1 cargo test -p borealis-sheet --test golden_composed`.

mod common;
mod support;

use borealis_sheet::design::DesignChoice;
use borealis_sheet::sheet_layout::{builtin_for, Layout, LayoutEdition, BOREALIS_ID};
use borealis_sheet::{
    render_pdf_composed, Paper, SheetContent, SheetEdition, SheetLook, SheetOptions, SheetTheme,
};
use support::raster::{decode, diff_share, pdftoppm_available, rasterize, MAX_DIFF_SHARE};
use support::summary::summarize;

struct Case {
    y2024: bool,
    a4: bool,
    ink: bool,
    fill: bool,
}

impl Case {
    fn options(&self) -> SheetOptions {
        SheetOptions {
            edition: if self.y2024 {
                SheetEdition::Y2024
            } else {
                SheetEdition::Y2014
            },
            paper: if self.a4 { Paper::A4 } else { Paper::Letter },
            theme: if self.ink {
                SheetTheme::Ink
            } else {
                SheetTheme::Colour
            },
            form_fillable: self.fill,
            ..SheetOptions::default()
        }
    }

    fn character(
        &self,
    ) -> (
        borealis_character::Character,
        borealis_engine::CharacterSnapshot,
    ) {
        if self.y2024 {
            common::wizard_2024()
        } else {
            common::wizard_2014()
        }
    }
}

fn edition(y2024: bool) -> LayoutEdition {
    if y2024 {
        LayoutEdition::Y2024
    } else {
        LayoutEdition::Y2014
    }
}

fn render(case: &Case, layout: &Layout) -> Vec<u8> {
    let (c, s) = case.character();
    render_pdf_composed(
        &c,
        &s,
        &case.options(),
        &SheetContent::default(),
        layout,
        &SheetLook::default(),
    )
    .expect("renders")
}

/// Every case: the Borealis layout of the edition across paper, theme and form mode, then the
/// Compact and Blank layouts (2024, Letter, colour, fillable).
fn cases() -> Vec<(String, Case, Layout)> {
    let mut out = Vec::new();
    for y2024 in [false, true] {
        let layout = builtin_for(BOREALIS_ID, edition(y2024)).expect("borealis layout");
        for a4 in [false, true] {
            for ink in [false, true] {
                for fill in [true, false] {
                    let name = format!(
                        "composed_{}_{}_{}_{}",
                        if y2024 { "2024" } else { "2014" },
                        if a4 { "a4" } else { "letter" },
                        if ink { "ink" } else { "colour" },
                        if fill { "fillable" } else { "flatten" }
                    );
                    let case = Case {
                        y2024,
                        a4,
                        ink,
                        fill,
                    };
                    out.push((name, case, layout.clone()));
                }
            }
        }
    }
    let presets = [
        ("compact", true),
        ("blank", true),
        ("classic", true),
        ("classic", false),
    ];
    for (id, y2024) in presets {
        let layout = builtin_for(&format!("builtin:{id}"), LayoutEdition::Any).expect(id);
        let case = Case {
            y2024,
            a4: false,
            ink: false,
            fill: true,
        };
        let year = if y2024 { "2024" } else { "2014" };
        out.push((
            format!("composed_{id}_{year}_letter_colour_fillable"),
            case,
            layout,
        ));
    }
    out
}

#[test]
fn composed_structure_goldens_match_and_are_deterministic() {
    let mut failures = Vec::new();
    for (name, case, layout) in cases() {
        let first = render(&case, &layout);
        let second = render(&case, &layout);
        assert!(first == second, "{name}: bytes differ between two runs");
        if let Err(e) = support::check_text(&format!("{name}.txt"), &summarize(&first)) {
            failures.push(e);
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

#[test]
fn composed_raster_goldens_stay_within_tolerance() {
    if !pdftoppm_available() {
        eprintln!("skipped: pdftoppm missing");
        return;
    }
    let tmp = std::env::temp_dir().join(format!("borealis-composed-{}", std::process::id()));
    std::fs::create_dir_all(&tmp).unwrap();
    let mut failures = Vec::new();
    let wanted = |n: &str| n.contains("letter_colour_fillable");
    for (name, case, layout) in cases().into_iter().filter(|(n, ..)| wanted(n)) {
        let pdf = tmp.join(format!("{name}.pdf"));
        std::fs::write(&pdf, render(&case, &layout)).unwrap();
        let png = rasterize(&pdf, 1, &tmp.join(&name));
        let golden_name = format!("raster_{name}_p1.png");
        let golden = support::golden_dir().join(&golden_name);
        if support::updating() {
            std::fs::write(&golden, &png).unwrap();
            continue;
        }
        let Ok(expected) = std::fs::read(&golden) else {
            failures.push(format!(
                "{golden_name}: golden missing; run with {}=1",
                support::UPDATE_VAR
            ));
            continue;
        };
        let share = diff_share(&decode(&expected), &decode(&png));
        if share > MAX_DIFF_SHARE {
            failures.push(format!(
                "{golden_name}: {:.2}% of pixels differ (limit {:.1}%)",
                share * 100.0,
                MAX_DIFF_SHARE * 100.0
            ));
        }
    }
    let _ = std::fs::remove_dir_all(&tmp);
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn the_design_and_art_amount_reach_the_composed_sheet() {
    let case = Case {
        y2024: true,
        a4: false,
        ink: false,
        fill: true,
    };
    let layout = builtin_for(BOREALIS_ID, LayoutEdition::Y2024).expect("layout");
    let (c, s) = case.character();
    let pdf = |design: DesignChoice, art_amount: u8| {
        let look = SheetLook { design, art_amount };
        render_pdf_composed(
            &c,
            &s,
            &case.options(),
            &SheetContent::default(),
            &layout,
            &look,
        )
        .expect("renders")
    };
    let bare = pdf(DesignChoice::Auto, 0);
    let full = pdf(DesignChoice::Auto, 100);
    let general = pdf(DesignChoice::General, 100);
    assert!(full.len() > bare.len(), "art adds to the file");
    assert_ne!(full, general, "the wizard design is not the general one");
    let text_ops = |b: &[u8]| -> Vec<String> {
        summarize(b)
            .lines()
            .filter(|l| l.contains("text-ops") || l.starts_with("pages"))
            .map(str::to_string)
            .collect()
    };
    assert_eq!(
        text_ops(&bare),
        text_ops(&full),
        "the art never changes the text"
    );
}
