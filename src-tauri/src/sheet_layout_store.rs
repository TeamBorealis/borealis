//! #87 user sheet layouts on disk: one file per layout, `<data>/sheet-layouts/<id>.sheet-layout.json`
//! (spec §10). The file name is the layout id, so Send to device can address a layout by its key.
//!
//! Files are untrusted (they arrive by import and by Send to device), so every read goes through
//! `sheet_layout::parse_layout`; a file that cannot be read as a layout is skipped (and logged).

use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use borealis_sheet::sheet_layout::{
    is_builtin_id, parse_layout, Layout, LAYOUT_FILE_EXTENSION, MAX_FILE_BYTES,
};

use crate::error::{ApiError, ApiResult};
use crate::homebrew_files::write_atomic;

/// Folder name under the app data folder.
pub const LAYOUTS_DIR: &str = "sheet-layouts";
/// Longest user layout id.
pub const MAX_ID_CHARS: usize = 64;

/// A user layout as stored.
#[derive(Debug, Clone, PartialEq)]
pub struct StoredLayout {
    pub layout: Layout,
    /// The file's modification time, Unix milliseconds (the "most recently edited" of SY4).
    pub edited_ms: u64,
}

/// `<data>/sheet-layouts`.
#[must_use]
pub fn layouts_dir(data: &Path) -> PathBuf {
    data.join(LAYOUTS_DIR)
}

/// Whether `id` may name a user layout file: 1-64 ASCII letters, digits, `-` or `_`, not a built-in id.
#[must_use]
pub fn is_user_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= MAX_ID_CHARS
        && !is_builtin_id(id)
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// A fresh user layout id (a UUID).
#[must_use]
pub fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

/// The file of layout `id`.
///
/// # Errors
/// `invalid_argument` for an id that cannot name a user layout.
pub fn file_for(dir: &Path, id: &str) -> ApiResult<PathBuf> {
    if !is_user_id(id) {
        return Err(ApiError::invalid(format!("\"{id}\" is not a layout id.")));
    }
    Ok(dir.join(format!("{id}{LAYOUT_FILE_EXTENSION}")))
}

fn mtime_ms(path: &Path) -> u64 {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

/// Read one layout file; `None` when it is missing or not a usable layout. The stored id is the
/// file name's (a file renamed by hand keeps working under its new name).
fn read_file(path: &Path, id: &str) -> Option<StoredLayout> {
    let meta = std::fs::metadata(path).ok()?;
    if meta.len() > MAX_FILE_BYTES as u64 {
        tracing::warn!(path = %path.display(), "sheet layout file too large; skipped");
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    match parse_layout(&bytes) {
        Ok(import) => {
            let (layout, _) = import.into_placed();
            Some(StoredLayout {
                layout: Layout {
                    id: id.to_string(),
                    ..layout
                },
                edited_ms: mtime_ms(path),
            })
        }
        Err(err) => {
            tracing::warn!(path = %path.display(), %err, "sheet layout file not readable; skipped");
            None
        }
    }
}

/// Every user layout in `dir`, sorted by name (case-insensitive), then id.
#[must_use]
pub fn list(dir: &Path) -> Vec<StoredLayout> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out: Vec<StoredLayout> = entries
        .filter_map(Result::ok)
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let id = name.strip_suffix(LAYOUT_FILE_EXTENSION)?.to_string();
            is_user_id(&id).then(|| read_file(&e.path(), &id)).flatten()
        })
        .collect();
    out.sort_by(|a, b| {
        a.layout
            .name
            .to_lowercase()
            .cmp(&b.layout.name.to_lowercase())
            .then_with(|| a.layout.id.cmp(&b.layout.id))
    });
    out
}

/// One user layout.
///
/// # Errors
/// `invalid_argument` for a bad id.
pub fn read(dir: &Path, id: &str) -> ApiResult<Option<StoredLayout>> {
    let path = file_for(dir, id)?;
    Ok(read_file(&path, id))
}

/// Write a user layout (atomically), creating the folder.
///
/// # Errors
/// `invalid_argument` for a bad id, `io_error`.
pub fn write(dir: &Path, layout: &Layout) -> ApiResult<StoredLayout> {
    let path = file_for(dir, &layout.id)?;
    std::fs::create_dir_all(dir).map_err(|e| ApiError::io("create the layouts folder", e))?;
    let text = serde_json::to_string_pretty(layout).map_err(ApiError::internal)?;
    if text.len() > MAX_FILE_BYTES {
        return Err(ApiError::invalid("The layout is larger than 256 KB."));
    }
    write_atomic(&path, &text).map_err(|e| ApiError::io("save the layout", e))?;
    Ok(StoredLayout {
        layout: layout.clone(),
        edited_ms: mtime_ms(&path),
    })
}

/// Delete a user layout; `false` when there was none.
///
/// # Errors
/// `invalid_argument` for a bad id, `io_error`.
pub fn remove(dir: &Path, id: &str) -> ApiResult<bool> {
    let path = file_for(dir, id)?;
    match std::fs::remove_file(&path) {
        Ok(()) => Ok(true),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(ApiError::io("delete the layout", e)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use borealis_sheet::sheet_layout::{builtin_layouts, LayoutStyle};

    fn user_copy(id: &str, name: &str) -> Layout {
        let base = builtin_layouts().into_iter().next().expect("a built-in");
        Layout {
            id: id.into(),
            name: name.into(),
            ..base
        }
    }

    #[test]
    fn ids_are_plain_and_never_built_in() {
        assert!(is_user_id("2b0c6a4e-9a51-4e0e-8d3f-5d2f1c7e9b10"));
        assert!(is_user_id(&new_id()));
        for bad in [
            "",
            "builtin:classic",
            "../x",
            "a/b",
            "a.b",
            "a b",
            &"x".repeat(65),
        ] {
            assert!(!is_user_id(bad), "{bad}");
        }
    }

    #[test]
    fn write_list_read_and_remove() {
        let dir = tempfile::tempdir().expect("temp");
        let d = layouts_dir(dir.path());
        assert!(list(&d).is_empty(), "no folder yet");
        write(&d, &user_copy("b-id", "zeta")).expect("write");
        let saved = write(&d, &user_copy("a-id", "Alpha")).expect("write");
        assert!(saved.edited_ms > 0);
        let names: Vec<String> = list(&d).into_iter().map(|s| s.layout.name).collect();
        assert_eq!(names, ["Alpha", "zeta"]);
        let back = read(&d, "a-id").expect("read").expect("present");
        assert_eq!(back.layout.name, "Alpha");
        assert_eq!(back.layout.style, LayoutStyle::Borealis);
        assert!(remove(&d, "a-id").expect("remove"));
        assert!(!remove(&d, "a-id").expect("again"));
        assert!(read(&d, "a-id").expect("read").is_none());
        assert!(write(&d, &user_copy("builtin:x", "X")).is_err());
    }

    #[test]
    fn unreadable_files_are_skipped() {
        let dir = tempfile::tempdir().expect("temp");
        let d = layouts_dir(dir.path());
        std::fs::create_dir_all(&d).expect("dir");
        std::fs::write(d.join("junk.sheet-layout.json"), "not json").expect("write");
        std::fs::write(d.join("notes.txt"), "x").expect("write");
        write(&d, &user_copy("good", "Good")).expect("write");
        let all = list(&d);
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].layout.id, "good");
    }
}
