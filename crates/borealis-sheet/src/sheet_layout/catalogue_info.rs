//! The block catalogue and grid constants as the editor reads them (spec §5, §6): the same JSON
//! the app's `layout_catalogue` command returns (`ui/src/api/types/sheetLayout.ts`,
//! `LayoutCatalogue`). [`catalogue_json`] serves tools that write the UI's mock catalogue from
//! Rust (`cargo run -p borealis-sheet --example catalogue_json`).

use super::catalogue::{BlockFit, BlockGroup, CATALOGUE};
use super::model::{
    BLOCK_FLOOR, GRID_COLUMNS, GRID_ROWS, TEXT_BASE_RANGE, TEXT_FLOOR_PT, TEXT_MIN_RANGE,
    TEXT_WARN_PT,
};
use serde::Serialize;

/// One arrangement: id, picker name, comfortable size in cells, Classic family.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ArrangementInfo {
    pub id: &'static str,
    pub name: &'static str,
    pub w: u8,
    pub h: u8,
    pub classic: bool,
}

/// One block kind with its arrangements (the first is the default).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BlockKindInfo {
    pub id: &'static str,
    pub name: &'static str,
    /// `core`, `combat`, `spells`, `gear` or `story`.
    pub group: &'static str,
    /// `flow`, `whole` or `fill`.
    pub fit: &'static str,
    pub repeat: bool,
    pub core: bool,
    /// Frame id (`open`, `card`, `line`, `classic`).
    pub frame: &'static str,
    pub title: Option<&'static str>,
    pub arrangements: Vec<ArrangementInfo>,
}

/// The grid and text limits.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GridInfo {
    pub columns: u32,
    pub rows: u32,
    pub floor: u32,
    pub text_floor: f32,
    pub text_warn: f32,
    pub base_range: (f32, f32),
    pub min_range: (f32, f32),
}

/// Every block kind in palette order, and the grid.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LayoutCatalogue {
    pub kinds: Vec<BlockKindInfo>,
    pub grid: GridInfo,
}

/// The palette group's id in the editor.
#[must_use]
pub fn group_id(g: BlockGroup) -> &'static str {
    match g {
        BlockGroup::Core => "core",
        BlockGroup::CombatAndFeatures => "combat",
        BlockGroup::Spells => "spells",
        BlockGroup::Gear => "gear",
        BlockGroup::Story => "story",
    }
}

/// The fit behaviour's id in the editor.
#[must_use]
pub fn fit_id(f: BlockFit) -> &'static str {
    match f {
        BlockFit::Flow => "flow",
        BlockFit::Whole => "whole",
        BlockFit::Fill => "fill",
    }
}

/// The block catalogue and grid constants for the editor.
#[must_use]
pub fn layout_catalogue() -> LayoutCatalogue {
    let kinds = CATALOGUE
        .iter()
        .map(|k| BlockKindInfo {
            id: k.id,
            name: k.name,
            group: group_id(k.group),
            fit: fit_id(k.fit),
            repeat: k.repeat,
            core: k.core,
            frame: k.frame.id(),
            title: k.title,
            arrangements: k
                .arrangements
                .iter()
                .map(|a| ArrangementInfo {
                    id: a.id,
                    name: a.name,
                    w: a.w,
                    h: a.h,
                    classic: a.is_classic(),
                })
                .collect(),
        })
        .collect();
    LayoutCatalogue {
        kinds,
        grid: GridInfo {
            columns: GRID_COLUMNS,
            rows: GRID_ROWS,
            floor: BLOCK_FLOOR,
            text_floor: TEXT_FLOOR_PT,
            text_warn: TEXT_WARN_PT,
            base_range: TEXT_BASE_RANGE,
            min_range: TEXT_MIN_RANGE,
        },
    }
}

/// [`layout_catalogue`] as pretty JSON (two-space indent, a final newline).
#[must_use]
pub fn catalogue_json() -> String {
    // Serialising plain strings, numbers and options cannot fail.
    let mut s = serde_json::to_string_pretty(&layout_catalogue()).unwrap_or_default();
    s.push('\n');
    s
}
