//! Sheet designs (#87, spec §9): the art and accent drawn behind and around the blocks.
//!
//! A design fills nine art slots (frame, corner, band, sigil, mark, ornament, edges, background,
//! texture) plus an accent and a wash colour. Designs are data: one manifest per design, compiled
//! in (`crates/borealis-sheet/designs/`), drawing on one generated art library (`art.bin`, from
//! `tools/sheet-art/build.mjs`). There is the general Borealis design (today's art, re-slotted),
//! 12 SRD class designs, a Gunslinger class design and 12 SRD subclass expansions. A character's design is picked by Auto (its
//! highest class, §9.2) or by the user; the art amount (0-100, §9.9) fades the layers in.
//!
//! The engine calls [`resolve_design`] once per sheet, then [`page_art`] per page (drawing the
//! white veil of [`PageArt::veil`] behind each block between the two halves) and the pieces the
//! blocks place ([`sigil`], [`ornament`], [`ability_sigil`], [`heading_mark`]). At amount 45 the
//! general design draws exactly today's chrome.

mod amount;
pub(crate) mod catalogue;
mod ink_use;
mod manifest;
#[allow(dead_code)] // the block engine (M2-M4) draws the art
mod page_art;
mod pieces;
mod resolve;
pub(crate) mod svg;

#[cfg(test)]
mod amount_tests;
#[cfg(test)]
mod general_tests;
#[cfg(test)]
mod manifest_tests;
#[cfg(test)]
mod raster_tests;
#[cfg(test)]
mod resolve_tests;

pub use amount::{
    layer_strength, ArtLayer, CARD_ART_MAX, DEFAULT_ART_AMOUNT, MAX_ART_AMOUNT, VEIL_SHARE,
};
pub use catalogue::list_designs;
pub use ink_use::{ink_use, InkTier, InkUse};
pub use manifest::{DesignKind, GENERAL_ID};
pub use resolve::{resolve_design, DesignChoice, DesignResolution};

#[allow(unused_imports)] // the block engine (M2-M4) places these
pub(crate) use page_art::{
    ability_sigil, accent_rgb, card_outline_rgb, heading_mark, ornament, ornament_size, page_art,
    page_art_at, sigil, BandShift, PageArt, PieceSize,
};
#[allow(unused_imports)] // the HTML emitter (M4) draws design art as inline SVG
pub(crate) use svg::placement_svg;

/// 8-bit sRGB colour.
pub type Rgb = [u8; 3];

/// Art references of the nine slots (piece names in the art library; paper slots get
/// `.letter` / `.a4` appended). `None` = nothing drawn in that slot.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Slots {
    pub frame: Option<String>,
    pub corner: Option<String>,
    pub band: Option<String>,
    pub sigil: Option<String>,
    pub mark: Option<String>,
    pub ornament: Option<String>,
    pub edges: Option<String>,
    pub background: Option<String>,
    pub texture: Option<String>,
}

impl Slots {
    /// The general design's colour slots.
    pub(crate) fn general() -> Slots {
        let s = |k: &str| Some(format!("general.{k}"));
        Slots {
            frame: s("frame"),
            corner: s("corner"),
            band: s("band"),
            sigil: None,
            mark: s("mark"),
            ornament: s("ornament"),
            edges: s("edges"),
            background: s("background"),
            texture: s("texture"),
        }
    }

    /// The `.ink` variants of these slots (no texture in ink).
    pub(crate) fn ink(&self) -> Slots {
        let i = |s: &Option<String>| s.as_ref().map(|s| format!("{s}.ink"));
        Slots {
            frame: i(&self.frame),
            corner: i(&self.corner),
            band: i(&self.band),
            sigil: i(&self.sigil),
            mark: i(&self.mark),
            ornament: i(&self.ornament),
            edges: i(&self.edges),
            background: i(&self.background),
            texture: None,
        }
    }
}

/// A design flattened from its manifests (expansion -> class -> general). The renderer only sees
/// resolved designs.
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedDesign {
    /// `general`, `class.wizard`, `expansion.wizard.evoker`...
    pub id: String,
    /// Display name: "Borealis", "Wizard", "Evoker".
    pub name: String,
    pub kind: DesignKind,
    /// The class design this is (or extends); `None` for the general design.
    pub class_id: Option<String>,
    /// That class design's name ("Wizard").
    pub class_name: Option<String>,
    pub accent: Rgb,
    pub wash: Rgb,
    /// Background opacity at full strength, colour mode.
    pub max_opacity: f32,
    /// Background opacity at full strength, ink mode.
    pub ink_max_opacity: f32,
    /// Class names this design matches (case-insensitive, §9.2).
    pub class_names: Vec<String>,
    /// Subclass names an expansion matches (both SRD versions' names).
    pub subclass_names: Vec<String>,
    /// Art of the colour mode.
    pub art: Slots,
    /// Art of the ink mode (S5).
    pub ink_art: Slots,
}

impl ResolvedDesign {
    /// Whether this is the general Borealis design.
    #[must_use]
    pub fn is_general(&self) -> bool {
        self.kind == DesignKind::General
    }

    /// Display label: "Borealis", "Wizard", "Wizard · Evoker".
    #[must_use]
    pub fn label(&self) -> String {
        match (&self.kind, &self.class_name) {
            (DesignKind::Expansion, Some(c)) => format!("{c} \u{b7} {}", self.name),
            _ => self.name.clone(),
        }
    }

    pub(crate) fn slots(&self, ink: bool) -> &Slots {
        if ink {
            &self.ink_art
        } else {
            &self.art
        }
    }
}

/// One design for the pickers (§9.2).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DesignSummary {
    pub id: String,
    pub name: String,
    pub kind: DesignKind,
    /// For an expansion: its class design's id (pickers group expansions under it).
    pub class_id: Option<String>,
    /// Accent as `#RRGGBB` (picker swatch).
    pub accent: String,
}
