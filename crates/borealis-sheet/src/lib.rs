//! Character sheet rendering from a derived [`CharacterSnapshot`] plus the [`Character`] details.
//!
//! One typed, layout-agnostic model ([`model_types::SheetData`]) is composed onto a sheet layout
//! (spec #87 §13): one display list per page, written as a pure-Rust PDF with subset Noto fonts
//! ([`render_pdf_composed`]) or as self-contained HTML for the in-app preview
//! ([`render_html_composed`]). [`render_pdf`] and [`render_html`] print the built-in Borealis
//! layout for the character's edition. The layout is original to Borealis.

mod art;
#[cfg(test)]
mod attack_edit_tests;
mod base64;
mod bidi;
mod card_model;
mod companion;
mod compose;
mod composed_render;
mod dark;
pub mod design;
mod feature_fold;
mod fonts;
mod html_emit;
mod html_emit_fonts;
#[cfg(test)]
mod html_emit_tests;
mod image;
mod layout;
mod model;
mod model_2014;
mod model_2024;
mod model_common;
#[cfg(test)]
mod model_fixtures;
#[cfg(test)]
mod model_fixtures_demo;
#[cfg(test)]
mod model_fixtures_sweep;
pub mod model_ids;
#[cfg(test)]
mod model_tests;
mod model_text;
pub mod model_types;
mod os_font_paths;
mod os_fonts;
mod pdf;
mod pdf_art;
mod pdf_draw;
mod pdf_fonts;
mod pdf_form;
mod pdf_meta;
mod pdf_tags;
mod portrait_resize;
mod shaping;
pub mod sheet_layout;
mod sheet_render;
mod spell_facts;
mod table_text;

pub use companion::{CompanionEntry, CompanionSheet, CompanionSkillLine};
pub use compose::swap::{nearest_neighbour, Direction, SwapBlock, SwapError, SwapOutcome};
pub use compose::{BlockReport, PageKind};
pub use composed_render::{
    adapt_swap, better_arrangement, compose_preview, compose_report, render_html_composed,
    render_pdf_composed, ComposedPreview, ComposedReport, DesignReport, PreviewPage, SheetInput,
    SheetLook,
};
pub use portrait_resize::{downscale_portrait, ResizedPortrait, MAX_PORTRAIT_EDGE_PX};
pub use spell_facts::{spell_effect, spell_facts};

use borealis_character::Character;
use borealis_engine::CharacterSnapshot;

/// Paper size of the printed sheet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Paper {
    /// US Letter (8.5 x 11 in).
    #[default]
    Letter,
    /// ISO A4 (210 x 297 mm).
    A4,
}

impl Paper {
    /// Page size in PDF points (width, height).
    #[must_use]
    pub fn points(self) -> (f32, f32) {
        match self {
            Paper::Letter => (612.0, 792.0),
            Paper::A4 => (595.0, 842.0),
        }
    }
}

/// Which pages to include.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageSelection {
    /// Page 1: core stats.
    pub core: bool,
    /// Page 2: spellcasting (omitted automatically for non-casters).
    pub spellcasting: bool,
    /// Page 3: inventory and currency.
    pub inventory: bool,
    /// Page 4: background, personality, notes and portrait.
    pub story: bool,
}

impl Default for PageSelection {
    fn default() -> Self {
        Self {
            core: true,
            spellcasting: true,
            inventory: true,
            story: true,
        }
    }
}

/// Which generated card groups to append to the sheet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CardKinds {
    /// One card per known or prepared spell.
    pub spell: bool,
    /// One card per inventory line.
    pub item: bool,
    /// One card per attack.
    pub attack: bool,
    /// One card per displayed feature, trait or feat.
    pub feature: bool,
}

/// Card groups that start on a fresh page (spell cards have no such option).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CardBreaks {
    /// Item cards.
    pub item: bool,
    /// Attack cards.
    pub attack: bool,
    /// Feature cards.
    pub feature: bool,
}

impl Default for CardBreaks {
    fn default() -> Self {
        Self {
            item: true,
            attack: false,
            feature: true,
        }
    }
}

