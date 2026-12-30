//! The layout file model (spec §8): a versioned JSON document of designed pages and their blocks.
//!
//! Unknown keys at every level are kept in `extra` and written back unchanged, so a file made by a
//! newer Borealis survives a round trip through an older one. Open sets (block kind, arrangement,
//! frame) are stored as strings for the same reason; closed sets with meaning (page role, print rule,
//! style, edition) are enums.

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value};

use super::catalogue::{block_kind, BlockKind, Frame};

/// The `format` value of every layout file.
pub const LAYOUT_FORMAT: &str = "borealis.sheet-layout";
/// The layout format version this build reads and writes.
pub const LAYOUT_VERSION: u32 = 1;
/// File name extension of exported layouts.
pub const LAYOUT_FILE_EXTENSION: &str = ".sheet-layout.json";
/// Grid columns (one grid for every paper, §5).
pub const GRID_COLUMNS: u32 = 12;
/// Grid rows.
pub const GRID_ROWS: u32 = 58;
/// The structural floor: no block is narrower or shorter than this many cells (§6).
pub const BLOCK_FLOOR: u32 = 2;
/// Absolute floor of a block's body text in points (§7 rule 4; 5.5 until 1.6.1, GitHub #142). The user
/// decides how small is still readable; the editor warns below [`TEXT_WARN_PT`].
pub const TEXT_FLOOR_PT: f32 = 3.0;
/// The size a label or a single value shrinks to on its own to fit its room before it takes a short
/// form or wraps (§7 rule 11). Text the block's scale already made smaller is not made larger.
pub const LABEL_FLOOR_PT: f32 = 5.5;
/// Below this size the editor warns "may be hard to read in print".
pub const TEXT_WARN_PT: f32 = 6.0;
/// Allowed range of a base text size, in points (§8).
pub const TEXT_BASE_RANGE: (f32, f32) = (6.0, 10.0);
/// Allowed range of a minimum text size, in points (§8).
pub const TEXT_MIN_RANGE: (f32, f32) = (TEXT_FLOOR_PT, 8.0);

/// A sheet layout: a named list of designed pages. Carries no design (§8).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Layout {
    /// Always [`LAYOUT_FORMAT`].
    pub format: String,
    /// Format version ([`LAYOUT_VERSION`]).
    pub version: u32,
    /// Stable id (a UUID for user layouts, `builtin:*` for built-ins).
    pub id: String,
    /// Display name.
    pub name: String,
    /// One-paragraph description.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// Who made it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub author: String,
    /// App version that wrote it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub created_with: String,
    /// Borealis or Classic rules for frames, art and swaps (§8, §9.10).
    #[serde(default, skip_serializing_if = "LayoutStyle::is_default")]
    pub style: LayoutStyle,
    /// Which characters may use it.
    #[serde(default)]
    pub edition: LayoutEdition,
    /// Always 12 x 58 in version 1.
    #[serde(default)]
    pub grid: GridSize,
    /// Layout-wide text sizes a block may override.
    #[serde(default)]
    pub text: TextSizes,
    /// Designed pages, in print order.
    pub pages: Vec<LayoutPage>,
    /// Continuation page settings.
    #[serde(default)]
    pub continuation: Continuation,
    /// Keys this version does not know, kept for the round trip.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Look family of a layout (§8 `style`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LayoutStyle {
    /// Borealis frames and the character's design.
    #[default]
    Borealis,
    /// Classic: plain black-and-white frames, no design art (§9.10).
    Classic,
}

impl LayoutStyle {
    fn is_default(&self) -> bool {
        *self == LayoutStyle::Borealis
    }
}

/// Which characters a layout serves (§8 `edition`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum LayoutEdition {
    /// Every character.
    #[default]
    #[serde(rename = "any")]
    Any,
    /// Only 2014 (SRD 5.1) characters.
    #[serde(rename = "2014")]
    Y2014,
    /// Only 2024 (SRD 5.2.1) characters.
    #[serde(rename = "2024")]
    Y2024,
}

/// The grid size recorded in the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct GridSize {
    /// Columns.
    pub columns: u32,
    /// Rows.
    pub rows: u32,
}

impl Default for GridSize {
    fn default() -> Self {
        GridSize {
            columns: GRID_COLUMNS,
            rows: GRID_ROWS,
        }
    }
}

/// Layout-wide body text sizes (§8 `text`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TextSizes {
    /// Base body size, 6-10 pt.
    pub base: f32,
    /// Smallest size text fit may shrink to, 3-8 pt.
    pub min: f32,
    /// Keys this version does not know.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Default for TextSizes {
    fn default() -> Self {
        TextSizes {
            base: 7.4,
            min: 6.0,
            extra: Map::new(),
        }
    }
}

