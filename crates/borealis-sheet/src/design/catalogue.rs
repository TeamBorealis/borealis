//! The compiled-in designs: the general design, 12 SRD class designs, the Gunslinger class design
//! (a common homebrew class name, matched by name like the others) and 12 SRD subclass expansions
//! (spec §9.6). Manifests are resources (not user-importable in 1.6, §9.3), so no art from
//! outside reaches the PDF.

use std::sync::OnceLock;

use super::manifest::{self, parse_hex, DesignKind, Manifest, GENERAL_ID, NO_ART};
use super::pieces::library;
use super::{DesignSummary, ResolvedDesign, Slots};

/// Every manifest file in `crates/borealis-sheet/designs/` (a test checks the list is complete).
pub(crate) const SOURCES: [(&str, &str); 26] = [
    ("general", include_str!("../../designs/general.design.json")),
    (
        "barbarian",
        include_str!("../../designs/class.barbarian.design.json"),
    ),
    ("bard", include_str!("../../designs/class.bard.design.json")),
    (
        "cleric",
        include_str!("../../designs/class.cleric.design.json"),
    ),
    (
        "druid",
        include_str!("../../designs/class.druid.design.json"),
    ),
    (
        "fighter",
        include_str!("../../designs/class.fighter.design.json"),
    ),
    ("monk", include_str!("../../designs/class.monk.design.json")),
    (
        "paladin",
        include_str!("../../designs/class.paladin.design.json"),
    ),
    (
        "ranger",
        include_str!("../../designs/class.ranger.design.json"),
    ),
    (
        "rogue",
        include_str!("../../designs/class.rogue.design.json"),
    ),
    (
        "sorcerer",
        include_str!("../../designs/class.sorcerer.design.json"),
    ),
    (
        "warlock",
        include_str!("../../designs/class.warlock.design.json"),
    ),
    (
        "wizard",
        include_str!("../../designs/class.wizard.design.json"),
    ),
    (
        "gunslinger",
        include_str!("../../designs/class.gunslinger.design.json"),
    ),
    (
        "berserker",
        include_str!("../../designs/expansion.barbarian.berserker.design.json"),
    ),
    (
        "lore",
        include_str!("../../designs/expansion.bard.lore.design.json"),
    ),
    (
        "life",
        include_str!("../../designs/expansion.cleric.life.design.json"),
    ),
    (
        "land",
        include_str!("../../designs/expansion.druid.land.design.json"),
    ),
    (
        "champion",
        include_str!("../../designs/expansion.fighter.champion.design.json"),
    ),
    (
        "openhand",
        include_str!("../../designs/expansion.monk.openhand.design.json"),
    ),
    (
        "devotion",
        include_str!("../../designs/expansion.paladin.devotion.design.json"),
    ),
    (
        "hunter",
        include_str!("../../designs/expansion.ranger.hunter.design.json"),
    ),
    (
        "thief",
        include_str!("../../designs/expansion.rogue.thief.design.json"),
    ),
    (
        "draconic",
        include_str!("../../designs/expansion.sorcerer.draconic.design.json"),
    ),
    (
        "fiend",
        include_str!("../../designs/expansion.warlock.fiend.design.json"),
    ),
    (
        "evoker",
        include_str!("../../designs/expansion.wizard.evoker.design.json"),
    ),
];

/// Parse every source (a parse failure is reported, not skipped silently).
pub(crate) fn parse_all() -> (Vec<Manifest>, Vec<String>) {
    let mut ok = Vec::new();
    let mut errors = Vec::new();
    for (name, src) in SOURCES {
        match serde_json::from_str::<Manifest>(src) {
            Ok(m) => ok.push(m),
            Err(e) => errors.push(format!("{name}: {e}")),
        }
    }
    (ok, errors)
}

struct Catalogue {
    designs: Vec<ResolvedDesign>,
}

/// The valid designs, flattened (expansion -> class -> general). Invalid manifests are a build
/// error caught by the tests; at run time they are left out and logged.
fn catalogue() -> &'static Catalogue {
    static CAT: OnceLock<Catalogue> = OnceLock::new();
    CAT.get_or_init(|| {
        let (manifests, errors) = parse_all();
        let problems = manifest::problems(&manifests, library());
        for p in errors.iter().chain(&problems) {
            tracing::error!(problem = %p, "sheet design manifest");
        }
        let bad = |m: &Manifest| {
            problems
                .iter()
                .any(|p| p.starts_with(&format!("{}:", m.id)))
        };
        let designs = manifests
            .iter()
            .filter(|m| !bad(m))
            .filter_map(|m| flatten(m, &manifests))
            .collect();
        Catalogue { designs }
    })
}

fn slots(map: Option<&std::collections::BTreeMap<String, String>>) -> Slots {
    let get = |k: &str| map.and_then(|m| m.get(k)).cloned();
    Slots {
        frame: get("frame"),
        corner: get("corner"),
        band: get("band"),
        sigil: get("sigil").filter(|s| s != NO_ART),
        mark: get("mark"),
        ornament: get("ornament"),
        edges: get("edges"),
        background: get("background"),
        texture: get("texture"),
    }
}

