//! The sheet's drawing kit: the grid and canvas, chrome, the section drawers the block composer
//! ([`crate::compose`]) places on layout blocks, the card pages, tagging and the PDF document.

pub(crate) mod abilities;
mod art_place;
pub(crate) mod chrome;
pub(crate) mod grid;
mod legacy_plan;
pub(crate) mod lists;
pub(crate) mod p1_band;
mod page_cards;
pub(crate) mod page_companion;
pub(crate) mod page_features;
pub(crate) mod page_legacy_spells;
pub(crate) mod page_spells;
pub(crate) mod page_story;
mod tagging;
pub(crate) mod vitals;

use crate::image::PdfImage;
use crate::model_types::SheetData;
use crate::pdf::{FormMode, PdfDocument, PdfPage};
use crate::Paper;

/// Layout options (`SheetOptions` maps onto this).
#[derive(Debug, Clone)]
pub(crate) struct LayoutOptions {
    pub paper: Paper,
    /// Monochrome ink mode: greys only, intricate monochrome art.
    pub ink: bool,
    /// Keep form fields editable (otherwise flatten).
    pub fillable: bool,
    /// Big number is the score and the circle holds the modifier.
    pub swap_ability_positions: bool,
    /// BCP 47 language tag of the content (`/Lang`).
    pub lang: String,
}

impl Default for LayoutOptions {
    fn default() -> Self {
        LayoutOptions {
            paper: Paper::Letter,
            ink: false,
            fillable: true,
            swap_ability_positions: false,
            lang: "en".to_string(),
        }
    }
}

pub(crate) use chrome::footers;
pub(crate) use grid::Grid;
pub(crate) use lists::{notes_to, notes_within, ATTACK_ROW};
pub(crate) use page_cards::build as build_cards;

pub(crate) use tagging::tag_pages;

/// Tag `pages` and serialise them: the one place that turns finished layout pages into a PDF.
pub(crate) fn write(
    mut pages: Vec<PdfPage>,
    images: Vec<PdfImage>,
    data: &SheetData,
    opts: &LayoutOptions,
) -> Vec<u8> {
    let mut doc = document(Vec::new(), images, data, opts);
    let builder = tag_pages(&mut pages, doc.mode);
    doc.pages = pages;
    doc.structure = Some(&builder);
    crate::pdf::write_document(&doc)
}

/// Wrap finished pages (footers already added) into a document.
pub(crate) fn document(
    pages: Vec<PdfPage>,
    images: Vec<PdfImage>,
    data: &SheetData,
    opts: &LayoutOptions,
) -> PdfDocument<'static> {
    let (page_w, page_h) = opts.paper.points();
    PdfDocument {
        page_w,
        page_h,
        pages,
        images,
        title: format!("{} \u{2013} Borealis character sheet", data.identity.name),
        lang: Some(opts.lang.clone()),
        mode: if opts.fillable {
            FormMode::Fillable
        } else {
            FormMode::Flatten
        },
        structure: None,
    }
}
