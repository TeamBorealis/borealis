//! #87 the layout editor's engine seams (spec §11, §13): the composed preview of a layout for an
//! open character, the swap on drop (§11.2) and the Alt+arrow neighbour (§11.2.7). The results are
//! the engine's own types (`borealis_sheet::{ComposedPreview, SwapOutcome}`), serialised camelCase.

use borealis_sheet::sheet_layout::Layout;
use borealis_sheet::{
    adapt_swap, compose_preview, nearest_neighbour, ComposedPreview, Direction, Paper, SheetInput,
    SheetLook, SheetOptions, SheetTheme, SwapOutcome,
};
use serde::Deserialize;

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

/// The paper and colour the editor previews in (its toolbar, not the saved settings).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PreviewView {
    pub paper: SheetPaperSetting,
    pub ink: bool,
}

/// The saved sheet options with the editor's paper and colour.
fn view_options(app: &AppState, view: PreviewView) -> ApiResult<SheetOptions> {
    Ok(SheetOptions {
        paper: match view.paper {
            SheetPaperSetting::A4 => Paper::A4,
            SheetPaperSetting::Letter => Paper::Letter,
        },
        theme: if view.ink {
            SheetTheme::Ink
        } else {
            SheetTheme::Colour
        },
        ..sheet_options(&app.settings()?.sheet)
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
    ) -> ApiResult<ComposedPreview> {
        let options = view_options(self, view)?;
        let look = look.look();
        self.with_sheet(character_id, |c, snap, content| {
            compose_preview(c, snap, &options, content, layout, &look).map_err(|e| sheet_error(&e))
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
}

#[cfg(test)]
#[path = "sheet_compose_tests.rs"]
mod tests;
