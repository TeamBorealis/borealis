//! #87 which renderer prints a character's sheet (spec §9, §10, §13): today's fixed pages, or,
//! while the hidden switch is on, the composed renderer with the app's default layout in the
//! character's look (its design and art amount, else the app default amount).
//!
//! With the switch off every path here is today's `render_html_with` / `render_pdf_with`, byte for
//! byte. M8 removes the switch and the fixed route.

use borealis_character::Character;
use borealis_content::Ruleset;
use borealis_engine::CharacterSnapshot;
use borealis_sheet::design::{DesignChoice, MAX_ART_AMOUNT};
use borealis_sheet::sheet_layout::{Layout, LayoutEdition};
use borealis_sheet::{
    render_html_composed, render_html_with, render_pdf_composed, render_pdf_with, SheetContent,
    SheetError, SheetLook, SheetOptions,
};

use crate::error::ApiResult;
use crate::settings::{SheetEditionSetting, SheetSettings};
use crate::state::AppState;

/// How a sheet prints.
#[derive(Debug, Clone, PartialEq)]
pub enum SheetRoute {
    /// Today's fixed pages (`render_*_with`).
    Fixed,
    /// The composed renderer (`render_*_composed`).
    Composed {
        /// The app's default layout, resolved for the sheet's edition.
        layout: Box<Layout>,
        /// The character's design and art amount.
        look: SheetLook,
    },
}

/// A character's look (§9.2, §9.9): its stored design, and its art amount or the app default.
#[must_use]
pub fn look_of(design: Option<&str>, art: Option<u8>, art_default: u8) -> SheetLook {
    SheetLook {
        design: DesignChoice::from_stored(design),
        art_amount: art.unwrap_or(art_default).min(MAX_ART_AMOUNT),
    }
}

/// `route` with its art drawn at `amount` (the Sheet page's art slider while it moves, §9.9);
/// today's fixed pages and a missing amount leave it as it is.
#[must_use]
pub fn with_art(route: SheetRoute, amount: Option<u8>) -> SheetRoute {
    match (route, amount) {
        (SheetRoute::Composed { layout, look }, Some(a)) => SheetRoute::Composed {
            layout,
            look: SheetLook {
                art_amount: a.min(MAX_ART_AMOUNT),
                ..look
            },
        },
        (route, _) => route,
    }
}

/// The layout edition a sheet prints in: the sheet setting, else the character's rules.
#[must_use]
pub fn layout_edition(setting: SheetEditionSetting, ruleset: Ruleset) -> LayoutEdition {
    match (setting, ruleset) {
        (SheetEditionSetting::Y2014, _) | (SheetEditionSetting::Auto, Ruleset::Dnd2014) => {
            LayoutEdition::Y2014
        }
        _ => LayoutEdition::Y2024,
    }
}

/// The HTML document of a sheet.
///
/// # Errors
/// [`SheetError::NoPages`] when the options leave nothing to render.
pub fn render_html(
    route: &SheetRoute,
    character: &Character,
    snapshot: &CharacterSnapshot,
    options: &SheetOptions,
    content: &SheetContent,
) -> Result<String, SheetError> {
    match route {
        SheetRoute::Fixed => render_html_with(character, snapshot, options, content),
        SheetRoute::Composed { layout, look } => {
            render_html_composed(character, snapshot, options, content, layout, look)
        }
    }
}

/// The PDF of a sheet.
///
/// # Errors
/// [`SheetError::NoPages`] when the options leave nothing to render.
pub fn render_pdf(
    route: &SheetRoute,
    character: &Character,
    snapshot: &CharacterSnapshot,
    options: &SheetOptions,
    content: &SheetContent,
) -> Result<Vec<u8>, SheetError> {
    match route {
        SheetRoute::Fixed => render_pdf_with(character, snapshot, options, content),
        SheetRoute::Composed { layout, look } => {
            render_pdf_composed(character, snapshot, options, content, layout, look)
        }
    }
}

impl AppState {
    /// How character `id` prints with `sheet` settings; `layouts_on` is the hidden switch
    /// (`crate::sheet_features::sheet_layouts()` in the app).
    ///
    /// # Errors
    /// `not_found` when the character is not open.
    pub fn print_route(
        &self,
        id: &str,
        sheet: &SheetSettings,
        layouts_on: bool,
    ) -> ApiResult<SheetRoute> {
        if !layouts_on {
            return Ok(SheetRoute::Fixed);
        }
        let (ruleset, look) = self.read(id, |_, s| {
            let d = &s.character.details;
            Ok((
                s.character.ruleset(),
                look_of(d.sheet_design.as_deref(), d.sheet_art, sheet.art_default),
            ))
        })?;
        let layout = self.effective_layout(layout_edition(sheet.edition, ruleset))?;
        Ok(SheetRoute::Composed {
            layout: Box::new(layout),
            look,
        })
    }
}

#[cfg(test)]
#[path = "sheet_print_tests.rs"]
mod tests;
