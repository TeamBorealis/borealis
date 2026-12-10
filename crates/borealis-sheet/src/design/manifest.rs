//! Design manifests (spec §9.3): one small JSON file per design, compiled in as crate resources
//! (`crates/borealis-sheet/designs/*.design.json`, written by `tools/sheet-art/build.mjs`), and the
//! rules every manifest must follow. Designs match classes and subclasses by name only (S15): a
//! manifest with element ids does not parse.

use std::collections::BTreeMap;

use serde::Deserialize;

use super::pieces::Library;
use super::Rgb;

pub(crate) const FORMAT: &str = "borealis.sheet-design";
pub(crate) const VERSION: u32 = 1;
/// The general Borealis design's id.
pub const GENERAL_ID: &str = "general";
/// The nine art slots (§9.1).
pub(crate) const SLOTS: [&str; 9] = [
    "frame",
    "corner",
    "band",
    "sigil",
    "mark",
    "ornament",
    "edges",
    "background",
    "texture",
];
/// Slots drawn from each paper's own geometry (`<ref>.letter`, `<ref>.a4`).
pub(crate) const PAPER_SLOTS: [&str; 3] = ["frame", "edges", "background"];
/// What an expansion may override (§9.3).
pub(crate) const EXPANSION_OVERRIDES: [&str; 3] = ["accent", "sigil", "ornament"];
/// The general design has no class sigil (today's header has none).
pub(crate) const NO_ART: &str = "none";
/// Minimum contrast of an accent on white (it marks proficiency together with shape).
pub(crate) const MIN_ACCENT_CONTRAST: f32 = 3.0;

