//! Loading and validating layout files (spec §8). Imported files are untrusted input.
//!
//! Three outcomes: a file that is not a usable layout at all is refused ([`LayoutError`]); small
//! problems are fixed and reported ([`ProblemAction::Adjusted`]); blocks that break the grid rules are
//! reported and may be moved to the editor's "unplaced" tray ([`ProblemAction::Unplaced`]). Nothing is
//! fixed silently except stripping control characters.

use std::collections::HashSet;

use serde_json::Value;

use super::model::{
    Block, Layout, BLOCK_FLOOR, GRID_COLUMNS, GRID_ROWS, LAYOUT_FORMAT, LAYOUT_VERSION,
    TEXT_BASE_RANGE, TEXT_MIN_RANGE,
};

/// Largest layout file accepted, in bytes.
pub const MAX_FILE_BYTES: usize = 256 * 1024;
/// Most designed pages in a layout.
pub const MAX_PAGES: usize = 12;
/// Most blocks on one page.
pub const MAX_BLOCKS_PER_PAGE: usize = 60;
/// Longest layout name, in characters.
pub const MAX_NAME_CHARS: usize = 80;
/// Longest block title, in characters.
pub const MAX_TITLE_CHARS: usize = 60;
/// Longest description, in characters.
pub const MAX_DESCRIPTION_CHARS: usize = 1_000;
/// Longest of any other string (ids, author, kind, arrangement, option values), in characters.
pub const MAX_OTHER_CHARS: usize = 80;
/// Continuation page text columns.
const CONTINUATION_COLUMNS: (u32, u32) = (1, 3);
/// Name given to a layout whose name is empty.
const UNTITLED: &str = "Untitled layout";

/// Keys refused anywhere in a v1 file: designs, pictures, links and scripts have no place in a layout.
const FORBIDDEN_KEYS: &[&str] = &[
    "design",
    "sheetdesign",
    "art",
    "artamount",
    "sheetart",
    "image",
    "images",
    "picture",
    "background",
    "backgroundimage",
    "script",
    "url",
    "href",
    "src",
];

/// Why a file cannot be used as a layout at all.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LayoutError {
    /// Over [`MAX_FILE_BYTES`].
    #[error("The layout file is larger than 256 KB.")]
    TooLarge,
    /// Not JSON.
    #[error("This file is not a layout: it is not valid JSON ({0}).")]
    NotJson(String),
    /// JSON, but not a Borealis sheet layout.
    #[error("This file is not a Borealis sheet layout.")]
    NotALayout,
    /// Made by a newer Borealis.
    #[error("This layout was made with a newer Borealis. Update to use it.")]
    NewerVersion,
    /// A version that never existed.
    #[error("This layout has an unknown version ({0}).")]
    BadVersion(String),
    /// Contains a design, picture, link or script.
    #[error("Layouts can't contain {0}.")]
    Forbidden(String),
    /// Wrong shape (a missing key, a wrong type, an unknown page role).
    #[error("The layout file is damaged: {0}.")]
    Malformed(String),
    /// Not the 12 x 58 grid.
    #[error("The layout uses a {0} x {1} grid; Borealis layouts use 12 x 58.")]
    Grid(u32, u32),
    /// No designed pages.
    #[error("The layout has no pages.")]
    NoPages,
    /// Over [`MAX_PAGES`].
    #[error("The layout has more than 12 pages.")]
    TooManyPages,
    /// Over [`MAX_BLOCKS_PER_PAGE`] on one page (1-based page number).
    #[error("Page {0} has more than 60 blocks.")]
    TooManyBlocks(usize),
    /// Two pages share an id.
    #[error("Two pages share the id \"{0}\".")]
    DuplicatePage(String),
}

/// What was done about a problem.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProblemAction {
    /// Fixed (shortened, clamped, reset to a default) and reported.
    Adjusted,
    /// The block breaks the grid rules; it can go to the editor's "unplaced" tray.
    Unplaced,
}

/// One reported problem.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayoutProblem {
    /// Page index, or `None` for the layout itself.
    pub page: Option<usize>,
    /// Block index on that page, or `None`.
    pub block: Option<usize>,
    /// What is wrong and what was done, for the import report.
    pub message: String,
    /// What was done.
    pub action: ProblemAction,
}

