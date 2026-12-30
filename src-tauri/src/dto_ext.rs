//! Contract DTOs for equipment requests, item rows, sheet and compendium payloads, traces.

use crate::dto::{ElementSummary, Ruleset};
use borealis_engine::{Diagnostic, Severity, StatTrace, StepKind, TraceStep};
use serde::{Deserialize, Serialize};

/// Where the UI wants an item equipped.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum EquipRequest {
    /// Let the engine pick.
    #[serde(rename = "auto")]
    Auto,
    /// Armor or a worn item.
    #[serde(rename = "worn")]
    Worn,
    /// Main hand.
    #[serde(rename = "primary")]
    Primary,
    /// Off hand.
    #[serde(rename = "secondary")]
    Secondary,
    /// Both hands (two-handed weapon).
    #[serde(rename = "two-handed")]
    TwoHanded,
    /// A versatile weapon held in both hands.
    #[serde(rename = "versatile")]
    Versatile,
}

/// Editable item fields.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ItemPatch {
    /// Alternative display name.
    pub display_name: Option<String>,
    /// Free notes.
    pub notes: Option<String>,
    /// Show in the inventory table.
    pub list_in_inventory: Option<bool>,
    /// Print an item card ("show card").
    pub show_card: Option<bool>,
}

/// Item search filter (the `characterId` restricts to the character's ruleset and sources).
#[derive(Debug, Clone, Default)]
pub struct ItemFilter {
    /// Equipment-screen category (exact name), e.g. `Weapons`.
    pub category: Option<String>,
    /// Name text.
    pub query: Option<String>,
    /// Source name.
    pub source: Option<String>,
    /// Page size.
    pub limit: Option<usize>,
    /// Page start.
    pub offset: Option<usize>,
    /// Character whose ruleset and source restrictions apply.
    pub character_id: Option<String>,
}

/// One equipment-screen category and how many items the character can see in it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemCategory {
    /// Category name (a `category` setter value or one of Aurora's fixed names).
    pub name: String,
    /// Items listed under it for the character.
    pub count: usize,
}

/// A catalogue item row.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemSummary {
    #[serde(flatten)]
    /// The element row.
    pub summary: ElementSummary,
    /// Category (e.g. `Weapons`).
    pub category: String,
    /// Price in copper pieces.
    pub cost_cp: u64,
    /// Weight in pounds.
    pub weight: f64,
    /// Needs attunement.
    pub requires_attunement: bool,
    /// GitHub #143: a magic item's rarity as its content gives it; absent for ordinary gear.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rarity: Option<String>,
    /// B-55: from bundled content (the SRD packs, `PackOrigin::Core`); the add-item list's
    /// default version order puts imported content first.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub bundled: bool,
}

/// Sheet export request options.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SheetOptionsDto {
    /// `pdf` (default) or `html`.
    pub format: Option<String>,
    /// The device region's paper (B-147), used while the Paper setting is unset.
    pub default_paper: Option<crate::settings::SheetPaperSetting>,
    /// #87 (§9.9): the preview's art amount while the Sheet page's art slider moves, instead of
    /// the character's kept amount. Only `render_sheet` reads it; files print the kept amount.
    pub art_amount: Option<u8>,
}

/// `share_sheet` (TV2, B-144) and `share_layout` (#87) result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SheetShare {
    /// File name of the shared file.
    pub file_name: String,
    /// True when the backend opened the system share sheet (Android).
    pub shared: bool,
    /// Media type of the file.
    pub mime: String,
    /// The bytes, for the web view's own share sheet, when the backend did not share (iOS).
    pub data_base64: Option<String>,
}

impl SheetShare {
    /// The answer for `file`: its bytes go back only when the backend did not share it.
    #[must_use]
    pub fn new(file: crate::sheet_api::SheetFile, shared: bool) -> Self {
        Self::of(file.file_name, file.mime, &file.bytes, shared)
    }

    /// The answer for a file named `file_name`: its bytes go back only when the backend did not
    /// share it.
    #[must_use]
    pub fn of(file_name: String, mime: &str, bytes: &[u8], shared: bool) -> Self {
        use base64::engine::general_purpose::STANDARD;
        use base64::Engine as _;
        Self {
            data_base64: (!shared).then(|| STANDARD.encode(bytes)),
            mime: mime.into(),
            file_name,
            shared,
        }
    }
}

/// HTML preview of the sheet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SheetPreview {
    /// Self-contained document.
    pub html: String,
    /// Number of pages.
    pub page_count: usize,
    /// RFC 3339 time.
    pub generated_at: String,
}

/// Compendium search request.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompendiumQuery {
    /// Free text.
    #[serde(default)]
    pub query: String,
    /// Contract element types.
    #[serde(default)]
    pub types: Option<Vec<String>>,
    /// Source names.
    #[serde(default)]
    pub sources: Option<Vec<String>>,
    /// `dnd2014`, `dnd2024` or `any`.
    #[serde(default)]
    pub ruleset: Option<String>,
    /// Page size.
    #[serde(default)]
    pub limit: usize,
    /// Page start.
    #[serde(default)]
    pub offset: usize,
}

