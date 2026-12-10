//! Hidden feature switches (#87, build contracts "The hidden switch").
//!
//! `BOREALIS_SHEET_LAYOUTS=1` turns on sheet layouts, designs and the layout editor. The variable is
//! read once, at start ([`init`] from the app's setup; any earlier read also fixes it), and reaches
//! the UI as the read-only `AppSettings.features.sheetLayouts`. Off, the app behaves exactly as
//! before. M8 (the 1.6 freeze) removes the switch: [`sheet_layouts`] then returns `true`, and the
//! callers that branch on it keep only their "on" path.

use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

/// The environment variable of the sheet layouts switch.
pub const SHEET_LAYOUTS_ENV: &str = "BOREALIS_SHEET_LAYOUTS";

static SHEET_LAYOUTS: OnceLock<bool> = OnceLock::new();

/// Whether a value of [`SHEET_LAYOUTS_ENV`] switches the feature on (exactly `"1"`).
#[must_use]
pub fn is_on(value: Option<&str>) -> bool {
    value.map(str::trim) == Some("1")
}

/// Read the switches now (called once at app start).
pub fn init() {
    let on = sheet_layouts();
    tracing::info!(sheet_layouts = on, "hidden feature switches");
}

/// Sheet layouts, designs and the layout editor are on in this run.
#[must_use]
pub fn sheet_layouts() -> bool {
    *SHEET_LAYOUTS.get_or_init(|| is_on(std::env::var(SHEET_LAYOUTS_ENV).ok().as_deref()))
}

/// Read-only switches for the UI (`AppSettings.features`), pinned on load and patch like `mobile`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct FeatureFlags {
    /// #87 sheet layouts, designs and the layout editor.
    pub sheet_layouts: bool,
}

impl FeatureFlags {
    /// The switches of this run.
    #[must_use]
    pub fn current() -> Self {
        Self {
            sheet_layouts: sheet_layouts(),
        }
    }
}

impl Default for FeatureFlags {
    fn default() -> Self {
        Self::current()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::AppSettings;

    #[test]
    fn only_exactly_one_switches_it_on() {
        assert!(is_on(Some("1")));
        assert!(is_on(Some(" 1 ")));
        for v in [
            None,
            Some(""),
            Some("0"),
            Some("true"),
            Some("yes"),
            Some("11"),
        ] {
            assert!(!is_on(v), "{v:?}");
        }
    }

    #[test]
    fn the_flag_comes_from_the_run_and_cannot_be_patched_or_loaded() {
        let on = sheet_layouts();
        assert_eq!(AppSettings::default().features.sheet_layouts, on);
        let patched = AppSettings::default()
            .patched(&serde_json::json!({"features": {"sheetLayouts": !on}}))
            .expect("patch");
        assert_eq!(patched.features.sheet_layouts, on);
        let dir = tempfile::tempdir().expect("temp dir");
        let file = dir.path().join("settings.json");
        std::fs::write(
            &file,
            format!(r#"{{"features":{{"sheetLayouts":{}}}}}"#, !on),
        )
        .expect("write");
        assert_eq!(AppSettings::load(&file).features.sheet_layouts, on);
        let wire = serde_json::to_value(AppSettings::default()).expect("json");
        assert_eq!(wire["features"]["sheetLayouts"], on);
    }
}
