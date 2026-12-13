//! The Classic review set (spec §17.1): the standard fixtures printed with the built-in Classic
//! layout and with today's Borealis layout, as PDFs side by side for the review page.
//!
//! Ignored by default. Run with an output folder:
//! `CLASSIC_REVIEW_OUT=/some/dir cargo test -p borealis-sheet --test classic_review -- --ignored`
//! then rasterise the PDFs (for example `pdftoppm -r 90 -png`).

mod common;

use borealis_sheet::sheet_layout::{builtin_for, LayoutEdition, BOREALIS_ID, CLASSIC_ID};
use borealis_sheet::{render_pdf_composed, SheetContent, SheetLook, SheetOptions};

#[test]
#[ignore = "writes the Classic review set to CLASSIC_REVIEW_OUT"]
fn classic_review_set() {
    let Ok(out) = std::env::var("CLASSIC_REVIEW_OUT") else {
        return;
    };
    std::fs::create_dir_all(&out).expect("output folder");
    let fixtures = [
        ("wizard-2014", common::wizard_2014(), LayoutEdition::Y2014),
        ("wizard-2024", common::wizard_2024(), LayoutEdition::Y2024),
        (
            "fighter-wizard-2014",
            common::fighter_wizard_2014(),
            LayoutEdition::Y2014,
        ),
        (
            "cleric-wizard-2014",
            common::cleric_wizard_2014(),
            LayoutEdition::Y2014,
        ),
        ("cleric-2014", common::cleric_2014(), LayoutEdition::Y2014),
    ];
    let o = SheetOptions::default();
    for (name, (character, snapshot), edition) in fixtures {
        for (style, id) in [("classic", CLASSIC_ID), ("borealis", BOREALIS_ID)] {
            let layout = builtin_for(id, edition).expect("built-in layout");
            let pdf = render_pdf_composed(
                &character,
                &snapshot,
                &o,
                &SheetContent::default(),
                &layout,
                &SheetLook::default(),
            )
            .expect("renders");
            std::fs::write(format!("{out}/{name}-{style}.pdf"), pdf).expect("writes");
        }
    }
}