/// One facet value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Facet {
    /// Filter id.
    pub id: String,
    /// Display label.
    pub label: String,
    /// Elements matching.
    pub count: usize,
}

/// Compendium filter facets.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CompendiumFacets {
    /// Element types present.
    pub types: Vec<Facet>,
    /// Sources present.
    pub sources: Vec<Facet>,
}

/// A label/value fact line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ElementFact {
    /// Label.
    pub label: String,
    /// Value.
    pub value: String,
}

/// Full element for the detail pane.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ElementDetail {
    #[serde(flatten)]
    /// The list row.
    pub summary: ElementSummary,
    /// Sanitised description.
    pub description_html: String,
    /// Fact lines.
    pub facts: Vec<ElementFact>,
    /// What choosing the element grants, in level order.
    pub grants: Vec<ElementGrant>,
    /// HC20: a homebrew pack overrides this element ("Changed by <pack>", spec 22.6).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub changed_by: Option<crate::homebrew_overrides::ElementChangedBy>,
    /// The other elements it grants, offers, creates or names, with their own text, for the
    /// description pane's linked cards (rules first, then the description's markup).
    pub links: Vec<ElementLink>,
}

/// One linked element of a description: an element the described one grants, offers, creates,
/// applies or names by id.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ElementLink {
    #[serde(flatten)]
    /// The linked element's list row.
    pub summary: ElementSummary,
    /// Its content type as the content names it ("Magic Item", "Condition").
    pub content_type: String,
    /// How it is linked: `grant`, `select`, `rule` or `description`.
    pub via: String,
    /// Its sanitised description (a creature's stat block included).
    pub description_html: String,
}

/// One line of a description's Grants list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ElementGrant {
    /// What is granted or chosen ("Rage", "Choose 2: Skill Proficiency (Barbarian)").
    pub name: String,
    /// The character level it comes at (1 when ungated).
    pub level: u32,
    /// A3: a granted trait, feature or feat's sanitised text, so the card says what it does;
    /// empty for one-line grants (proficiencies, languages, choices).
    pub description_html: String,
}

/// A diagnostic touching a trace.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DiagnosticDto {
    /// Machine code.
    pub code: String,
    /// `info`, `warning` or `error`.
    pub severity: String,
    /// Message.
    pub message: String,
    /// Element concerned.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub element: Option<String>,
}

/// One step of a statistic trace.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TraceStepDto {
    /// Group.
    pub group: String,
    /// `seed`, `derived` or `rule`.
    pub kind: String,
    /// Label.
    pub label: String,
    /// Owning element id.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub element_id: Option<String>,
    /// Owning element name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub element_name: Option<String>,
    /// Rule kind.
    pub rule_kind: String,
    /// Contributed value.
    pub value: i32,
    /// Value as written.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub raw_value: Option<String>,
    /// Stacking label.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bonus: Option<String>,
    /// Conditions.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub condition: Option<String>,
    /// Counted in the total.
    pub included: bool,
    /// Why not (or a note).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// Steps of a referenced statistic.
    pub inputs: Vec<TraceStepDto>,
}

/// The provenance trace of one statistic.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatTraceDto {
    /// Statistic name.
    pub stat: String,
    /// Sum of the seed steps.
    pub base: i32,
    /// Steps in evaluation order.
    pub steps: Vec<TraceStepDto>,
    /// Final value.
    pub value: i32,
    /// Diagnostics touching the trace.
    pub diagnostics: Vec<DiagnosticDto>,
}

impl From<&TraceStep> for TraceStepDto {
    fn from(s: &TraceStep) -> Self {
        Self {
            group: s.group.clone(),
            kind: match s.kind {
                StepKind::Seed => "seed",
                StepKind::Derived => "derived",
                StepKind::Rule => "rule",
            }
            .into(),
            label: s.label.clone(),
            element_id: s.element_id.clone(),
            element_name: s.element_name.clone(),
            rule_kind: s.rule_kind.clone(),
            value: s.value,
            raw_value: s.raw_value.clone(),
            bonus: s.bonus.clone(),
            condition: s.condition.clone(),
            included: s.included,
            reason: s.reason.clone(),
            inputs: s.inputs.iter().map(Self::from).collect(),
        }
    }
}

impl From<&Diagnostic> for DiagnosticDto {
    fn from(d: &Diagnostic) -> Self {
        Self {
            code: d.code.clone(),
            severity: match d.severity {
                Severity::Info => "info",
                Severity::Warning => "warning",
                Severity::Error => "error",
            }
            .into(),
            message: d.message.clone(),
            element: d.element.clone(),
        }
    }
}

impl From<&StatTrace> for StatTraceDto {
    fn from(t: &StatTrace) -> Self {
        Self {
            stat: t.stat.clone(),
            base: t.base,
            steps: t.steps.iter().map(TraceStepDto::from).collect(),
            value: t.value,
            diagnostics: t.diagnostics.iter().map(DiagnosticDto::from).collect(),
        }
    }
}

/// Does an element of `ruleset` belong in a listing for `wanted`?
#[must_use]
pub fn ruleset_matches(element: Option<Ruleset>, wanted: Ruleset) -> bool {
    element.is_none_or(|r| r.compatible_with(wanted))
}