/// A block taken off its page because it broke the grid rules.
#[derive(Debug, Clone, PartialEq)]
pub struct UnplacedBlock {
    /// The page it was on.
    pub page: usize,
    /// The block as it was in the file.
    pub block: Block,
}

/// A parsed, sanitized layout and the problems found in it.
#[derive(Debug, Clone, PartialEq)]
pub struct LayoutImport {
    /// The layout with every block still in place (offending ones included).
    pub layout: Layout,
    /// Problems, in file order.
    pub problems: Vec<LayoutProblem>,
}

impl LayoutImport {
    /// No block breaks the grid rules (adjustments may still have been made).
    #[must_use]
    pub fn is_clean(&self) -> bool {
        !self
            .problems
            .iter()
            .any(|p| p.action == ProblemAction::Unplaced)
    }

    /// The layout with the offending blocks taken off their pages, and those blocks.
    #[must_use]
    pub fn into_placed(self) -> (Layout, Vec<UnplacedBlock>) {
        let flagged: HashSet<(usize, usize)> = self
            .problems
            .iter()
            .filter(|p| p.action == ProblemAction::Unplaced)
            .filter_map(|p| Some((p.page?, p.block?)))
            .collect();
        let mut unplaced = Vec::new();
        let pages = self
            .layout
            .pages
            .into_iter()
            .enumerate()
            .map(|(pi, page)| {
                let (out, kept): (Vec<_>, Vec<_>) = page
                    .blocks
                    .into_iter()
                    .enumerate()
                    .partition(|(bi, _)| flagged.contains(&(pi, *bi)));
                let removed: HashSet<String> = out.iter().map(|(_, b)| b.id.clone()).collect();
                unplaced.extend(
                    out.into_iter()
                        .map(|(_, block)| UnplacedBlock { page: pi, block }),
                );
                let order = page.order.map(|o| {
                    o.into_iter()
                        .filter(|id| !removed.contains(id))
                        .collect::<Vec<_>>()
                });
                super::model::LayoutPage {
                    blocks: kept.into_iter().map(|(_, b)| b).collect(),
                    order,
                    ..page
                }
            })
            .collect();
        (
            Layout {
                pages,
                ..self.layout
            },
            unplaced,
        )
    }
}

/// Read a layout file: size cap, JSON, format and version (with migrations), forbidden content,
/// shape, caps and sanitizing, then the grid rules. Refuses unusable files; reports the rest.
pub fn parse_layout(bytes: &[u8]) -> Result<LayoutImport, LayoutError> {
    if bytes.len() > MAX_FILE_BYTES {
        return Err(LayoutError::TooLarge);
    }
    let value: Value =
        serde_json::from_slice(bytes).map_err(|e| LayoutError::NotJson(e.to_string()))?;
    let value = migrate(value)?;
    scan_forbidden(&value)?;
    let layout: Layout =
        serde_json::from_value(value).map_err(|e| LayoutError::Malformed(e.to_string()))?;
    check_fatal(&layout)?;
    let (layout, mut problems) = sanitize(layout);
    problems.extend(check_blocks(&layout));
    Ok(LayoutImport { layout, problems })
}

/// Check a layout made in the app (the editor, a built-in) before it is saved or printed: the
/// refusal rules plus every problem [`parse_layout`] would report. Changes nothing.
pub fn check_layout(layout: &Layout) -> Result<Vec<LayoutProblem>, LayoutError> {
    check_fatal(layout)?;
    let (_, mut problems) = sanitize(layout.clone());
    problems.extend(check_blocks(layout));
    Ok(problems)
}

/// One step per version: `MIGRATIONS[n]` turns version `n + 1` into version `n + 2`.
const MIGRATIONS: &[fn(Value) -> Value] = &[];

