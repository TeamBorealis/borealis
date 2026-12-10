//! #87 sheet designs for the UI (spec §9.2, §9.9): the picker list, a character's design and art
//! amount (stored in the character file, so they travel with it), and the resolved design with its
//! reason and ink-use hint.

use borealis_engine::snapshot::ClassSnapshot;
use borealis_sheet::design::{
    ink_use, list_designs, resolve_design, DesignChoice, DesignKind, DesignSummary, InkUse,
    MAX_ART_AMOUNT,
};
use borealis_sheet::Paper;
use serde::Serialize;

use crate::dto::CharacterSnapshot;
use crate::error::{ApiError, ApiResult};
use crate::settings::{SheetPaperSetting, SheetSettings, SheetThemeSetting};
use crate::state::AppState;

/// The resolved design as the pickers show it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DesignRef {
    pub id: String,
    pub name: String,
    pub label: String,
    pub accent: String,
    pub kind: DesignKind,
}

/// A character's design, why, its art amount and the ink-use hint (`DesignInfo` in the UI).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DesignInfo {
    pub choice: String,
    pub design: DesignRef,
    pub reason: String,
    pub fell_back: bool,
    pub art_amount: u8,
    pub art_follows_default: bool,
    pub ink_use: InkUse,
}

/// Overrides of the live slider (`designInfo` arguments).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LookOverrides {
    pub amount: Option<u8>,
    pub ink: Option<bool>,
    pub paper: Option<SheetPaperSetting>,
}

fn hex(c: [u8; 3]) -> String {
    format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2])
}

/// The paper of the sheet settings, else the UI's, else Letter.
#[must_use]
pub fn paper_of(setting: Option<SheetPaperSetting>, fallback: Option<SheetPaperSetting>) -> Paper {
    match setting.or(fallback) {
        Some(SheetPaperSetting::A4) => Paper::A4,
        Some(SheetPaperSetting::Letter) | None => Paper::Letter,
    }
}

/// Resolve a stored design choice for `classes` and work out the hint.
#[must_use]
pub fn design_info(
    stored: Option<&str>,
    stored_art: Option<u8>,
    classes: &[ClassSnapshot],
    sheet: &SheetSettings,
    o: LookOverrides,
) -> DesignInfo {
    let choice = DesignChoice::from_stored(stored);
    let r = resolve_design(&choice, classes);
    let amount = o
        .amount
        .or(stored_art)
        .unwrap_or(sheet.art_default)
        .min(MAX_ART_AMOUNT);
    let ink = o.ink.unwrap_or(sheet.theme == SheetThemeSetting::Ink);
    let paper = paper_of(o.paper.or(sheet.paper), None);
    DesignInfo {
        choice: choice.to_stored(),
        ink_use: ink_use(paper, &r.design, amount, ink),
        design: DesignRef {
            id: r.design.id.clone(),
            name: r.design.name.clone(),
            label: r.design.label(),
            accent: hex(r.design.accent),
            kind: r.design.kind,
        },
        reason: r.reason,
        fell_back: r.fell_back,
        art_amount: amount,
        art_follows_default: stored_art.is_none(),
    }
}

/// Check a design choice from the UI: "auto", "borealis" or a design this build has.
///
/// # Errors
/// `invalid_argument` for anything else.
pub fn checked_design(design: &str) -> ApiResult<String> {
    let choice = DesignChoice::from_stored(Some(design));
    match &choice {
        DesignChoice::Id(id) if !list_designs().iter().any(|d| &d.id == id) => {
            Err(ApiError::invalid(format!("Unknown sheet design \"{id}\".")))
        }
        _ => Ok(choice.to_stored()),
    }
}

/// #87: the design a character created now starts with. While the hidden switch is off a new
/// character is written without one (it reads as the general design, like every character from
/// before 1.6). M8 removes the switch: then this always returns `Some("auto")`, so characters created
/// from the 1.6 release on start on Auto (§9.2) and older files keep reading as "borealis".
#[must_use]
pub fn new_character_design() -> Option<String> {
    crate::sheet_features::sheet_layouts()
        .then(|| borealis_character::sheet_look::DESIGN_AUTO.to_string())
}

impl AppState {
    /// Designs for the pickers.
    #[must_use]
    pub fn list_designs(&self) -> Vec<DesignSummary> {
        list_designs()
    }

