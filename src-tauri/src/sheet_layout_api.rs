//! #87 sheet layouts for the UI (spec §10, §10.1, §11.3): the picker list, the app-wide default and
//! the Classic switch, save (built-ins save as copies), import with its report, delete, export.
//!
//! The rules live in pure functions over a [`Library`] (built-ins + the user's files) and a
//! [`DefaultChoice`] (the two settings), so they are tested without an app; the `AppState` methods
//! at the bottom load, apply and persist.

use std::collections::HashSet;
use std::path::PathBuf;

use borealis_sheet::sheet_layout::{
    block_kind, builtin_for, builtin_layouts, is_builtin_id, parse_layout, Block, BlockFit,
    BlockGroup, Layout, LayoutEdition, LayoutImport, LayoutStyle, ProblemAction, BLOCK_FLOOR,
    BOREALIS_ID, CATALOGUE, CLASSIC_ID, GRID_COLUMNS, GRID_ROWS, LAYOUT_FILE_EXTENSION,
    MAX_NAME_CHARS, TEXT_BASE_RANGE, TEXT_FLOOR_PT, TEXT_MIN_RANGE, TEXT_WARN_PT,
};
use serde::{Deserialize, Serialize};

use crate::error::{ApiError, ApiResult};
use crate::sheet_layout_store::{self as store, StoredLayout};
use crate::state::AppState;

/// Shown when the default layout is not on this device (§10 "Missing layout").
pub const MISSING_NOTE: &str =
    "Your default layout is not on this device, so the sheet uses Borealis.";
/// Ids of the Borealis edition pair; the picker shows them as one entry, [`BOREALIS_ID`].
const BOREALIS_PAIR: [&str; 2] = ["builtin:borealis-2024", "builtin:borealis-2014"];