/// Check `format` and `version`, then bring an older file up to [`LAYOUT_VERSION`].
fn migrate(value: Value) -> Result<Value, LayoutError> {
    let Some(obj) = value.as_object() else {
        return Err(LayoutError::NotALayout);
    };
    if obj.get("format").and_then(Value::as_str) != Some(LAYOUT_FORMAT) {
        return Err(LayoutError::NotALayout);
    }
    let raw = obj.get("version");
    let version = raw
        .and_then(Value::as_u64)
        .ok_or_else(|| LayoutError::BadVersion(raw.map_or("none".into(), Value::to_string)))?;
    if version > u64::from(LAYOUT_VERSION) {
        return Err(LayoutError::NewerVersion);
    }
    if version == 0 {
        return Err(LayoutError::BadVersion(version.to_string()));
    }
    // version is 1..=LAYOUT_VERSION here, so the index is in range.
    let from = usize::try_from(version - 1).unwrap_or(0);
    let mut value = value;
    for step in MIGRATIONS.iter().skip(from) {
        value = step(value);
    }
    if let Some(obj) = value.as_object_mut() {
        obj.insert("version".into(), Value::from(LAYOUT_VERSION));
    }
    Ok(value)
}

/// Refuse design, picture, link and script content anywhere in the file, unknown keys included.
fn scan_forbidden(value: &Value) -> Result<(), LayoutError> {
    match value {
        Value::Object(map) => {
            for (key, v) in map {
                if FORBIDDEN_KEYS.contains(&key.to_ascii_lowercase().as_str()) {
                    return Err(LayoutError::Forbidden(format!(
                        "designs, pictures, links or scripts (key \"{}\")",
                        cap_chars(&strip_controls(key), MAX_OTHER_CHARS)
                    )));
                }
                scan_forbidden(v)?;
            }
            Ok(())
        }
        Value::Array(items) => items.iter().try_for_each(scan_forbidden),
        Value::String(s) if is_link_or_script(s) => Err(LayoutError::Forbidden(
            "links, file paths or scripts".into(),
        )),
        _ => Ok(()),
    }
}

fn is_link_or_script(s: &str) -> bool {
    let lower = s.trim_start().to_ascii_lowercase();
    lower.contains("://")
        || lower.contains("<script")
        || ["data:", "javascript:", "vbscript:", "file:"]
            .iter()
            .any(|p| lower.starts_with(p))
}

fn check_fatal(layout: &Layout) -> Result<(), LayoutError> {
    if layout.format != LAYOUT_FORMAT {
        return Err(LayoutError::NotALayout);
    }
    if layout.version != LAYOUT_VERSION {
        return Err(if layout.version > LAYOUT_VERSION {
            LayoutError::NewerVersion
        } else {
            LayoutError::BadVersion(layout.version.to_string())
        });
    }
    if strip_controls(&layout.id).trim().is_empty() {
        return Err(LayoutError::Malformed("the layout has no id".into()));
    }
    if layout.grid.columns != GRID_COLUMNS || layout.grid.rows != GRID_ROWS {
        return Err(LayoutError::Grid(layout.grid.columns, layout.grid.rows));
    }
    if layout.pages.is_empty() {
        return Err(LayoutError::NoPages);
    }
    if layout.pages.len() > MAX_PAGES {
        return Err(LayoutError::TooManyPages);
    }
    if let Some(i) = layout
        .pages
        .iter()
        .position(|p| p.blocks.len() > MAX_BLOCKS_PER_PAGE)
    {
        return Err(LayoutError::TooManyBlocks(i + 1));
    }
    let mut seen = HashSet::new();
    for page in &layout.pages {
        let id = strip_controls(&page.id);
        if !seen.insert(id.clone()) {
            return Err(LayoutError::DuplicatePage(cap_chars(&id, MAX_OTHER_CHARS)));
        }
    }
    Ok(())
}

/// Remove control characters (tabs and newlines included: every layout string is one line).
fn strip_controls(s: &str) -> String {
    s.chars().filter(|c| !c.is_control()).collect()
}

fn cap_chars(s: &str, max: usize) -> String {
    s.chars().take(max).collect()
}

/// Collects adjustments while sanitizing.
struct Sanitizer {
    problems: Vec<LayoutProblem>,
}

impl Sanitizer {
    fn note(&mut self, page: Option<usize>, block: Option<usize>, message: String) {
        self.problems.push(LayoutProblem {
            page,
            block,
            message,
            action: ProblemAction::Adjusted,
        });
    }

