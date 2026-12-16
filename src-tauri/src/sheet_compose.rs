//! #87 the layout editor's engine seams (spec §11, §13): the composed preview of a layout for an
//! open character, the swap on drop (§11.2) and the Alt+arrow neighbour (§11.2.7). The results are
//! the engine's own types (`borealis_sheet::{ComposedPreview, SwapOutcome}`), serialised camelCase.

use borealis_sheet::sheet_layout::Layout;
use borealis_sheet::{
    adapt_swap, better_arrangement, compose_preview, nearest_neighbour, ComposedPreview, Direction,
    PageKind, Paper, SheetInput, SheetLook, SheetOptions, SheetTheme, SwapOutcome,
};
use serde::{Deserialize, Serialize};

use crate::error::{ApiError, ApiResult};
use crate::settings::SheetPaperSetting;
use crate::sheet_api::{sheet_error, sheet_options};
use crate::sheet_print::look_of;
use crate::state::AppState;

/// The look the editor previews (`SheetLook` in the UI).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SheetLookDto {
    /// "auto", "borealis" or a design id.
    pub design: String,
    /// 0-100 (larger values are capped).
    pub art_amount: u8,
}

impl SheetLookDto {
    /// The engine's look.
    #[must_use]
    pub fn look(&self) -> SheetLook {
        look_of(Some(&self.design), Some(self.art_amount), self.art_amount)
    }
}

/// The engine's preview with the printed pages counted by what they are (#87, §7, §11.1), so any
/// view (the editor's page strip and status bar, the Sheet page) shows the same numbers:
/// `pageCount` = `pages.length` = `sheetPageCount` + `cardPageCount`, every page the PDF prints.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ComposedPreviewDto {
    #[serde(flatten)]
    pub preview: ComposedPreview,
    /// The sheet's own pages: designed pages that printed plus their continuation pages.
    pub sheet_page_count: usize,
    /// Pages of spell, item, attack and feature cards after the sheet (the card settings).
    pub card_page_count: usize,
}

impl From<ComposedPreview> for ComposedPreviewDto {
    fn from(preview: ComposedPreview) -> Self {
        let cards = preview
            .pages
            .iter()
            .filter(|p| matches!(p.kind, PageKind::Cards))
            .count();
        Self {
            sheet_page_count: preview.page_count.saturating_sub(cards),
            card_page_count: cards,
            preview,
        }
    }
}

impl std::ops::Deref for ComposedPreviewDto {
    type Target = ComposedPreview;
    fn deref(&self) -> &ComposedPreview {
        &self.preview
    }
}

/// The paper and colour the editor previews in (its toolbar, not the saved settings).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PreviewView {
    pub paper: SheetPaperSetting,
    pub ink: bool,
}

/// The saved options with the editor's colour: Ink while its ink-saving look is on, else Dark
/// when the sheet setting is Dark (S17), else Colour.
fn view_theme(saved: SheetOptions, ink: bool) -> SheetOptions {
    let theme = match (ink, saved.theme) {
        (true, _) => SheetTheme::Ink,
        (false, SheetTheme::Dark) => SheetTheme::Dark,
        (false, _) => SheetTheme::Colour,
    };
    SheetOptions { theme, ..saved }
}

/// The saved sheet options with the editor's paper and colour.
fn view_options(app: &AppState, view: PreviewView) -> ApiResult<SheetOptions> {
    Ok(SheetOptions {
        paper: match view.paper {
            SheetPaperSetting::A4 => Paper::A4,
            SheetPaperSetting::Letter => Paper::Letter,
        },
        ..view_theme(sheet_options(&app.settings()?.sheet), view.ink)
    })
}

/// One swap request: blocks `a` and `b` of designed page `page` (an index into `layout.pages`).
#[derive(Debug, Clone, Copy)]
pub struct SwapPair<'a> {
    pub page: usize,
    pub a: &'a str,
    pub b: &'a str,
}

/// The block Alt+arrow swaps with (§11.2.7), or `None` when nothing lies that way.
#[must_use]
pub fn neighbour_of(
    layout: &Layout,
    page: usize,
    block: &str,
    direction: Direction,
) -> Option<String> {
    nearest_neighbour(layout, page, block, direction)
}

impl AppState {
    /// The editor's preview of `layout` for character `character_id` in `look` (§11.1, §13):
    /// every page as its own HTML document, the block reports, what is not on the sheet, the
    /// design and its ink use.
    ///
    /// # Errors
    /// `not_found` when the character is not open, `invalid_argument` when nothing prints.
    pub fn compose_preview(
        &self,
        character_id: &str,
        layout: &Layout,
        look: &SheetLookDto,
        view: PreviewView,
    ) -> ApiResult<ComposedPreviewDto> {
        let options = view_options(self, view)?;
        let look = look.look();
        self.with_sheet(character_id, |c, snap, content| {
            compose_preview(c, snap, &options, content, layout, &look)
                .map(ComposedPreviewDto::from)
                .map_err(|e| sheet_error(&e))
        })
    }

    /// Drop block `a` on block `b` (§11.2): the rectangles are exchanged exactly and each block
    /// takes the arrangement that measures best for this character.
    ///
    /// # Errors
    /// `not_found` when the character is not open; `invalid_argument` for an unknown page or
    /// block, or a block swapped with itself.
    pub fn adapt_swap(
        &self,
        character_id: &str,
        layout: &Layout,
        look: &SheetLookDto,
        view: PreviewView,
        pair: SwapPair<'_>,
    ) -> ApiResult<SwapOutcome> {
        let options = view_options(self, view)?;
        let look = look.look();
        self.with_sheet(character_id, |character, snapshot, content| {
            let input = SheetInput {
                character,
                snapshot,
                options: &options,
                content,
                look: &look,
            };
            adapt_swap(layout, pair.page, pair.a, pair.b, &input)
                .map_err(|e| ApiError::invalid(format!("Cannot swap: {e}.")))
        })
    }

    /// The arrangement block `block` of designed page `page` fits better for this character, by
    /// the swap's own measure (§11.2.3, §11.2.8): the arrangement menu marks it. `None` when the
    /// block fits as it is or its arrangement is already the best.
    ///
    /// # Errors
    /// `not_found` when the character is not open; `invalid_argument` for an unknown page or block.
    pub fn better_arrangement(
        &self,
        character_id: &str,
        layout: &Layout,
        look: &SheetLookDto,
        view: PreviewView,
        (page, block): (usize, &str),
    ) -> ApiResult<Option<String>> {
        let options = view_options(self, view)?;
        let look = look.look();
        self.with_sheet(character_id, |character, snapshot, content| {
            let input = SheetInput {
                character,
                snapshot,
                options: &options,
                content,
                look: &look,
            };
            better_arrangement(layout, page, block, &input)
                .map_err(|e| ApiError::invalid(format!("Cannot measure the block: {e}.")))
        })
    }
}

#[cfg(test)]
#[path = "sheet_compose_tests.rs"]
mod tests;
