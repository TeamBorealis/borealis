//! #87 the `AppState` side of sheet layouts: load the library and the default-layout settings,
//! apply the pure rules of [`crate::sheet_layout_api`] and persist the result.

use std::path::PathBuf;

use borealis_sheet::sheet_layout::{is_builtin_id, Layout, LayoutEdition};

use crate::error::{ApiError, ApiResult};
use crate::sheet_layout_api::{
    after_delete, after_set_classic, after_set_default, effective_id, export_draft, export_file,
    layout_list, prepare_import, prepare_save, summary, DefaultChoice, LayoutConflict,
    LayoutImportResult, LayoutList, LayoutSaved, Library,
};
use crate::sheet_layout_store as store;
use crate::state::AppState;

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

    /// The layout every sheet prints with (§10): the default, or Borealis when the default is not
    /// on this device; `builtin:borealis` resolves to the pair member of `edition`.
    ///
    /// # Errors
    /// `internal` if the settings lock is poisoned.
    pub fn effective_layout(&self, edition: LayoutEdition) -> ApiResult<Layout> {
        let lib = self.layout_library();
        let (id, _) = effective_id(&lib, &self.default_choice()?);
        lib.find(&id, edition)
            .ok_or_else(|| ApiError::internal("the built-in Borealis layout is missing"))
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

    /// The export file of the editor's draft (unsaved changes included).
    ///
    /// # Errors
    /// `invalid_argument` when the draft breaks the layout rules.
    pub fn layout_draft_file(&self, draft: &Layout) -> ApiResult<(String, Vec<u8>)> {
        export_draft(&self.layout_library(), draft, env!("CARGO_PKG_VERSION"))
    }

    /// The file a phone's Share layout sends (§10, §12): the layout as the Layout & design screen
    /// shows it (Borealis in the character's edition), named and stamped as desktop Export does.
    ///
    /// # Errors
    /// `not_found` for a layout that is not on this device; as [`Self::layout_draft_file`].
    pub fn layout_share_file(
        &self,
        id: &str,
        character_id: Option<&str>,
    ) -> ApiResult<(String, Vec<u8>)> {
        self.layout_draft_file(&self.read_layout(id, character_id)?)
    }
}