    /// Strip control characters and cap the length, reporting a cut.
    fn text(
        &mut self,
        s: String,
        max: usize,
        what: &str,
        at: (Option<usize>, Option<usize>),
    ) -> String {
        let clean = strip_controls(&s);
        if clean.chars().count() <= max {
            return clean;
        }
        self.note(
            at.0,
            at.1,
            format!("{what} was longer than {max} characters and was shortened."),
        );
        cap_chars(&clean, max)
    }

    /// Clamp a size to `range`, reporting a change.
    fn size(
        &mut self,
        v: f32,
        range: (f32, f32),
        what: &str,
        at: (Option<usize>, Option<usize>),
    ) -> f32 {
        if v.is_finite() && (range.0..=range.1).contains(&v) {
            return v;
        }
        let fixed = if v.is_finite() {
            v.clamp(range.0, range.1)
        } else {
            range.0
        };
        self.note(
            at.0,
            at.1,
            format!(
                "{what} {v} pt is outside {}-{} pt; set to {fixed} pt.",
                range.0, range.1
            ),
        );
        fixed
    }
}

/// Strip control characters, cap strings, clamp sizes and repair reading orders, reporting each change.
fn sanitize(layout: Layout) -> (Layout, Vec<LayoutProblem>) {
    let mut s = Sanitizer {
        problems: Vec::new(),
    };
    let top = (None, None);
    let mut name = s.text(layout.name, MAX_NAME_CHARS, "The name", top);
    if name.trim().is_empty() {
        s.note(
            None,
            None,
            format!("The layout had no name; it is called \"{UNTITLED}\"."),
        );
        name = UNTITLED.into();
    }
    let description = s.text(
        layout.description,
        MAX_DESCRIPTION_CHARS,
        "The description",
        top,
    );
    let author = s.text(layout.author, MAX_OTHER_CHARS, "The author", top);
    let created_with = s.text(layout.created_with, MAX_OTHER_CHARS, "The app version", top);
    let id = s.text(layout.id, MAX_OTHER_CHARS, "The id", top);
    let mut text = layout.text;
    text.base = s.size(text.base, TEXT_BASE_RANGE, "The base text size", top);
    text.min = s.size(text.min, TEXT_MIN_RANGE, "The smallest text size", top);
    let mut continuation = layout.continuation;
    let (lo, hi) = CONTINUATION_COLUMNS;
    if !(lo..=hi).contains(&continuation.columns) {
        let fixed = continuation.columns.clamp(lo, hi);
        s.note(
            None,
            None,
            format!("Continuation pages use {lo}-{hi} columns; set to {fixed}."),
        );
        continuation.columns = fixed;
    }
    let pages = layout
        .pages
        .into_iter()
        .enumerate()
        .map(|(pi, page)| sanitize_page(&mut s, pi, page))
        .collect();
    let layout = Layout {
        id,
        name,
        description,
        author,
        created_with,
        text,
        continuation,
        pages,
        ..layout
    };
    (layout, s.problems)
}

fn sanitize_page(
    s: &mut Sanitizer,
    pi: usize,
    page: super::model::LayoutPage,
) -> super::model::LayoutPage {
    let id = s.text(page.id, MAX_OTHER_CHARS, "A page id", (Some(pi), None));
    let blocks: Vec<Block> = page
        .blocks
        .into_iter()
        .enumerate()
        .map(|(bi, b)| sanitize_block(s, pi, bi, b))
        .collect();
    let order = page.order.map(|order| {
        let ids: HashSet<&str> = blocks.iter().map(|b| b.id.as_str()).collect();
        let mut seen = HashSet::new();
        let mut kept: Vec<String> = Vec::new();
        let mut dropped = false;
        for entry in order {
            let entry = strip_controls(&entry);
            if ids.contains(entry.as_str()) && seen.insert(entry.clone()) {
                kept.push(entry);
            } else {
                dropped = true;
            }
        }
        let missing: Vec<String> = blocks
            .iter()
            .filter(|b| !seen.contains(&b.id))
            .map(|b| b.id.clone())
            .collect();
        if dropped || !missing.is_empty() {
            s.note(
                Some(pi),
                None,
                format!(
                    "Page {}'s reading order did not list each block once; it was repaired.",
                    pi + 1
                ),
            );
        }
        kept.extend(missing);
        kept
    });
    super::model::LayoutPage {
        id,
        blocks,
        order,
        ..page
    }
}

