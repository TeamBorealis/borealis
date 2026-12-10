//! Public entry points of the block composer (#87): the PDF of a character printed from a sheet
//! layout, and the report of what became of each block. Additive to the fixed-page renderer
//! ([`crate::render_pdf_with`]), which stays as it is.

use crate::compose::{
    self, place_pictures, ArtLook, BlockReport, ComposeOptions, Composed, PageKind,
};
use crate::design::{resolve_design, DesignChoice, DEFAULT_ART_AMOUNT, MAX_ART_AMOUNT};
use crate::image::decode_portrait;
use crate::layout::{self, Grid};
use crate::sheet_layout::Layout;
use crate::sheet_render::{data_with_companion, layout_options, portrait_bytes};
use crate::{card_model, SheetContent, SheetError, SheetOptions};
use borealis_character::Character;
use borealis_engine::CharacterSnapshot;

/// How a character's sheet looks (spec §9): its design and how much art it prints.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SheetLook {
    /// The design (`details.sheetDesign`).
    pub design: DesignChoice,
    /// Art amount, 0-100 (app default [`DEFAULT_ART_AMOUNT`]).
    pub art_amount: u8,
}

impl Default for SheetLook {
    fn default() -> Self {
        SheetLook {
            design: DesignChoice::General,
            art_amount: DEFAULT_ART_AMOUNT,
        }
    }
}

/// What the composer did with a layout: per block, where it printed and how.
#[derive(Debug, Clone, PartialEq)]
pub struct ComposedReport {
    pub blocks: Vec<BlockReport>,
    /// What each composed page is (cards are not included).
    pub pages: Vec<PageKind>,
    /// Names of core block kinds the layout does not place.
    pub not_on_sheet: Vec<String>,
    /// Pages of the whole document, cards included.
    pub page_count: usize,
}

fn options_for(
    options: &SheetOptions,
    snapshot: &CharacterSnapshot,
    look: &SheetLook,
) -> ComposeOptions {
    let design = resolve_design(&look.design, &snapshot.classes).design;
    ComposeOptions {
        lopts: layout_options(options),
        pages: options.pages,
        include_unprepared: options.include_non_prepared_spells,
        art: Some(ArtLook {
            design,
            amount: look.art_amount.min(MAX_ART_AMOUNT),
        }),
    }
}

/// Compose, add the pictures, the cards and the footers.
fn build(
    character: &Character,
    snapshot: &CharacterSnapshot,
    options: &SheetOptions,
    content: &SheetContent,
    layout: &Layout,
    look: &SheetLook,
) -> Result<
    (
        Composed,
        Vec<crate::image::PdfImage>,
        crate::model_types::SheetData,
    ),
    SheetError,
> {
    let data = data_with_companion(character, snapshot, options, content);
    let o = options_for(options, snapshot, look);
    let mut composed = compose::compose(&data, layout, &o);
    let decode = |p| portrait_bytes(p).and_then(|(m, b)| decode_portrait(m, b));
    let images = place_pictures(
        &mut composed.pages,
        decode(character.portrait.as_ref()),
        decode(content.companion_portrait.as_ref()),
    );
    let g = Grid::new(options.paper);
    let cards = card_model::pages(character, snapshot, options, content);
    composed
        .pages
        .extend(layout::build_cards(&cards, &data, &o.lopts, &g));
    if composed.pages.is_empty() {
        return Err(SheetError::NoPages);
    }
    layout::footers(&mut composed.pages, &g, &data, o.lopts.ink);
    Ok((composed, images, data))
}

/// Render the PDF of `character` printed from `layout` (deterministic).
///
/// # Errors
/// [`SheetError::NoPages`] when the options leave nothing to render.
pub fn render_pdf_composed(
    character: &Character,
    snapshot: &CharacterSnapshot,
    options: &SheetOptions,
    content: &SheetContent,
    layout: &Layout,
    look: &SheetLook,
) -> Result<Vec<u8>, SheetError> {
    let (composed, images, data) = build(character, snapshot, options, content, layout, look)?;
    Ok(layout::write(
        composed.pages,
        images,
        &data,
        &layout_options(options),
    ))
}

/// What printing `character` from `layout` does with each block (for the editor's warnings).
///
/// # Errors
/// [`SheetError::NoPages`] when the options leave nothing to render.
pub fn compose_report(
    character: &Character,
    snapshot: &CharacterSnapshot,
    options: &SheetOptions,
    content: &SheetContent,
    layout: &Layout,
    look: &SheetLook,
) -> Result<ComposedReport, SheetError> {
    let (composed, _, _) = build(character, snapshot, options, content, layout, look)?;
    Ok(ComposedReport {
        page_count: composed.pages.len(),
        blocks: composed.blocks,
        pages: composed.kinds,
        not_on_sheet: composed.not_on_sheet,
    })
}
