//! Public entry points of the block composer (#87): the PDF and the HTML preview of a character
//! printed from a sheet layout, and the report of what became of each block. Additive to the fixed-page renderer
//! ([`crate::render_pdf_with`]), which stays as it is.

use crate::compose::look::{self, Look};
use crate::compose::swap::{SwapError, SwapOutcome};
use crate::compose::{
    self, place_pictures, ArtLook, BlockReport, ComposeOptions, Composed, PageKind,
};
use crate::design::{
    card_outline_rgb, ink_use, resolve_design, DesignChoice, DesignResolution, InkUse,
    CARD_ART_MAX, DEFAULT_ART_AMOUNT, MAX_ART_AMOUNT,
};
use crate::html_emit::{emit_document, EmitDoc, EmitPage};
use crate::image::decode_portrait;
use crate::layout::{self, Grid};
use crate::sheet_layout::{Layout, LayoutStyle};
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

/// Which design a composed sheet drew and why (spec §9.2), for the pickers.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DesignReport {
    /// Design id (`general`, `class.wizard`, `expansion.wizard.evoker`...).
    pub id: String,
    /// Display label ("Borealis", "Wizard", "Wizard · Evoker").
    pub name: String,
    /// Why this design (the Auto line of the picker).
    pub reason: String,
    /// The chosen design is missing on this device and Auto was used.
    pub fell_back: bool,
}

/// One page of the preview: a complete HTML document holding only this page.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewPage {
    pub html: String,
    pub kind: PageKind,
    /// Printed page number (1-based).
    pub number: usize,
}

/// Everything the editor and the Sheet page show for one composition (spec §11, §13).
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ComposedPreview {
    /// Every page, cards included, each as its own document.
    pub pages: Vec<PreviewPage>,
    pub blocks: Vec<BlockReport>,
    /// Names of core block kinds with content for this character that no block shows (§11.3).
    pub not_on_sheet: Vec<String>,
    pub page_count: usize,
    pub design: DesignReport,
    /// The art's print cost (no art in a Classic-style layout).
    pub ink_use: InkUse,
}

fn options_for(options: &SheetOptions, art: ArtLook) -> ComposeOptions {
    ComposeOptions {
        lopts: layout_options(options),
        pages: options.pages,
        include_unprepared: options.include_non_prepared_spells,
        legacy_spellcasting: options.legacy_spellcasting,
        art: Some(art),
    }
}

/// A composed sheet with everything the outputs need.
struct Built {
    composed: Composed,
    images: Vec<crate::image::PdfImage>,
    data: crate::model_types::SheetData,
    resolution: DesignResolution,
    art: ArtLook,
}

/// A card page in the sheet's look: cards follow the art amount up to [`CARD_ART_MAX`] (no band,
/// edges or background on a card, §9.9) and take the design's outline tint.
fn card_look(mut page: crate::pdf::PdfPage, art: &ArtLook, ink: bool) -> crate::pdf::PdfPage {
    let ops = std::mem::take(&mut page.ops);
    if art.classic {
        page.ops = look::finish(ops, Look::Classic, ink);
        return page;
    }
    let amount = art.amount.min(CARD_ART_MAX);
    let d = &art.design;
    let sigils = look::card_sigils(&ops, d, amount, ink);
    page.ops = look::finish(ops, Look::Design { d, amount, ink }, ink);
    page.ops.extend(sigils);
    look::tint_card_outlines(&mut page.ops, card_outline_rgb(d, amount, ink), ink);
    page
}

