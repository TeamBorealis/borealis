//! Where Borealis's own file dialogs open. Each kind of file remembers its own folder: the folder of
//! the last file of that kind saved or picked this session, else the user's Documents folder.
//!
//! #87: layout Export… and Import… open where the last layout file went, so Import… finds what
//! Export… wrote. Save Character Sheet keeps its own folder: a dialog that names no folder opens
//! where the OS last pointed in this app, so after a layout export the sheet's save dialog opened
//! in the layout folder (sheet-layouts tutorial, run 5). Layout files and sheet PDFs are kept apart.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// A kind of file whose dialogs share one remembered folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DialogKind {
    /// A sheet layout file (`.sheet-layout.json`): the editor's Export… and Import….
    LayoutFile,
    /// A saved character sheet (PDF or HTML): Save Character Sheet.
    CharacterSheet,
}

impl DialogKind {
    const COUNT: usize = 2;

    const fn slot(self) -> usize {
        match self {
            Self::LayoutFile => 0,
            Self::CharacterSheet => 1,
        }
    }
}

/// The folder of the last file of each kind saved or picked.
#[derive(Debug, Default)]
pub struct FolderMemory(Mutex<[Option<PathBuf>; DialogKind::COUNT]>);

impl FolderMemory {
    #[must_use]
    pub const fn new() -> Self {
        Self(Mutex::new([None, None]))
    }

    /// The folder the next `kind` dialog opens in (`documents`: the user's Documents folder).
    #[must_use]
    pub fn next_dir(&self, kind: DialogKind, documents: Option<PathBuf>) -> Option<PathBuf> {
        let last = self
            .0
            .lock()
            .map(|g| g[kind.slot()].clone())
            .unwrap_or_default();
        dialog_dir(last.as_deref(), documents)
    }

    /// Remember the folder of a `kind` file just saved or picked.
    pub fn remember(&self, kind: DialogKind, file: &Path) {
        if let (Some(dir), Ok(mut last)) = (file.parent(), self.0.lock()) {
            last[kind.slot()] = Some(dir.to_path_buf());
        }
    }
}

/// This session's folders.
static FOLDERS: FolderMemory = FolderMemory::new();

/// The folder a dialog opens in: `last` while it is a folder, else `documents` while it is.
#[must_use]
pub fn dialog_dir(last: Option<&Path>, documents: Option<PathBuf>) -> Option<PathBuf> {
    last.filter(|d| d.is_dir())
        .map(Path::to_path_buf)
        .or_else(|| documents.filter(|d| d.is_dir()))
}

/// The folder the next `kind` dialog opens in this session (`documents`: the user's Documents folder).
#[must_use]
pub fn next_dir(kind: DialogKind, documents: Option<PathBuf>) -> Option<PathBuf> {
    FOLDERS.next_dir(kind, documents)
}

/// Remember, for this session, the folder of a `kind` file just saved or picked.
pub fn remember(kind: DialogKind, file: &Path) {
    FOLDERS.remember(kind, file);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_folder_wins_then_documents() {
        let docs = tempfile::tempdir().expect("docs");
        let last = tempfile::tempdir().expect("last");
        let documents = Some(docs.path().to_path_buf());
        assert_eq!(dialog_dir(None, documents.clone()), documents);
        assert_eq!(
            dialog_dir(Some(last.path()), documents.clone()),
            Some(last.path().to_path_buf())
        );
        // A folder that is gone (an unplugged drive) falls back to Documents, then to the OS's choice.
        let gone = last.path().join("gone");
        assert_eq!(
            dialog_dir(Some(&gone), documents),
            Some(docs.path().to_path_buf())
        );
        assert_eq!(dialog_dir(Some(&gone), Some(gone.clone())), None);
    }

    #[test]
    fn a_remembered_file_gives_its_folder() {
        let dir = tempfile::tempdir().expect("dir");
        let memory = FolderMemory::new();
        memory.remember(
            DialogKind::LayoutFile,
            &dir.path().join("Table Night.sheet-layout.json"),
        );
        assert_eq!(
            memory.next_dir(DialogKind::LayoutFile, None),
            Some(dir.path().to_path_buf())
        );
    }

    /// Sheet-layouts tutorial run 5: after a layout Export… the sheet's save dialog opened in the
    /// layout folder. Each kind keeps its own folder.
    #[test]
    fn layout_files_and_character_sheets_keep_their_own_folders() {
        let docs = tempfile::tempdir().expect("docs");
        let layouts = tempfile::tempdir().expect("layouts");
        let sheets = tempfile::tempdir().expect("sheets");
        let documents = || Some(docs.path().to_path_buf());
        let memory = FolderMemory::new();

        memory.remember(
            DialogKind::LayoutFile,
            &layouts.path().join("Table Night.sheet-layout.json"),
        );
        assert_eq!(
            memory.next_dir(DialogKind::CharacterSheet, documents()),
            documents(),
            "a layout export does not move the sheet's folder"
        );

        memory.remember(
            DialogKind::CharacterSheet,
            &sheets.path().join("Seraphine Vale.pdf"),
        );
        assert_eq!(
            memory.next_dir(DialogKind::CharacterSheet, documents()),
            Some(sheets.path().to_path_buf())
        );
        assert_eq!(
            memory.next_dir(DialogKind::LayoutFile, documents()),
            Some(layouts.path().to_path_buf()),
            "a sheet save does not move the layout folder"
        );
    }

    #[test]
    fn the_session_memory_is_one_per_kind() {
        assert_ne!(
            DialogKind::LayoutFile.slot(),
            DialogKind::CharacterSheet.slot()
        );
        assert!(DialogKind::LayoutFile.slot() < DialogKind::COUNT);
        assert!(DialogKind::CharacterSheet.slot() < DialogKind::COUNT);
    }
}
