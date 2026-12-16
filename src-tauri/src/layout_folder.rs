//! #87 where the layout file dialogs open (Export… and Import… in the editor's ⋯ menu): the
//! folder of the last layout file exported or imported this session, else the user's Documents
//! folder, so Import… opens where Export… put the file instead of wherever the OS last pointed.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// The folder of the last layout file written or picked this session.
static LAST: Mutex<Option<PathBuf>> = Mutex::new(None);

/// The folder a layout dialog opens in: `last` while it is a folder, else `documents` while it is.
#[must_use]
pub fn dialog_dir(last: Option<&Path>, documents: Option<PathBuf>) -> Option<PathBuf> {
    last.filter(|d| d.is_dir())
        .map(Path::to_path_buf)
        .or_else(|| documents.filter(|d| d.is_dir()))
}

/// The folder the next layout dialog opens in (`documents`: the user's Documents folder).
#[must_use]
pub fn next_dir(documents: Option<PathBuf>) -> Option<PathBuf> {
    let last = LAST.lock().map(|g| g.clone()).unwrap_or_default();
    dialog_dir(last.as_deref(), documents)
}

/// Remember the folder of a layout file just exported or picked.
pub fn remember(file: &Path) {
    if let (Some(dir), Ok(mut last)) = (file.parent(), LAST.lock()) {
        *last = Some(dir.to_path_buf());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_layout_folder_wins_then_documents() {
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
        remember(&dir.path().join("Table Night.sheet-layout.json"));
        assert_eq!(next_dir(None), Some(dir.path().to_path_buf()));
    }
}