fn sanitize_block(s: &mut Sanitizer, pi: usize, bi: usize, b: Block) -> Block {
    let at = (Some(pi), Some(bi));
    let id = s.text(b.id, MAX_OTHER_CHARS, "A block id", at);
    let kind = s.text(b.kind, MAX_OTHER_CHARS, "A block kind", at);
    let arrangement = b
        .arrangement
        .map(|a| s.text(a, MAX_OTHER_CHARS, "An arrangement", at));
    let title = b
        .title
        .map(|t| t.map(|t| s.text(t, MAX_TITLE_CHARS, "A block title", at)));
    let frame = b.frame.map(|f| s.text(f, MAX_OTHER_CHARS, "A frame", at));
    let options = b
        .options
        .into_iter()
        .map(|(k, v)| (strip_controls(&k), sanitize_value(s, v, at)))
        .collect();
    let fit = b.fit.map(|mut f| {
        f.base = f
            .base
            .map(|v| s.size(v, TEXT_BASE_RANGE, "A block's base text size", at));
        f.min = f
            .min
            .map(|v| s.size(v, TEXT_MIN_RANGE, "A block's smallest text size", at));
        f
    });
    Block {
        id,
        kind,
        arrangement,
        title,
        frame,
        options,
        fit,
        ..b
    }
}

fn sanitize_value(s: &mut Sanitizer, v: Value, at: (Option<usize>, Option<usize>)) -> Value {
    match v {
        Value::String(t) => Value::String(s.text(t, MAX_OTHER_CHARS, "A block option", at)),
        Value::Array(items) => Value::Array(
            items
                .into_iter()
                .map(|i| sanitize_value(s, i, at))
                .collect(),
        ),
        Value::Object(map) => Value::Object(
            map.into_iter()
                .map(|(k, v)| (strip_controls(&k), sanitize_value(s, v, at)))
                .collect(),
        ),
        other => other,
    }
}

/// The grid rules: inside the grid, at least the 2 x 2 floor, unique ids, no overlaps (§8).
/// A block that breaks one is reported as [`ProblemAction::Unplaced`]; overlaps blame the later block.
fn check_blocks(layout: &Layout) -> Vec<LayoutProblem> {
    let mut problems = Vec::new();
    let mut ids = HashSet::new();
    for (pi, page) in layout.pages.iter().enumerate() {
        let mut placed: Vec<&Block> = Vec::new();
        for (bi, b) in page.blocks.iter().enumerate() {
            let reason = block_reason(b, &placed, &mut ids);
            match reason {
                Some(message) => problems.push(LayoutProblem {
                    page: Some(pi),
                    block: Some(bi),
                    message: format!("Page {}: {message}", pi + 1),
                    action: ProblemAction::Unplaced,
                }),
                None => placed.push(b),
            }
        }
    }
    problems
}

fn block_reason(b: &Block, placed: &[&Block], ids: &mut HashSet<String>) -> Option<String> {
    let name = block_label(b);
    if b.id.trim().is_empty() {
        return Some(format!("{name} has no id."));
    }
    let floor = i64::from(BLOCK_FLOOR);
    if b.w < floor || b.h < floor {
        return Some(format!(
            "{name} is {} x {} cells; blocks are at least {floor} x {floor}.",
            b.w, b.h
        ));
    }
    let (cols, rows) = (i64::from(GRID_COLUMNS), i64::from(GRID_ROWS));
    if b.x < 0 || b.y < 0 || b.x + b.w > cols || b.y + b.h > rows {
        return Some(format!("{name} lies outside the {cols} x {rows} grid."));
    }
    if let Some(other) = placed.iter().find(|o| o.overlaps(b)) {
        return Some(format!("{name} overlaps {}.", block_label(other)));
    }
    if !ids.insert(b.id.clone()) {
        return Some(format!(
            "{name} has the same id as another block (\"{}\").",
            b.id
        ));
    }
    None
}

/// "Skills" or "Unknown block (xyz)" for messages.
fn block_label(b: &Block) -> String {
    match b.catalogue_kind() {
        Some(k) => k.name.to_string(),
        None => format!("Unknown block ({})", cap_chars(&b.kind, MAX_OTHER_CHARS)),
    }
}
