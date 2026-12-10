//! #87 Tauri commands of sheet layouts and designs (thin: the rules live in `sheet_layout_api`,
//! `sheet_design_api` and, until the engine lands, `sheet_compose_temp`). Registered always; the UI
//! shows them only while `features.sheetLayouts` is on.

use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use borealis_sheet::design::DesignSummary;
use borealis_sheet::sheet_layout::Layout;
use tauri::State;

use crate::dto::{CharacterSnapshot, ExportResult};
use crate::error::{ApiError, ApiResult};
use crate::settings::SheetPaperSetting;
use crate::sheet_compose_temp::{swap_exact, ComposedPreview, SheetLookDto, SwapOutcome};
use crate::sheet_design_api::{DesignInfo, LookOverrides};
use crate::sheet_layout_api::{
    catalogue, LayoutCatalogue, LayoutConflict, LayoutImportResult, LayoutList, LayoutSaved,
};
use crate::state::AppState;

type S<'a> = State<'a, AppState>;

/// Largest import accepted from the UI before decoding (the layout cap is 256 KB).
const MAX_IMPORT_BASE64: usize = 400 * 1024;

#[tauri::command]
pub fn layout_catalogue() -> LayoutCatalogue {
    catalogue()
}

#[tauri::command(async)]
pub fn list_layouts(state: S<'_>) -> ApiResult<LayoutList> {
    state.list_layouts()
}

#[tauri::command(async)]
pub fn read_layout(
    state: S<'_>,
    layout_id: String,
    character_id: Option<String>,
) -> ApiResult<Layout> {
    state.read_layout(&layout_id, character_id.as_deref())
}

#[tauri::command(async)]
pub fn save_layout(state: S<'_>, layout: Layout, save_as: Option<bool>) -> ApiResult<LayoutSaved> {
    state.save_layout(&layout, save_as.unwrap_or(false))
}

#[tauri::command(async)]
pub fn import_layout(
    state: S<'_>,
    bytes_base64: String,
    file_name: Option<String>,
    on_conflict: Option<LayoutConflict>,
) -> ApiResult<LayoutImportResult> {
    let _ = file_name;
    if bytes_base64.len() > MAX_IMPORT_BASE64 {
        return Err(ApiError::invalid("The layout file is larger than 256 KB."));
    }
    let bytes = STANDARD
        .decode(bytes_base64.trim())
        .map_err(|_| ApiError::invalid("This file could not be read."))?;
    state.import_layout(&bytes, on_conflict)
}

/// Export a layout: the desktop save dialog; phones get the bytes for the share sheet.
#[tauri::command(async)]
pub fn export_layout(
    app: tauri::AppHandle,
    state: S<'_>,
    layout_id: String,
) -> ApiResult<ExportResult> {
    let (file_name, bytes) = state.layout_file(&layout_id)?;
    save_layout_file(&app, file_name, &bytes)
}

#[cfg(desktop)]
fn save_layout_file(
    app: &tauri::AppHandle,
    file_name: String,
    bytes: &[u8],
) -> ApiResult<ExportResult> {
    use tauri_plugin_dialog::DialogExt;
    let picked = app
        .dialog()
        .file()
        .add_filter("Sheet layout", &["json"])
        .set_file_name(&file_name)
        .blocking_save_file();
    let mut result = ExportResult {
        file_name,
        mime: "application/json".into(),
        path: None,
        data_base64: None,
    };
    let Some(picked) = picked else {
        return Ok(result);
    };
    let path = picked
        .into_path()
        .map_err(|_| ApiError::invalid("That location cannot be used."))?;
    std::fs::write(&path, bytes).map_err(|e| ApiError::io("save the layout", e))?;
    result.path = Some(path.display().to_string());
    Ok(result)
}

#[cfg(mobile)]
fn save_layout_file(
    _: &tauri::AppHandle,
    file_name: String,
    bytes: &[u8],
) -> ApiResult<ExportResult> {
    Ok(ExportResult {
        file_name,
        mime: "application/json".into(),
        path: None,
        data_base64: Some(STANDARD.encode(bytes)),
    })
}

#[tauri::command(async)]
pub fn delete_layout(state: S<'_>, layout_id: String) -> ApiResult<LayoutList> {
    state.delete_layout(&layout_id)
}

#[tauri::command(async)]
pub fn set_default_layout(state: S<'_>, layout_id: String) -> ApiResult<LayoutList> {
    state.set_default_layout(&layout_id)
}

#[tauri::command(async)]
pub fn set_classic(state: S<'_>, on: bool) -> ApiResult<LayoutList> {
    state.set_classic(on)
}

#[tauri::command]
pub fn list_designs(state: S<'_>) -> Vec<DesignSummary> {
    state.list_designs()
}

#[tauri::command(async)]
pub fn set_character_design(
    state: S<'_>,
    character_id: String,
    design: String,
) -> ApiResult<CharacterSnapshot> {
    state.set_character_design(&character_id, &design)
}

#[tauri::command(async)]
pub fn set_character_art(
    state: S<'_>,
    character_id: String,
    amount: Option<u8>,
) -> ApiResult<CharacterSnapshot> {
    state.set_character_art(&character_id, amount)
}

#[tauri::command(async)]
pub fn design_info(
    state: S<'_>,
    character_id: String,
    amount: Option<u8>,
    ink: Option<bool>,
    paper: Option<SheetPaperSetting>,
) -> ApiResult<DesignInfo> {
    state.design_info(&character_id, LookOverrides { amount, ink, paper })
}

/// TEMPORARY body until the engine's `compose_preview` is on main (`sheet_compose_temp`).
#[tauri::command(async)]
pub fn compose_preview(
    state: S<'_>,
    character_id: String,
    layout: Layout,
    look: SheetLookDto,
    paper: SheetPaperSetting,
    ink: bool,
) -> ApiResult<ComposedPreview> {
    state.compose_preview(&character_id, &layout, &look, paper, ink)
}

/// TEMPORARY body until the engine's `adapt_swap` is on main (`sheet_compose_temp`).
#[tauri::command(async)]
pub fn adapt_swap(layout: Layout, page: usize, a: String, b: String) -> ApiResult<SwapOutcome> {
    swap_exact(&layout, page, &a, &b)
}
