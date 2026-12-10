//! Golden structural snapshots: a compact, stable text summary of the PDF for
//! {2014, 2024} x {Letter, A4} x {colour, ink} x {fillable, flatten}. Update with
//! `BOREALIS_UPDATE_GOLDEN=1 cargo test -p borealis-sheet --test golden_structure`.

mod common;
mod support;

use borealis_sheet::{render_pdf, Paper, SheetEdition, SheetOptions, SheetTheme};

fn case_name(y2024: bool, a4: bool, ink: bool, fill: bool) -> String {
    format!(
        "{}_{}_{}_{}.txt",
        if y2024 { "2024" } else { "2014" },
        if a4 { "a4" } else { "letter" },
        if ink { "ink" } else { "colour" },
        if fill { "fillable" } else { "flatten" }
    )
}

#[test]
fn structural_goldens_match_and_are_deterministic() {
    let mut failures = Vec::new();
    for y2024 in [false, true] {
        let (c, s) = if y2024 {
            common::wizard_2024()
        } else {
            common::wizard_2014()
        };
        for a4 in [false, true] {
            for ink in [false, true] {
                for fill in [true, false] {
                    let o = SheetOptions {
                        edition: if y2024 {
                            SheetEdition::Y2024
                        } else {
                            SheetEdition::Y2014
                        },
                        paper: if a4 { Paper::A4 } else { Paper::Letter },
                        theme: if ink {
                            SheetTheme::Ink
                        } else {
                            SheetTheme::Colour
                        },
                        form_fillable: fill,
                        ..SheetOptions::default()
                    };
                    let first = support::summary::summarize(&render_pdf(&c, &s, &o).unwrap());
                    let second = support::summary::summarize(&render_pdf(&c, &s, &o).unwrap());
                    let name = case_name(y2024, a4, ink, fill);
                    assert_eq!(first, second, "{name}: summary is not deterministic");
                    if let Err(e) = support::check_text(&name, &first) {
                        failures.push(e);
                    }
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}