/// Compose, add the pictures, the cards and the footers.
fn build(
    character: &Character,
    snapshot: &CharacterSnapshot,
    options: &SheetOptions,
    content: &SheetContent,
    layout: &Layout,
    look: &SheetLook,
) -> Result<Built, SheetError> {
    let data = data_with_companion(character, snapshot, options, content);
    let resolution = resolve_design(&look.design, &snapshot.classes);
    let art = ArtLook::new(
        resolution.design.clone(),
        look.art_amount.min(MAX_ART_AMOUNT),
        layout.style == LayoutStyle::Classic,
    );
    let o = options_for(options, art.clone());
    let mut composed = compose::compose(&data, layout, &o);
    let decode = |p| portrait_bytes(p).and_then(|(m, b)| decode_portrait(m, b));
    let images = place_pictures(
        &mut composed.pages,
        decode(character.portrait.as_ref()),
        &content
            .companions
            .iter()
            .map(|c| decode(c.portrait.as_ref()))
            .collect::<Vec<_>>(),
    );
    let g = Grid::new(options.paper);
    let cards = card_model::pages(character, snapshot, options, content);
    let ink = o.lopts.ink;
    composed.pages.extend(
        layout::build_cards(&cards, &data, &o.lopts, &g)
            .into_iter()
            .map(|page| card_look(page, &art, ink)),
    );
    if composed.pages.is_empty() {
        return Err(SheetError::NoPages);
    }
    layout::footers(&mut composed.pages, &g, &data, ink);
    if art.classic {
        // The footers too are black on white.
        for page in &mut composed.pages {
            let ops = std::mem::take(&mut page.ops);
            page.ops = look::finish(ops, Look::Classic, ink);
        }
    }
    if options.theme == crate::SheetTheme::Dark {
        // S17: the finished Colour pages, cards and footers included, on the dark page.
        crate::dark::darken(&mut composed.pages, options.paper);
    }
    Ok(Built {
        composed,
        images,
        data,
        resolution,
        art,
    })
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
    let b = build(character, snapshot, options, content, layout, look)?;
    Ok(layout::write(
        b.composed.pages,
        b.images,
        &b.data,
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
    let b = build(character, snapshot, options, content, layout, look)?;
    Ok(ComposedReport {
        page_count: b.composed.pages.len(),
        blocks: b.composed.blocks,
        pages: b.composed.kinds,
        not_on_sheet: b.composed.not_on_sheet,
    })
}

/// What each page of a built sheet is (cards after the composed pages).
fn page_kinds(b: &Built) -> Vec<PageKind> {
    let mut kinds = b.composed.kinds.clone();
    kinds.resize(b.composed.pages.len(), PageKind::Cards);
    kinds
}

fn kind_name(kind: PageKind) -> &'static str {
    match kind {
        PageKind::Designed(_) => "designed",
        PageKind::Continuation(_) => "continuation",
        PageKind::Cards => "cards",
    }
}

fn emit(b: &Built, options: &SheetOptions, pages: &[EmitPage<'_>]) -> String {
    let title = format!("{} \u{2013} Borealis character sheet", b.data.identity.name);
    let lopts = layout_options(options);
    emit_document(
        &EmitDoc {
            paper: options.paper,
            lang: &lopts.lang,
            title: &title,
            images: &b.images,
        },
        pages,
    )
}

fn emit_pages<'a>(b: &'a Built, kinds: &[PageKind]) -> Vec<EmitPage<'a>> {
    b.composed
        .pages
        .iter()
        .zip(kinds)
        .enumerate()
        .map(|(i, (page, kind))| EmitPage {
            page,
            number: i + 1,
            kind: kind_name(*kind),
        })
        .collect()
}

/// The HTML preview of `character` printed from `layout`: the same pages as
/// [`render_pdf_composed`], as one self-contained document (fonts embedded, no scripts, no
/// fetches).
///
/// # Errors
/// [`SheetError::NoPages`] when the options leave nothing to render.
pub fn render_html_composed(
    character: &Character,
    snapshot: &CharacterSnapshot,
    options: &SheetOptions,
    content: &SheetContent,
    layout: &Layout,
    look: &SheetLook,
) -> Result<String, SheetError> {
    let b = build(character, snapshot, options, content, layout, look)?;
    let kinds = page_kinds(&b);
    Ok(emit(&b, options, &emit_pages(&b, &kinds)))
}