/* ---------- DTOs (ui/src/api/types/sheetLayout.ts) ---------- */

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ThumbBlock {
    pub kind: String,
    pub x: i64,
    pub y: i64,
    pub w: i64,
    pub h: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ThumbPage {
    pub blocks: Vec<ThumbBlock>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LayoutSummary {
    pub id: String,
    pub name: String,
    pub description: String,
    pub author: String,
    pub builtin: bool,
    pub style: LayoutStyle,
    pub edition: LayoutEdition,
    pub thumbnail: Vec<ThumbPage>,
    pub edited_ms: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LayoutList {
    pub layouts: Vec<LayoutSummary>,
    pub default_id: String,
    pub effective_id: String,
    pub classic: bool,
    pub note: Option<String>,
    pub leaves_out: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LayoutSaved {
    pub layout: Layout,
    pub copied: bool,
    pub list: LayoutList,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LayoutProblemInfo {
    pub page: Option<usize>,
    pub block: Option<usize>,
    pub message: String,
    pub action: &'static str,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct UnplacedBlockInfo {
    pub page: usize,
    pub block: Block,
}

/// What to do when an imported layout has the id of one already here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LayoutConflict {
    Replace,
    KeepBoth,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LayoutImportResult {
    pub status: &'static str,
    pub layout: Layout,
    pub summary: LayoutSummary,
    pub problems: Vec<LayoutProblemInfo>,
    pub unplaced: Vec<UnplacedBlockInfo>,
    pub existing_name: Option<String>,
    pub list: LayoutList,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ArrangementInfo {
    pub id: &'static str,
    pub name: &'static str,
    pub w: u8,
    pub h: u8,
    pub classic: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BlockKindInfo {
    pub id: &'static str,
    pub name: &'static str,
    pub group: &'static str,
    pub fit: &'static str,
    pub repeat: bool,
    pub core: bool,
    pub frame: &'static str,
    pub title: Option<&'static str>,
    pub arrangements: Vec<ArrangementInfo>,
}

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

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LayoutCatalogue {
    pub kinds: Vec<BlockKindInfo>,
    pub grid: GridInfo,
}

/* ---------- The catalogue ---------- */

fn group_id(g: BlockGroup) -> &'static str {
    match g {
        BlockGroup::Core => "core",
        BlockGroup::CombatAndFeatures => "combat",
        BlockGroup::Spells => "spells",
        BlockGroup::Gear => "gear",
        BlockGroup::Story => "story",
    }
}

fn fit_id(f: BlockFit) -> &'static str {
    match f {
        BlockFit::Flow => "flow",
        BlockFit::Whole => "whole",
        BlockFit::Fill => "fill",
    }
}

/// The block catalogue and grid constants for the editor (§5, §6).
#[must_use]
pub fn catalogue() -> LayoutCatalogue {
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

/* ---------- The library and the default ---------- */

/// The layouts on this device: built-ins (picker order) and the user's files.
#[derive(Debug, Clone)]
pub struct Library {
    pub builtins: Vec<Layout>,
    pub users: Vec<StoredLayout>,
}

/// The two settings behind the default layout and the Classic switch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DefaultChoice {
    /// `sheet.layout`.
    pub layout: String,
    /// `sheet.classicReturn`.
    pub classic_return: Option<String>,
}

impl Library {
    /// Built-ins plus the files in `dir`.
    #[must_use]
    pub fn load(dir: &std::path::Path) -> Self {
        Self {
            builtins: builtin_layouts(),
            users: store::list(dir),
        }
    }

    fn user(&self, id: &str) -> Option<&StoredLayout> {
        self.users.iter().find(|u| u.layout.id == id)
    }

    /// The layout `id` for a character of `edition` (`builtin:borealis` picks the edition's pair).
    #[must_use]
    pub fn find(&self, id: &str, edition: LayoutEdition) -> Option<Layout> {
        if is_builtin_id(id) {
            builtin_for(id, edition)
        } else {
            self.user(id).map(|u| u.layout.clone())
        }
    }

    fn style_of(&self, id: &str) -> Option<LayoutStyle> {
        self.find(id, LayoutEdition::Any).map(|l| l.style)
    }

    /// The most recently edited user layout with the Classic style.
    fn newest_classic_user(&self) -> Option<&str> {
        self.users
            .iter()
            .filter(|u| u.layout.style == LayoutStyle::Classic)
            .max_by_key(|u| u.edited_ms)
            .map(|u| u.layout.id.as_str())
    }

    /// Every layout name in use (for "Keep both" numbering).
    fn names(&self) -> HashSet<String> {
        self.builtins
            .iter()
            .map(|l| l.name.clone())
            .chain(self.users.iter().map(|u| u.layout.name.clone()))
            .collect()
    }
}

/// The layout the sheet uses and the note when the setting names a layout that is not here.
#[must_use]
pub fn effective_id(lib: &Library, choice: &DefaultChoice) -> (String, Option<&'static str>) {
    if lib.find(&choice.layout, LayoutEdition::Any).is_some() {
        (choice.layout.clone(), None)
    } else {
        (BOREALIS_ID.to_string(), Some(MISSING_NOTE))
    }
}

fn is_classic_id(lib: &Library, id: &str) -> bool {
    lib.style_of(id) == Some(LayoutStyle::Classic)
}

/// Picking a layout from the list (§10.1: the Classic switch follows the choice).
///
/// # Errors
/// `not_found` when the layout is not on this device.
pub fn after_set_default(
    lib: &Library,
    current: &DefaultChoice,
    id: &str,
) -> ApiResult<DefaultChoice> {
    if lib.find(id, LayoutEdition::Any).is_none() {
        return Err(ApiError::new(
            crate::error::ErrorCode::NotFound,
            "That layout is not on this device.",
        ));
    }
    let (effective, _) = effective_id(lib, current);
    let classic_return = if !is_classic_id(lib, id) {
        None
    } else if is_classic_id(lib, &effective) {
        current.classic_return.clone()
    } else {
        Some(effective)
    };
    Ok(DefaultChoice {
        layout: id.to_string(),
        classic_return,
    })
}

/// The Classic switch (§10.1). On: remember the default, use the newest Classic-style user layout,
/// else the built-in Classic. Off: restore the remembered layout (Borealis if none, or if it is gone).
#[must_use]
pub fn after_set_classic(lib: &Library, current: &DefaultChoice, on: bool) -> DefaultChoice {
    let (effective, _) = effective_id(lib, current);
    let is_on = is_classic_id(lib, &effective);
    match (on, is_on) {
        (true, true) | (false, false) => current.clone(),
        (true, false) => DefaultChoice {
            layout: lib.newest_classic_user().unwrap_or(CLASSIC_ID).to_string(),
            classic_return: Some(effective),
        },
        (false, true) => {
            let back = current
                .classic_return
                .clone()
                .filter(|id| lib.find(id, LayoutEdition::Any).is_some() && !is_classic_id(lib, id))
                .unwrap_or_else(|| BOREALIS_ID.to_string());
            DefaultChoice {
                layout: back,
                classic_return: None,
            }
        }
    }
}

/// After deleting layout `id`: a deleted default falls back to Borealis; a deleted return target is
/// forgotten.
#[must_use]
pub fn after_delete(current: &DefaultChoice, id: &str) -> DefaultChoice {
    DefaultChoice {
        layout: if current.layout == id {
            BOREALIS_ID.to_string()
        } else {
            current.layout.clone()
        },
        classic_return: current.classic_return.clone().filter(|r| r != id),
    }
}

/// Names of the core kinds the layout has no block for (§11.3). Abilities with skills nested cover
/// the skills.
#[must_use]
pub fn leaves_out(layout: &Layout) -> Vec<String> {
    let blocks: Vec<&Block> = layout.pages.iter().flat_map(|p| &p.blocks).collect();
    let has = |kind: &str| {
        blocks.iter().any(|b| b.kind == kind)
            || (kind == "skills"
                && blocks
                    .iter()
                    .any(|b| b.kind == "abilities" && b.effective_arrangement() == Some("nested")))
    };
    CATALOGUE
        .iter()
        .filter(|k| k.core && !has(k.id))
        .map(|k| k.name.to_string())
        .collect()
}

/// The picker entry of a layout.
#[must_use]
pub fn summary(layout: &Layout, edited_ms: Option<u64>) -> LayoutSummary {
    LayoutSummary {
        id: layout.id.clone(),
        name: layout.name.clone(),
        description: layout.description.clone(),
        author: layout.author.clone(),
        builtin: is_builtin_id(&layout.id),
        style: layout.style,
        edition: layout.edition,
        thumbnail: layout
            .pages
            .iter()
            .map(|p| ThumbPage {
                blocks: p
                    .blocks
                    .iter()
                    .map(|b| ThumbBlock {
                        kind: b.kind.clone(),
                        x: b.x,
                        y: b.y,
                        w: b.w,
                        h: b.h,
                    })
                    .collect(),
            })
            .collect(),
        edited_ms,
    }
}

/// The picker list: built-ins (the Borealis pair as one entry), then the user's layouts.
#[must_use]
pub fn layout_list(lib: &Library, choice: &DefaultChoice) -> LayoutList {
    let mut layouts = Vec::new();
    for l in &lib.builtins {
        if l.id == BOREALIS_PAIR[1] {
            continue;
        }
        let entry = if l.id == BOREALIS_PAIR[0] {
            Layout {
                id: BOREALIS_ID.into(),
                ..l.clone()
            }
        } else {
            l.clone()
        };
        layouts.push(summary(&entry, None));
    }
    layouts.extend(
        lib.users
            .iter()
            .map(|u| summary(&u.layout, Some(u.edited_ms))),
    );
    let (effective, note) = effective_id(lib, choice);
    let resolved = lib.find(&effective, LayoutEdition::Any);
    LayoutList {
        layouts,
        default_id: choice.layout.clone(),
        classic: resolved
            .as_ref()
            .is_some_and(|l| l.style == LayoutStyle::Classic),
        leaves_out: resolved.as_ref().map(leaves_out).unwrap_or_default(),
        effective_id: effective,
        note: note.map(str::to_string),
    }
}

/* ---------- Save and import ---------- */

/// Name of a built-in as the picker shows it.
fn builtin_name(lib: &Library, id: &str) -> Option<String> {
    lib.find(id, LayoutEdition::Any).map(|l| l.name)
}

/// `name` cut so that `name + suffix` stays within the name cap.
fn with_suffix(name: &str, suffix: &str) -> String {
    let room = MAX_NAME_CHARS.saturating_sub(suffix.chars().count());
    let base: String = name.chars().take(room).collect();
    format!("{}{suffix}", base.trim_end())
}

/// "<name> (2)", "(3)"... the first one not in use.
fn numbered_name(lib: &Library, name: &str) -> String {
    let used = lib.names();
    (2..)
        .map(|n| with_suffix(name, &format!(" ({n})")))
        .find(|candidate| !used.contains(candidate))
        .unwrap_or_else(|| name.to_string())
}

fn problems_of(import: &LayoutImport) -> Vec<LayoutProblemInfo> {
    import
        .problems
        .iter()
        .map(|p| LayoutProblemInfo {
            page: p.page,
            block: p.block,
            message: p.message.clone(),
            action: match p.action {
                ProblemAction::Adjusted => "adjusted",
                ProblemAction::Unplaced => "unplaced",
            },
        })
        .collect()
}

/// Validate a layout made in the app the way an imported file is, returning it sanitized.
fn checked(layout: &Layout) -> ApiResult<Layout> {
    let bytes = serde_json::to_vec(layout).map_err(ApiError::internal)?;
    let import = parse_layout(&bytes).map_err(|e| ApiError::invalid(e.to_string()))?;
    let unplaced: Vec<&str> = import
        .problems
        .iter()
        .filter(|p| p.action == ProblemAction::Unplaced)
        .map(|p| p.message.as_str())
        .collect();
    if !unplaced.is_empty() {
        return Err(ApiError::invalid(unplaced.join(" ")));
    }
    Ok(import.layout)
}

/// The layout to write for Save / Save as, and whether it is a copy (§10: built-ins are read-only;
/// a copy of one is "<name> (edited)" unless renamed, and keeps its `style`).
///
/// # Errors
/// `invalid_argument` when the layout breaks the rules.
pub fn prepare_save(
    lib: &Library,
    layout: &Layout,
    save_as: bool,
    app_version: &str,
) -> ApiResult<(Layout, bool)> {
    let builtin = is_builtin_id(&layout.id);
    let copied = builtin || save_as || !store::is_user_id(&layout.id);
    let name = match builtin_name(lib, &layout.id) {
        Some(original) if builtin && layout.name.trim() == original => {
            with_suffix(&original, " (edited)")
        }
        _ => layout.name.clone(),
    };
    let next = Layout {
        id: if copied {
            store::new_id()
        } else {
            layout.id.clone()
        },
        name,
        created_with: app_version.to_string(),
        ..layout.clone()
    };
    Ok((checked(&next)?, copied))
}

/// What an import does.
#[derive(Debug, Clone, PartialEq)]
pub struct ImportPlan {
    /// The layout to store (offending blocks taken off).
    pub layout: Layout,
    pub problems: Vec<LayoutProblemInfo>,
    pub unplaced: Vec<UnplacedBlockInfo>,
    /// Same id as a user layout and no decision yet: nothing is written.
    pub conflict: Option<String>,
}

/// Read an imported file and decide its id (§8, §10: Replace or Keep both).
///
/// # Errors
/// `invalid_argument` with the reason when the file is not a usable layout.
pub fn prepare_import(
    lib: &Library,
    bytes: &[u8],
    on_conflict: Option<LayoutConflict>,
) -> ApiResult<ImportPlan> {
    let import = parse_layout(bytes).map_err(|e| ApiError::invalid(e.to_string()))?;
    let problems = problems_of(&import);
    let (layout, unplaced) = import.into_placed();
    let unplaced = unplaced
        .into_iter()
        .map(|u| UnplacedBlockInfo {
            page: u.page,
            block: u.block,
        })
        .collect();
    let existing = lib.user(&layout.id).map(|u| u.layout.name.clone());
    let foreign_id = !store::is_user_id(&layout.id);
    let (layout, conflict) = match (existing, on_conflict) {
        (Some(name), None) => (layout, Some(name)),
        (Some(_), Some(LayoutConflict::Replace)) => (layout, None),
        (Some(_), Some(LayoutConflict::KeepBoth)) => {
            let name = numbered_name(lib, &layout.name);
            (
                Layout {
                    id: store::new_id(),
                    name,
                    ..layout
                },
                None,
            )
        }
        (None, _) if foreign_id => {
            let name = if lib.names().contains(&layout.name) {
                numbered_name(lib, &layout.name)
            } else {
                layout.name.clone()
            };
            (
                Layout {
                    id: store::new_id(),
                    name,
                    ..layout
                },
                None,
            )
        }
        (None, _) => (layout, None),
    };
    Ok(ImportPlan {
        layout,
        problems,
        unplaced,
        conflict,
    })
}

/// The export file of a layout: `<name>.sheet-layout.json`, pretty JSON.
///
/// # Errors
/// `internal` if it cannot be serialised.
pub fn export_file(layout: &Layout) -> ApiResult<(String, Vec<u8>)> {
    let name = format!(
        "{}{LAYOUT_FILE_EXTENSION}",
        crate::ids::file_stem(&layout.name)
    );
    let text = serde_json::to_string_pretty(layout).map_err(ApiError::internal)?;
    Ok((name, text.into_bytes()))
}

/* ---------- App state ---------- */

impl AppState {
    fn layouts_dir(&self) -> PathBuf {
        store::layouts_dir(&self.paths.data)
    }

    fn layout_library(&self) -> Library {
        Library::load(&self.layouts_dir())
    }

    fn default_choice(&self) -> ApiResult<DefaultChoice> {
        let s = self.settings()?.sheet;
        Ok(DefaultChoice {
            layout: s.layout,
            classic_return: s.classic_return,
        })
    }

    fn store_choice(&self, choice: &DefaultChoice) -> ApiResult<()> {
        self.save_settings(&serde_json::json!({
            "sheet": { "layout": choice.layout, "classicReturn": choice.classic_return }
        }))?;
        Ok(())
    }

    /// The picker list.
    ///
    /// # Errors
    /// `internal` if the settings lock is poisoned.
    pub fn list_layouts(&self) -> ApiResult<LayoutList> {
        Ok(layout_list(&self.layout_library(), &self.default_choice()?))
    }

    /// One layout; `builtin:borealis` by the character's edition (2024 without one).
    ///
    /// # Errors
    /// `not_found` for an unknown layout or a character that is not open.
    pub fn read_layout(&self, id: &str, character_id: Option<&str>) -> ApiResult<Layout> {
        let edition = match character_id {
            Some(c) => self.read(c, |_, s| {
                Ok(match s.character.ruleset() {
                    borealis_content::Ruleset::Dnd2014 => LayoutEdition::Y2014,
                    _ => LayoutEdition::Y2024,
                })
            })?,
            None => LayoutEdition::Any,
        };
        self.layout_library().find(id, edition).ok_or_else(|| {
            ApiError::new(
                crate::error::ErrorCode::NotFound,
                "That layout is not on this device.",
            )
        })
    }

    /// Save (or Save as) a layout.
    ///
    /// # Errors
    /// `invalid_argument` when it breaks the rules, `io_error`.
    pub fn save_layout(&self, layout: &Layout, save_as: bool) -> ApiResult<LayoutSaved> {
        let lib = self.layout_library();
        let (next, copied) = prepare_save(&lib, layout, save_as, env!("CARGO_PKG_VERSION"))?;
        let stored = store::write(&self.layouts_dir(), &next)?;
        Ok(LayoutSaved {
            layout: stored.layout,
            copied,
            list: self.list_layouts()?,
        })
    }

    /// Import a layout file.
    ///
    /// # Errors
    /// `invalid_argument` for a file that is not a usable layout, `io_error`.
    pub fn import_layout(
        &self,
        bytes: &[u8],
        on_conflict: Option<LayoutConflict>,
    ) -> ApiResult<LayoutImportResult> {
        let plan = prepare_import(&self.layout_library(), bytes, on_conflict)?;
        let status = if plan.conflict.is_some() {
            "conflict"
        } else {
            store::write(&self.layouts_dir(), &plan.layout)?;
            "imported"
        };
        Ok(LayoutImportResult {
            status,
            summary: summary(&plan.layout, None),
            layout: plan.layout,
            problems: plan.problems,
            unplaced: plan.unplaced,
            existing_name: plan.conflict,
            list: self.list_layouts()?,
        })
    }

    /// Delete a user layout.
    ///
    /// # Errors
    /// `invalid_argument` for a built-in, `not_found` for a missing one, `io_error`.
    pub fn delete_layout(&self, id: &str) -> ApiResult<LayoutList> {
        if is_builtin_id(id) {
            return Err(ApiError::invalid("Built-in layouts cannot be deleted."));
        }
        if !store::remove(&self.layouts_dir(), id)? {
            return Err(ApiError::new(
                crate::error::ErrorCode::NotFound,
                "That layout is not on this device.",
            ));
        }
        let current = self.default_choice()?;
        let next = after_delete(&current, id);
        if next != current {
            self.store_choice(&next)?;
        }
        self.list_layouts()
    }

    /// Make a layout the default.
    ///
    /// # Errors
    /// `not_found` for a layout that is not here, `io_error`.
    pub fn set_default_layout(&self, id: &str) -> ApiResult<LayoutList> {
        let lib = self.layout_library();
        let next = after_set_default(&lib, &self.default_choice()?, id)?;
        self.store_choice(&next)?;
        Ok(layout_list(&lib, &next))
    }

    /// The Classic switch.
    ///
    /// # Errors
    /// `io_error` if the settings cannot be written.
    pub fn set_classic(&self, on: bool) -> ApiResult<LayoutList> {
        let lib = self.layout_library();
        let current = self.default_choice()?;
        let next = after_set_classic(&lib, &current, on);
        if next != current {
            self.store_choice(&next)?;
        }
        Ok(layout_list(&lib, &next))
    }

    /// The export file of a layout.
    ///
    /// # Errors
    /// `not_found` for an unknown layout.
    pub fn layout_file(&self, id: &str) -> ApiResult<(String, Vec<u8>)> {
        export_file(&self.read_layout(id, None)?)
    }
}

/// Whether a kind id is in the catalogue (used by the temporary compose stand-in).
#[must_use]
pub fn known_kind(id: &str) -> bool {
    block_kind(id).is_some()
}

#[cfg(test)]
#[path = "sheet_layout_api_tests.rs"]
mod tests;