/// Colour treatment of the exported sheet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SheetTheme {
    /// Full-colour light paper (default).
    #[default]
    Colour,
    /// Ink: colourless, monochrome ornaments for black-and-white printing.
    Ink,
    /// Dark page with light ink, for reading on screen (S17, the one exception to S14's white
    /// paper): the Colour sheet passed through the Dark palette ([`crate::dark`]).
    Dark,
}

/// Which rules edition's sheet to draw.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SheetEdition {
    /// Follow the character's ruleset (default).
    #[default]
    Auto,
    /// The 2014 (SRD 5.1) sheet.
    Y2014,
    /// The 2024 (SRD 5.2.1) sheet.
    Y2024,
}

/// Rendering options (remembered per character by the caller).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SheetOptions {
    /// Colour or ink (monochrome) rendering. Honoured by the new layout.
    pub theme: SheetTheme,
    /// Sheet edition override; `Auto` follows the snapshot's ruleset. Honoured by the new layout: the typed model
    /// ([`sheet_data`]) always follows the snapshot ruleset, so the layout picks the page set from this.
    pub edition: SheetEdition,
    /// Paper size.
    pub paper: Paper,
    /// Pages to include: filters the layout's designed pages by role (their continuation pages
    /// follow).
    pub pages: PageSelection,
    /// Fillable form fields (default on); off flattens the PDF to static text. Honoured by the new layout.
    pub form_fillable: bool,
    /// Print the modifier before the score in the ability table.
    pub swap_ability_positions: bool,
    /// List unprepared leveled spells of prepare-casters on the spellcasting page.
    pub include_non_prepared_spells: bool,
    /// Generated card groups.
    pub cards: CardKinds,
    /// Card groups that start on a new page.
    pub cards_new_page: CardBreaks,
    /// Use the single-page basic spellcasting layout.
    pub legacy_spellcasting: bool,
    /// Print a feature and the later features that improve it ("Divine Smite" and "Improved
    /// Divine Smite") as one entry, the upgrade's text appended to it. Off by default: the
    /// features are then listed separately, as the reference app lists them.
    pub fold_feature_upgrades: bool,
}

impl Default for SheetOptions {
    fn default() -> Self {
        Self {
            theme: SheetTheme::default(),
            edition: SheetEdition::default(),
            paper: Paper::default(),
            pages: PageSelection::default(),
            form_fillable: true,
            swap_ability_positions: false,
            include_non_prepared_spells: true,
            cards: CardKinds::default(),
            cards_new_page: CardBreaks::default(),
            legacy_spellcasting: false,
            fold_feature_upgrades: false,
        }
    }
}

/// Text for one card, resolved from the content by the caller.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CardText {
    /// Line under the title (level and school, category).
    pub subtitle: String,
    /// Plain-text description with the key facts.
    pub body: String,
    /// Where the card comes from (source book).
    pub source: String,
}

/// Content-derived card text the snapshot does not carry.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SheetContent {
    /// Spell card text by spell id.
    pub spells: std::collections::HashMap<String, CardText>,
    /// Item card text by item element id.
    pub items: std::collections::HashMap<String, CardText>,
    /// Spell facts by spell id for the typed sheet model (pass to [`sheet_data`]).
    pub spell_facts: model_types::SpellFactsMap,
    /// Every companion of the character, the granted one first (GitHub #109): the Companion
    /// block prints each one's stat block, one after another.
    pub companions: Vec<PrintedCompanion>,
}

/// One companion the sheet prints.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PrintedCompanion {
    /// The creature's stat block (`None` while no creature is chosen: the companion prints
    /// nothing in the Companion block).
    pub sheet: Option<CompanionSheet>,
    /// The companion's picture, printed in its stat block's portrait box (the first companion's
    /// also in a Portrait block showing the companion). A picture without a stat block prints
    /// nothing in the Companion block. Same formats and failure behaviour as the character
    /// portrait (an unreadable picture leaves the box empty).
    pub portrait: Option<borealis_character::Portrait>,
}