    /// Set a character's design.
    ///
    /// # Errors
    /// `invalid_argument` for an unknown design, `not_found` when the character is not open.
    pub fn set_character_design(&self, id: &str, design: &str) -> ApiResult<CharacterSnapshot> {
        let stored = checked_design(design)?;
        self.mutate(id, |_, d| {
            d.character.details.sheet_design = Some(stored);
            Ok(())
        })
    }

    /// Set a character's art amount (`None` = follow the app default).
    ///
    /// # Errors
    /// `invalid_argument` above 100, `not_found` when the character is not open.
    pub fn set_character_art(&self, id: &str, amount: Option<u8>) -> ApiResult<CharacterSnapshot> {
        if amount.is_some_and(|a| a > MAX_ART_AMOUNT) {
            return Err(ApiError::invalid("The art amount must be 0 to 100."));
        }
        self.mutate(id, |_, d| {
            d.character.details.sheet_art = amount;
            Ok(())
        })
    }

    /// The character's resolved design and hint.
    ///
    /// # Errors
    /// `not_found` when the character is not open.
    pub fn design_info(&self, id: &str, o: LookOverrides) -> ApiResult<DesignInfo> {
        let sheet = self.settings()?.sheet;
        self.read(id, |ctx, s| {
            let snap = ctx.hub.engine.derive(&s.character.build);
            let d = &s.character.details;
            Ok(design_info(
                d.sheet_design.as_deref(),
                d.sheet_art,
                &snap.classes,
                &sheet,
                o,
            ))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_character_from_before_the_update_reads_borealis_and_the_app_default() {
        let c = borealis_character::Character::from_json_str(
            r#"{"format":"borealis-character","format_version":2,"ruleset":"dnd2024",
               "meta":{"name":"Old"},"build":{"ruleset":"dnd2024","levels":[]}}"#,
        )
        .expect("1.5 file");
        let sheet = SheetSettings {
            art_default: 30,
            ..SheetSettings::default()
        };
        let info = design_info(
            c.details.sheet_design.as_deref(),
            c.details.sheet_art,
            &[],
            &sheet,
            LookOverrides::default(),
        );
        assert_eq!(info.choice, "borealis");
        assert_eq!(info.design.kind, DesignKind::General);
        assert_eq!(info.design.label, "Borealis");
        assert_eq!(info.art_amount, 30);
        assert!(info.art_follows_default && !info.fell_back);
        let wire = serde_json::to_value(&info).expect("json");
        for key in [
            "choice",
            "design",
            "reason",
            "fellBack",
            "artAmount",
            "artFollowsDefault",
            "inkUse",
        ] {
            assert!(wire.get(key).is_some(), "{key}");
        }
        assert!(wire["inkUse"]["pdfKb"].is_number());
        assert_eq!(wire["design"]["accent"].as_str().map(str::len), Some(7));
    }

    #[test]
    fn overrides_and_the_characters_own_amount_win() {
        let sheet = SheetSettings::default();
        let own = design_info(
            Some("auto"),
            Some(80),
            &[],
            &sheet,
            LookOverrides::default(),
        );
        assert_eq!((own.art_amount, own.art_follows_default), (80, false));
        assert_eq!(own.choice, "auto");
        let live = design_info(
            Some("auto"),
            Some(80),
            &[],
            &sheet,
            LookOverrides {
                amount: Some(0),
                ink: Some(true),
                paper: Some(SheetPaperSetting::A4),
            },
        );
        assert_eq!(live.art_amount, 0);
        assert!(live.ink_use.percent <= own.ink_use.percent);
    }

    #[test]
    fn a_missing_design_falls_back_with_a_note() {
        let info = design_info(
            Some("class.not-here"),
            None,
            &[],
            &SheetSettings::default(),
            LookOverrides::default(),
        );
        assert!(info.fell_back);
        assert!(!info.reason.is_empty());
    }

    #[test]
    fn only_known_designs_can_be_chosen() {
        assert_eq!(checked_design("auto").expect("auto"), "auto");
        assert_eq!(checked_design("borealis").expect("general"), "borealis");
        assert_eq!(checked_design("general").expect("general"), "borealis");
        let any = list_designs()
            .into_iter()
            .find(|d| d.kind == DesignKind::Expansion)
            .expect("an expansion");
        assert_eq!(checked_design(&any.id).expect("known"), any.id);
        assert!(checked_design("class.homebrew").is_err());
    }

    #[test]
    fn new_characters_start_on_auto_only_with_the_switch_on() {
        let expected = crate::sheet_features::sheet_layouts().then(|| "auto".to_string());
        assert_eq!(new_character_design(), expected);
    }
}