/// Continuation page settings (§7 rule 5).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Continuation {
    /// Text columns of the continued sections, 1-3.
    pub columns: u32,
    /// Keys this version does not know.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Default for Continuation {
    fn default() -> Self {
        Continuation {
            columns: 2,
            extra: Map::new(),
        }
    }
}

/// What a designed page holds, used by the page selection (§4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PageRole {
    /// The character page.
    Core,
    /// Features and traits.
    Features,
    /// Spellcasting.
    Spells,
    /// Gear.
    Inventory,
    /// Story, appearance, companion.
    Story,
    /// Anything else.
    Other,
}

/// When a designed page prints (§4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PrintRule {
    /// Always.
    #[default]
    Always,
    /// Only when one of its blocks has content (§7 rule 9).
    HasContent,
}

/// One designed page.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LayoutPage {
    /// Page id, unique in the layout.
    pub id: String,
    /// Role for page selection.
    pub role: PageRole,
    /// Print rule.
    #[serde(default)]
    pub print: PrintRule,
    /// Blocks on the page.
    pub blocks: Vec<Block>,
    /// Explicit reading order (block ids); absent = top edge, then start edge (§7 rule 1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order: Option<Vec<String>>,
    /// Keys this version does not know.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// What an empty block shows (§6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WhenEmpty {
    /// Draw the frame and heading.
    #[default]
    Frame,
    /// Leave the space blank.
    Blank,
}

/// Per-block text fit (§6, §7 rule 3).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct BlockTextFit {
    /// Shrink the body text to fit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shrink: Option<bool>,
    /// Smallest size, overriding the layout's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<f32>,
    /// Base size, overriding the layout's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base: Option<f32>,
    /// Keys this version does not know.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// One block placed on whole grid cells.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Block {
    /// Block id, unique in the layout.
    pub id: String,
    /// Catalogue kind id ([`super::CATALOGUE`]); an unknown kind is kept and left blank.
    pub kind: String,
    /// Start column (0-based).
    pub x: i64,
    /// Top row (0-based).
    pub y: i64,
    /// Width in cells.
    pub w: i64,
    /// Height in cells.
    pub h: i64,
    /// Arrangement id; absent = the kind's default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arrangement: Option<String>,
    /// Kind-specific options (e.g. `{"sort": "name"}`); `"setting"` = follow the sheet settings.
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub options: Map<String, Value>,
    /// Text fit overrides.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fit: Option<BlockTextFit>,
    /// Frame id; absent = the kind's default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frame: Option<String>,
    /// Heading: absent = the kind's default, `null` = hidden, a string = custom.
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    pub title: Option<Option<String>>,
    /// What an empty block shows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when_empty: Option<WhenEmpty>,
    /// Keys this version does not know.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Deserialize a key that is present (even as `null`) as `Some`, so `title: null` differs from no title.
fn present<'de, D, T>(d: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    T::deserialize(d).map(Some)
}

impl Block {
    /// The catalogue kind, or `None` for a kind this version does not know.
    #[must_use]
    pub fn catalogue_kind(&self) -> Option<&'static BlockKind> {
        block_kind(&self.kind)
    }

    /// The effective frame: the stored one when known, else the kind's default (Open for unknown kinds).
    #[must_use]
    pub fn effective_frame(&self) -> Frame {
        self.frame
            .as_deref()
            .and_then(Frame::parse)
            .or_else(|| self.catalogue_kind().map(|k| k.frame))
            .unwrap_or(Frame::Open)
    }

    /// The effective heading: `None` when hidden or the kind has none.
    #[must_use]
    pub fn effective_title(&self) -> Option<&str> {
        match &self.title {
            Some(t) => t.as_deref(),
            None => self.catalogue_kind().and_then(|k| k.title),
        }
    }

    /// The effective arrangement id: the stored one when the kind knows it, else the kind's default.
    #[must_use]
    pub fn effective_arrangement(&self) -> Option<&'static str> {
        let kind = self.catalogue_kind()?;
        let stored = self
            .arrangement
            .as_deref()
            .and_then(|a| kind.arrangement(a));
        Some(stored.unwrap_or_else(|| kind.default_arrangement()).id)
    }

    /// Whether this block's rectangle shares a cell with `other`'s.
    #[must_use]
    pub fn overlaps(&self, other: &Block) -> bool {
        self.x < other.x + other.w
            && other.x < self.x + self.w
            && self.y < other.y + other.h
            && other.y < self.y + self.h
    }
}

impl Layout {
    /// The layout as pretty JSON with a final newline: the file form of [`LAYOUT_FILE_EXTENSION`].
    #[must_use]
    pub fn to_json(&self) -> String {
        // Serializing plain data with string keys cannot fail.
        let mut s = serde_json::to_string_pretty(self).unwrap_or_default();
        s.push('\n');
        s
    }
}