/// Kind of design.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum DesignKind {
    /// The general Borealis design (today's art).
    General,
    /// A class design.
    Class,
    /// A subclass expansion of a class design.
    Expansion,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(crate) struct Match {
    #[serde(default)]
    pub class_names: Vec<String>,
    #[serde(default)]
    pub subclass_names: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Colors {
    pub accent: String,
    pub wash: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(crate) struct Background {
    pub max_opacity: f32,
    pub ink_max_opacity: f32,
}

/// One manifest file.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Manifest {
    pub format: String,
    pub version: u32,
    pub id: String,
    pub kind: DesignKind,
    pub name: String,
    #[serde(default)]
    pub extends: Option<String>,
    #[serde(default, rename = "match")]
    pub matches: Match,
    #[serde(default)]
    pub colors: Option<Colors>,
    #[serde(default)]
    pub art: Option<BTreeMap<String, String>>,
    #[serde(default)]
    pub background: Option<Background>,
    #[serde(default)]
    pub ink: Option<BTreeMap<String, String>>,
    #[serde(default, rename = "override")]
    pub overrides: Option<BTreeMap<String, String>>,
}

/// Parse `#RRGGBB`.
pub(crate) fn parse_hex(s: &str) -> Option<Rgb> {
    let h = s.strip_prefix('#').filter(|h| h.len() == 6)?;
    let v = u32::from_str_radix(h, 16).ok()?;
    Some([(v >> 16) as u8, (v >> 8) as u8, v as u8])
}

/// WCAG relative luminance.
pub(crate) fn luminance(c: Rgb) -> f32 {
    let lin = |v: u8| {
        let s = f32::from(v) / 255.0;
        if s <= 0.039_28 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(c[0]) + 0.7152 * lin(c[1]) + 0.0722 * lin(c[2])
}

/// WCAG contrast ratio of two colours.
pub(crate) fn contrast(a: Rgb, b: Rgb) -> f32 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// Every problem with a set of manifests against the art library (empty = valid).
pub(crate) fn problems(manifests: &[Manifest], lib: &Library) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for m in manifests {
        if !seen.insert(m.id.as_str()) {
            out.push(format!("{}: duplicate id", m.id));
        }
        let mut p = |msg: String| out.push(format!("{}: {msg}", m.id));
        if m.format != FORMAT || m.version != VERSION {
            p(format!("format {} version {}", m.format, m.version));
        }
        if m.name.trim().is_empty() {
            p("empty name".into());
        }
        match m.kind {
            DesignKind::General => general_rules(m, lib, &mut p),
            DesignKind::Class => class_rules(m, lib, &mut p),
            DesignKind::Expansion => expansion_rules(m, manifests, lib, &mut p),
        }
    }
    if !manifests.iter().any(|m| m.kind == DesignKind::General) {
        out.push("no general design".into());
    }
    out
}

fn check_accent(hex: &str, p: &mut impl FnMut(String)) {
    match parse_hex(hex) {
        None => p(format!("colour {hex} is not #RRGGBB")),
        Some(c) if contrast(c, [255; 3]) < MIN_ACCENT_CONTRAST => {
            p(format!("accent {hex} is under 3:1 on white"));
        }
        Some(_) => {}
    }
}

/// A full design (general or class): every slot, both colours, the background's maximum opacity.
fn full_design_rules(m: &Manifest, lib: &Library, p: &mut impl FnMut(String)) {
    match &m.colors {
        Some(c) => {
            check_accent(&c.accent, p);
            if parse_hex(&c.wash).is_none() {
                p(format!("wash {} is not #RRGGBB", c.wash));
            }
        }
        None => p("missing colors".into()),
    }
    match &m.background {
        Some(b) if b.max_opacity > 0.0 && b.max_opacity <= 0.5 => {
            if !(b.ink_max_opacity > 0.0 && b.ink_max_opacity <= b.max_opacity) {
                p("inkMaxOpacity must be in (0, maxOpacity]".into());
            }
        }
        _ => p("background.maxOpacity missing or outside (0, 0.5]".into()),
    }
    let art = m.art.clone().unwrap_or_default();
    for slot in SLOTS {
        match art.get(slot) {
            None => p(format!("art slot {slot} missing")),
            Some(r) => check_ref(slot, r, m.kind == DesignKind::General, lib, p),
        }
    }
    for (slot, r) in m.ink.iter().flatten() {
        if slot == "texture" || !SLOTS.contains(&slot.as_str()) {
            p(format!("ink slot {slot} not allowed"));
        } else {
            check_ref(slot, r, m.kind == DesignKind::General, lib, p);
        }
    }
    for (slot, _) in art.iter().filter(|(s, _)| !SLOTS.contains(&s.as_str())) {
        p(format!("unknown art slot {slot}"));
    }
    if m.overrides.is_some() {
        p("only expansions override".into());
    }
}

fn check_ref(slot: &str, r: &str, general: bool, lib: &Library, p: &mut impl FnMut(String)) {
    if r == NO_ART && general && slot == "sigil" {
        return;
    }
    let names: Vec<String> = if PAPER_SLOTS.contains(&slot) {
        ["letter", "a4"]
            .iter()
            .map(|pp| format!("{r}.{pp}"))
            .collect()
    } else {
        vec![r.to_string()]
    };
    for n in names {
        if lib.get(&n).is_none() {
            p(format!("{slot} art {n} is not in the art library"));
        }
    }
}

fn general_rules(m: &Manifest, lib: &Library, p: &mut impl FnMut(String)) {
    if m.id != GENERAL_ID || m.extends.is_some() {
        p("the general design has id \"general\" and extends nothing".into());
    }
    full_design_rules(m, lib, p);
}

fn class_rules(m: &Manifest, lib: &Library, p: &mut impl FnMut(String)) {
    if m.extends.as_deref() != Some(GENERAL_ID) {
        p("a class design extends \"general\"".into());
    }
    if m.matches.class_names.is_empty() || !m.matches.subclass_names.is_empty() {
        p("a class design matches classNames only".into());
    }
    full_design_rules(m, lib, p);
}

fn expansion_rules(m: &Manifest, all: &[Manifest], lib: &Library, p: &mut impl FnMut(String)) {
    let parent = m.extends.as_deref().unwrap_or_default();
    if !all
        .iter()
        .any(|o| o.id == parent && o.kind == DesignKind::Class)
    {
        p(format!("extends {parent:?}, which is not a class design"));
    }
    if m.matches.subclass_names.is_empty() || !m.matches.class_names.is_empty() {
        p("an expansion matches subclassNames only".into());
    }
    if m.art.is_some() || m.colors.is_some() || m.background.is_some() {
        p("an expansion may override only accent, sigil and ornament".into());
    }
    let overrides = m.overrides.clone().unwrap_or_default();
    for (key, value) in &overrides {
        if !EXPANSION_OVERRIDES.contains(&key.as_str()) {
            p(format!(
                "an expansion may override only accent, sigil and ornament, not {key}"
            ));
        } else if key == "accent" {
            check_accent(value, p);
        } else {
            check_ref(key, value, false, lib, p);
        }
    }
    if !overrides.contains_key("accent") {
        p("an expansion overrides the accent".into());
    }
    for (slot, r) in m.ink.iter().flatten() {
        if slot == "sigil" || slot == "ornament" {
            check_ref(slot, r, false, lib, p);
        } else {
            p(format!(
                "an expansion's ink may hold only sigil and ornament, not {slot}"
            ));
        }
    }
}