/// Rendering failures.
#[derive(Debug, thiserror::Error)]
pub enum SheetError {
    /// Every page was deselected or empty.
    #[error("the sheet has no pages to render with these options")]
    NoPages,
}

/// The typed, edition-aware sheet model: every value and form-field id of the sheet,
/// normalised and independent of layout. The edition follows the snapshot's ruleset.
/// `spell_facts` maps spell ids to content facts and may be empty.
#[must_use]
pub fn sheet_data(
    character: &Character,
    snapshot: &CharacterSnapshot,
    spell_facts: &model_types::SpellFactsMap,
) -> model_types::SheetData {
    sheet_data_for(character, snapshot, spell_facts, SheetEdition::Auto)
}

/// Like [`sheet_data`] with the edition forced (`Auto` follows the snapshot ruleset): the field
/// set and labels are those of the chosen edition even when the character is of the other one.
#[must_use]
pub fn sheet_data_for(
    character: &Character,
    snapshot: &CharacterSnapshot,
    spell_facts: &model_types::SpellFactsMap,
    edition: SheetEdition,
) -> model_types::SheetData {
    model::build_sheet_data(character, snapshot, spell_facts, edition)
}

/// The built-in Borealis layout for the edition the sheet prints in (`options.edition`, `Auto`
/// following the snapshot's ruleset): the layout [`render_pdf`] and [`render_html`] use.
#[must_use]
pub fn default_layout(
    snapshot: &CharacterSnapshot,
    options: &SheetOptions,
) -> sheet_layout::Layout {
    let edition = match options.edition {
        SheetEdition::Auto => match model_common::edition_of(snapshot) {
            model_types::Edition::Dnd2014 => sheet_layout::LayoutEdition::Y2014,
            model_types::Edition::Dnd2024 => sheet_layout::LayoutEdition::Y2024,
        },
        SheetEdition::Y2014 => sheet_layout::LayoutEdition::Y2014,
        SheetEdition::Y2024 => sheet_layout::LayoutEdition::Y2024,
    };
    sheet_layout::builtin_for(sheet_layout::BOREALIS_ID, edition)
        .unwrap_or_else(|| unreachable!("the Borealis layouts are compiled in and tested"))
}

/// Render the HTML preview (a complete, self-contained document): the Borealis layout for the
/// character's edition in the default look ([`render_html_composed`]).
///
/// # Errors
/// [`SheetError::NoPages`] when the options leave nothing to render.
pub fn render_html(
    character: &Character,
    snapshot: &CharacterSnapshot,
    options: &SheetOptions,
) -> Result<String, SheetError> {
    render_html_with(character, snapshot, options, &SheetContent::default())
}

/// [`render_html`] with content-derived card text.
///
/// # Errors
/// [`SheetError::NoPages`] when the options leave nothing to render.
pub fn render_html_with(
    character: &Character,
    snapshot: &CharacterSnapshot,
    options: &SheetOptions,
    content: &SheetContent,
) -> Result<String, SheetError> {
    let layout = default_layout(snapshot, options);
    render_html_composed(
        character,
        snapshot,
        options,
        content,
        &layout,
        &SheetLook::default(),
    )
}

/// Render the PDF (deterministic: no timestamps or random ids): the Borealis layout for the
/// character's edition in the default look ([`render_pdf_composed`]).
///
/// # Errors
/// [`SheetError::NoPages`] when the options leave nothing to render.
pub fn render_pdf(
    character: &Character,
    snapshot: &CharacterSnapshot,
    options: &SheetOptions,
) -> Result<Vec<u8>, SheetError> {
    render_pdf_with(character, snapshot, options, &SheetContent::default())
}

/// [`render_pdf`] with content-derived card text.
///
/// # Errors
/// [`SheetError::NoPages`] when the options leave nothing to render.
pub fn render_pdf_with(
    character: &Character,
    snapshot: &CharacterSnapshot,
    options: &SheetOptions,
    content: &SheetContent,
) -> Result<Vec<u8>, SheetError> {
    let layout = default_layout(snapshot, options);
    render_pdf_composed(
        character,
        snapshot,
        options,
        content,
        &layout,
        &SheetLook::default(),
    )
}