/// Ink slots fall back to the colour drawing (drawn in greys); the texture is left out in ink.
fn ink_slots(colour: &Slots, ink: Slots) -> Slots {
    Slots {
        frame: ink.frame.or_else(|| colour.frame.clone()),
        corner: ink.corner.or_else(|| colour.corner.clone()),
        band: ink.band.or_else(|| colour.band.clone()),
        sigil: ink.sigil.or_else(|| colour.sigil.clone()),
        mark: ink.mark.or_else(|| colour.mark.clone()),
        ornament: ink.ornament.or_else(|| colour.ornament.clone()),
        edges: ink.edges.or_else(|| colour.edges.clone()),
        background: ink.background.or_else(|| colour.background.clone()),
        texture: None,
    }
}

fn flatten(m: &Manifest, all: &[Manifest]) -> Option<ResolvedDesign> {
    let base = match m.kind {
        DesignKind::Expansion => all.iter().find(|o| Some(&o.id) == m.extends.as_ref())?,
        _ => m,
    };
    let colors = base.colors.as_ref()?;
    let bg = base.background.as_ref()?;
    let art = slots(base.art.as_ref());
    let mut ink_art = ink_slots(&art, slots(base.ink.as_ref()));
    let mut art = art;
    let mut accent = parse_hex(&colors.accent)?;
    if m.kind == DesignKind::Expansion {
        let o = m.overrides.clone().unwrap_or_default();
        let ink = slots(m.ink.as_ref());
        if let Some(a) = o.get("accent") {
            accent = parse_hex(a)?;
        }
        if let Some(s) = o.get("sigil") {
            art.sigil = Some(s.clone());
            ink_art.sigil = ink.sigil.or_else(|| Some(s.clone()));
        }
        if let Some(s) = o.get("ornament") {
            art.ornament = Some(s.clone());
            ink_art.ornament = ink.ornament.or_else(|| Some(s.clone()));
        }
    }
    Some(ResolvedDesign {
        id: m.id.clone(),
        name: m.name.clone(),
        kind: m.kind,
        class_id: (m.kind != DesignKind::General).then(|| base.id.clone()),
        class_name: (m.kind != DesignKind::General).then(|| base.name.clone()),
        accent,
        wash: parse_hex(&colors.wash)?,
        max_opacity: bg.max_opacity,
        ink_max_opacity: bg.ink_max_opacity,
        class_names: base.matches.class_names.clone(),
        subclass_names: m.matches.subclass_names.clone(),
        art,
        ink_art,
    })
}

/// Every valid design.
pub(crate) fn designs() -> &'static [ResolvedDesign] {
    &catalogue().designs
}

/// A design by id.
pub(crate) fn find(id: &str) -> Option<&'static ResolvedDesign> {
    designs().iter().find(|d| d.id == id)
}

/// The general Borealis design. Always present: if its manifest were broken (a build error the
/// tests catch), a built-in copy of today's slots stands in.
pub(crate) fn general() -> ResolvedDesign {
    if let Some(d) = find(GENERAL_ID) {
        return d.clone();
    }
    let art = Slots::general();
    ResolvedDesign {
        id: GENERAL_ID.into(),
        name: "Borealis".into(),
        kind: DesignKind::General,
        class_id: None,
        class_name: None,
        accent: [0xB3, 0x80, 0x00],
        wash: [0x30, 0x57, 0x54],
        max_opacity: 0.24,
        ink_max_opacity: 0.16,
        class_names: Vec::new(),
        subclass_names: Vec::new(),
        ink_art: art.ink(),
        art,
    }
}

/// Designs for the pickers: the general design, then each class design followed by its
/// expansions, classes in name order.
pub fn list_designs() -> Vec<DesignSummary> {
    let all = designs();
    let summary = |d: &ResolvedDesign| DesignSummary {
        id: d.id.clone(),
        name: d.name.clone(),
        kind: d.kind,
        class_id: d
            .class_id
            .clone()
            .filter(|_| d.kind == DesignKind::Expansion),
        accent: hex(d.accent),
    };
    let mut out: Vec<DesignSummary> = all
        .iter()
        .filter(|d| d.kind == DesignKind::General)
        .map(summary)
        .collect();
    let mut classes: Vec<&ResolvedDesign> =
        all.iter().filter(|d| d.kind == DesignKind::Class).collect();
    classes.sort_by(|a, b| a.name.cmp(&b.name));
    for c in classes {
        out.push(summary(c));
        let mut exps: Vec<&ResolvedDesign> = all
            .iter()
            .filter(|d| d.kind == DesignKind::Expansion && d.class_id.as_deref() == Some(&c.id))
            .collect();
        exps.sort_by(|a, b| a.name.cmp(&b.name));
        out.extend(exps.into_iter().map(summary));
    }
    out
}

/// `#RRGGBB`.
pub(crate) fn hex(c: super::Rgb) -> String {
    format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2])
}