/// The editor's view of a composition: every page as its own HTML document, the block reports,
/// what the layout leaves off the sheet, the design and its ink use.
///
/// # Errors
/// [`SheetError::NoPages`] when the options leave nothing to render.
pub fn compose_preview(
    character: &Character,
    snapshot: &CharacterSnapshot,
    options: &SheetOptions,
    content: &SheetContent,
    layout: &Layout,
    look: &SheetLook,
) -> Result<ComposedPreview, SheetError> {
    let b = build(character, snapshot, options, content, layout, look)?;
    let kinds = page_kinds(&b);
    let pages = emit_pages(&b, &kinds)
        .into_iter()
        .zip(&kinds)
        .map(|(page, kind)| PreviewPage {
            number: page.number,
            kind: *kind,
            html: emit(&b, options, std::slice::from_ref(&page)),
        })
        .collect();
    let d = &b.resolution;
    let amount = if b.art.classic { 0 } else { b.art.amount };
    let ink = options.theme == crate::SheetTheme::Ink;
    Ok(ComposedPreview {
        pages,
        page_count: b.composed.pages.len(),
        blocks: b.composed.blocks.clone(),
        not_on_sheet: b.composed.not_on_sheet.clone(),
        design: DesignReport {
            id: d.design.id.clone(),
            name: d.design.label(),
            reason: d.reason.clone(),
            fell_back: d.fell_back,
        },
        ink_use: ink_use(options.paper, &d.design, amount, ink),
    })
}

/// A character and how its sheet prints: what [`adapt_swap`] measures with.
#[derive(Debug, Clone, Copy)]
pub struct SheetInput<'a> {
    pub character: &'a Character,
    pub snapshot: &'a CharacterSnapshot,
    pub options: &'a SheetOptions,
    pub content: &'a SheetContent,
    pub look: &'a SheetLook,
}

/// Drop block `a` on block `b` of designed page `page` (an index into `layout.pages`) (spec
/// §11.2): the two rectangles are exchanged exactly, no other block changes, and each of the two
/// takes the arrangement that measures best in its new rectangle for this character. The outcome
/// carries the new layout, each block's arrangement, text size and badge, and the toast.
///
/// # Errors
/// [`SwapError`] when the page or a block does not exist, or `a == b`.
pub fn adapt_swap(
    layout: &Layout,
    page: usize,
    a: &str,
    b: &str,
    input: &SheetInput<'_>,
) -> Result<SwapOutcome, SwapError> {
    let (data, options) = measured_with(layout, input);
    compose::swap::adapt_swap(&data, layout, &options, (page, a, b))
}

/// The arrangement block `block` of designed page `page` would fit better in its rectangle, by
/// the same measure a swap uses (spec §11.2.3), or `None` when its current one is the best: the
/// editor marks it "fits better" in the block's arrangement menu (§11.2.8).
///
/// # Errors
/// [`SwapError`] when the page or the block does not exist.
pub fn better_arrangement(
    layout: &Layout,
    page: usize,
    block: &str,
    input: &SheetInput<'_>,
) -> Result<Option<String>, SwapError> {
    let (data, options) = measured_with(layout, input);
    compose::swap::better_arrangement(&data, layout, &options, (page, block))
}

/// The character's sheet data and the compose options a swap measures with.
fn measured_with(
    layout: &Layout,
    input: &SheetInput<'_>,
) -> (crate::model_types::SheetData, ComposeOptions) {
    let data = data_with_companion(
        input.character,
        input.snapshot,
        input.options,
        input.content,
    );
    let design = resolve_design(&input.look.design, &input.snapshot.classes).design;
    let art = ArtLook::new(
        design,
        input.look.art_amount.min(MAX_ART_AMOUNT),
        layout.style == LayoutStyle::Classic,
    );
    (data, options_for(input.options, art))
}

#[cfg(test)]
#[path = "composed_render_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "dark_render_tests.rs"]
mod dark_tests;
