//! #87 Tauri commands of sheet layouts and designs (thin: the rules live in `sheet_layout_api`,
//! `sheet_layout_state`, `sheet_design_api` and `sheet_compose`).

use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use borealis_sheet::design::DesignSummary;
use borealis_sheet::sheet_layout::Layout;
use borealis_sheet::{Direction, SwapOutcome};
use tauri::State;

use crate::dto::{CharacterSnapshot, ExportResult};
use crate::dto_ext::SheetShare;
use crate::error::{ApiError, ApiResult};
use crate::settings::SheetPaperSetting;
use crate::sheet_compose::{neighbour_of, PreviewView, SheetLookDto, SwapPair};
use crate::sheet_design_api::{DesignInfo, LookOverrides};
use crate::sheet_layout_api::{
    catalogue, LayoutCatalogue, LayoutConflict, LayoutImportResult, LayoutList, LayoutSaved,
};
use crate::state::AppState;

type S<'a> = State<'a, AppState>;

/// Media type of a layout file.
const LAYOUT_MIME: &str = "application/json";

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

/// Export a layout: the desktop save dialog; phones get the bytes for the share sheet. The editor
/// sends its draft (`layout`), so the file holds what it shows, unsaved changes included.
#[tauri::command(async)]
pub fn export_layout(
    app: tauri::AppHandle,
    state: S<'_>,
    layout_id: String,
    layout: Option<Layout>,
) -> ApiResult<ExportResult> {
    let (file_name, bytes) = match layout {
        Some(draft) => state.layout_draft_file(&draft)?,
        None => state.layout_file(&layout_id)?,
    };
    save_layout_file(&app, file_name, &bytes)
}

#[cfg(desktop)]
fn save_layout_file(
    app: &tauri::AppHandle,
    file_name: String,
    bytes: &[u8],
) -> ApiResult<ExportResult> {
    use tauri::Manager;
    use tauri_plugin_dialog::DialogExt;
    let mut dialog = app
        .dialog()
        .file()
        .add_filter("Sheet layout", &["json"])
        .set_file_name(&file_name);
    // The same folder Import… opens in: the last layout folder, else Documents.
    if let Some(dir) = crate::dialog_folder::next_dir(
        crate::dialog_folder::DialogKind::LayoutFile,
        app.path().document_dir().ok(),
    ) {
        dialog = dialog.set_directory(dir);
    }
    let picked = dialog.blocking_save_file();
    let mut result = ExportResult {
        file_name,
        mime: LAYOUT_MIME.into(),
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
    crate::dialog_folder::remember(crate::dialog_folder::DialogKind::LayoutFile, &path);
    // The name the user kept or typed in the dialog, for the UI's message (it never shows the path).
    if let Some(saved) = path.file_name() {
        result.file_name = saved.to_string_lossy().into_owned();
    }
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
        mime: LAYOUT_MIME.into(),
        path: None,
        data_base64: Some(STANDARD.encode(bytes)),
    })
}

/// Phones (§10, §12; user, 2026-12-13): Share layout opens the system share sheet with
/// `<name>.sheet-layout.json`, as Share does with the sheet PDF (`share_sheet`). Android opens it
/// from the backend; elsewhere `shared` is false and the bytes come back for the web view's share
/// sheet (iOS).
#[tauri::command(async)]
pub fn share_layout(
    app: tauri::AppHandle,
    state: S<'_>,
    layout_id: String,
    character_id: Option<String>,
) -> ApiResult<SheetShare> {
    let (file_name, bytes) = state.layout_share_file(&layout_id, character_id.as_deref())?;
    let shared = if cfg!(target_os = "android") {
        let dir = state.paths.data.join("layout-share");
        let tmp = crate::sheet_save::temp_file(&dir, &bytes, ".json")?;
        crate::native_share::share_file(
            &app,
            &crate::native_share::ShareFileArgs {
                path: &tmp.path().to_string_lossy(),
                file_name: &file_name,
                mime: LAYOUT_MIME,
                title: "Sheet layout",
            },
        )?
    } else {
        false
    };
    Ok(SheetShare::of(file_name, LAYOUT_MIME, &bytes, shared))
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

/// The editor's preview of a layout for a character (§11.1, §13).
#[tauri::command(async)]
pub fn compose_preview(
    state: S<'_>,
    character_id: String,
    layout: Layout,
    look: SheetLookDto,
    paper: SheetPaperSetting,
    ink: bool,
) -> ApiResult<crate::sheet_compose::ComposedPreviewDto> {
    state.compose_preview(&character_id, &layout, &look, PreviewView { paper, ink })
}

/// Swap two blocks of one designed page (§11.2): rectangles exchanged exactly, each block adapted.
#[tauri::command(async)]
#[allow(clippy::too_many_arguments)]
pub fn adapt_swap(
    state: S<'_>,
    character_id: String,
    layout: Layout,
    look: SheetLookDto,
    paper: SheetPaperSetting,
    ink: bool,
    page: usize,
    a: String,
    b: String,
) -> ApiResult<SwapOutcome> {
    let pair = SwapPair { page, a: &a, b: &b };
    state.adapt_swap(
        &character_id,
        &layout,
        &look,
        PreviewView { paper, ink },
        pair,
    )
}

/// The arrangement the selected block fits better in (§11.2.8), by the swap's measure; null when
/// it fits as it is or its arrangement is already the best.
#[tauri::command(async)]
#[allow(clippy::too_many_arguments)]
pub fn better_arrangement(
    state: S<'_>,
    character_id: String,
    layout: Layout,
    look: SheetLookDto,
    paper: SheetPaperSetting,
    ink: bool,
    page: usize,
    block: String,
) -> ApiResult<Option<String>> {
    state.better_arrangement(
        &character_id,
        &layout,
        &look,
        PreviewView { paper, ink },
        (page, &block),
    )
}

/// The block Alt+arrow swaps with (§11.2.7); null when nothing lies that way.
#[tauri::command]
pub fn nearest_neighbour(
    layout: Layout,
    page: usize,
    block: String,
    direction: Direction,
) -> Option<String> {
    neighbour_of(&layout, page, &block, direction)
}
