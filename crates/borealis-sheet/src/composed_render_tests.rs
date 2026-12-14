//! The footer of a composed sheet counts every page the PDF holds: designed pages, their
//! continuation pages and the card pages after them (the editor's page strip shows only the
//! layout's pages, so "Page 1 of 16" with eight layout pages is eight card pages more).

use super::*;
use crate::design::DesignChoice;
use crate::model_fixtures_demo as demo;
use crate::pdf::PageOp;
use crate::sheet_layout::{builtin_for, LayoutEdition};
use crate::{CardKinds, Paper};

#[test]
fn the_footer_counts_the_continuation_and_card_pages() {
    let (c, snap, facts) = demo::loaded(demo::SERAPHINE);
    let layout = builtin_for("builtin:borealis", LayoutEdition::Y2024).expect("borealis");
    let content = SheetContent {
        spell_facts: facts,
        ..SheetContent::default()
    };
    let look = SheetLook {
        design: DesignChoice::Auto,
        art_amount: 100,
    };
    for paper in [Paper::Letter, Paper::A4] {
        // The app's defaults: every card kind on, prepared spells only.
        let options = SheetOptions {
            paper,
            form_fillable: false,
            include_non_prepared_spells: false,
            cards: CardKinds {
                spell: true,
                item: true,
                attack: true,
                feature: true,
            },
            ..SheetOptions::default()
        };
        let b = build(&c, &snap, &options, &content, &layout, &look).expect("builds");
        let total = b.composed.pages.len();
        let composed = b.composed.kinds.len();
        assert!(
            total > composed,
            "{paper:?}: card pages follow the layout's pages"
        );
        for (n, page) in b.composed.pages.iter().enumerate() {
            let footer = format!("Page {} of {total}", n + 1);
            let found = page
                .ops
                .iter()
                .any(|op| matches!(op, PageOp::Text { text, .. } if *text == footer));
            assert!(found, "{paper:?} page {}: no {footer:?}", n + 1);
        }
    }
}
