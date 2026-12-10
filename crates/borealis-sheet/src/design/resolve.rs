//! Which design a character's sheet uses (spec §9.2): the stored choice, Auto by highest class,
//! and the reason shown next to the picker. Classes and subclasses match designs by name only,
//! case-insensitively (S15).

use borealis_engine::snapshot::ClassSnapshot;
use borealis_engine::ClassSlot;

use super::catalogue::{designs, find, general};
use super::manifest::{DesignKind, GENERAL_ID};
use super::ResolvedDesign;

/// Stored value of Auto.
const AUTO: &str = "auto";
/// Stored value of the general Borealis design.
const BOREALIS: &str = "borealis";

/// A character's design setting (`details.sheetDesign`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DesignChoice {
    /// The highest class's design (default for characters created from 1.6 on).
    Auto,
    /// The general Borealis design (characters from before 1.6 keep it, S10).
    General,
    /// A design by id (`class.wizard`, `expansion.wizard.evoker`).
    Id(String),
}

impl DesignChoice {
    /// Read the stored string: `"auto"`, `"borealis"`, or a design id. Absent or empty is
    /// `"borealis"`: a file from before 1.6 keeps today's design (§14).
    #[must_use]
    pub fn from_stored(value: Option<&str>) -> DesignChoice {
        let v = value.map(str::trim).unwrap_or_default();
        if v.is_empty() || v.eq_ignore_ascii_case(BOREALIS) || v == GENERAL_ID {
            DesignChoice::General
        } else if v.eq_ignore_ascii_case(AUTO) {
            DesignChoice::Auto
        } else {
            DesignChoice::Id(v.to_string())
        }
    }

    /// The string to store.
    #[must_use]
    pub fn to_stored(&self) -> String {
        match self {
            DesignChoice::Auto => AUTO.into(),
            DesignChoice::General => BOREALIS.into(),
            DesignChoice::Id(id) => id.clone(),
        }
    }
}

/// The design a sheet uses, and why.
#[derive(Debug, Clone, PartialEq)]
pub struct DesignResolution {
    pub design: ResolvedDesign,
    /// Shown with Auto: "Wizard · Evoker expansion: Wizard 7 is the highest class (Fighter 2),
    /// and its subclass Evoker has an expansion".
    pub reason: String,
    /// The chosen design is missing on this device, so Auto was used (the reason says so).
    pub fell_back: bool,
}

/// Resolve `choice` for a character with `classes`.
#[must_use]
pub fn resolve_design(choice: &DesignChoice, classes: &[ClassSnapshot]) -> DesignResolution {
    match choice {
        DesignChoice::Auto => auto(classes),
        DesignChoice::General => DesignResolution {
            design: general(),
            reason: "Borealis design, chosen for this character".into(),
            fell_back: false,
        },
        DesignChoice::Id(id) => match find(id) {
            Some(d) => DesignResolution {
                reason: format!("{} design, chosen for this character", d.label()),
                design: d.clone(),
                fell_back: false,
            },
            None => {
                let a = auto(classes);
                DesignResolution {
                    reason: format!(
                        "The design \"{id}\" is not available on this device, so Auto is used. {}",
                        a.reason
                    ),
                    design: a.design,
                    fell_back: true,
                }
            }
        },
    }
}

fn same_name(a: &str, b: &str) -> bool {
    a.trim().eq_ignore_ascii_case(b.trim())
}

/// Order of "taken first": the starting class, then multiclasses by starting level.
fn taken_order(slot: &ClassSlot) -> u32 {
    match slot {
        ClassSlot::Main => 0,
        ClassSlot::Multi { starting_level } => starting_level.saturating_add(1),
    }
}

/// The primary class (§9.2 step 1): highest level; a tie goes to the class taken first.
fn primary(classes: &[ClassSnapshot]) -> Option<&ClassSnapshot> {
    classes
        .iter()
        .filter(|c| c.class.is_some() && c.level > 0)
        .min_by_key(|c| (std::cmp::Reverse(c.level), taken_order(&c.slot)))
}

fn class_label(c: &ClassSnapshot) -> String {
    let name = c.class.as_ref().map_or("", |e| e.name.as_str());
    format!("{name} {}", c.level)
}

/// "Wizard 7 is the highest class (Fighter 2)" and its variants.
fn why_primary(p: &ClassSnapshot, classes: &[ClassSnapshot]) -> String {
    let others: Vec<&ClassSnapshot> = classes
        .iter()
        .filter(|c| c.class.is_some() && c.level > 0 && !std::ptr::eq(*c, p))
        .collect();
    if others.is_empty() {
        return format!("{} is the only class", class_label(p));
    }
    let list = others
        .iter()
        .map(|c| class_label(c))
        .collect::<Vec<_>>()
        .join(", ");
    if others.iter().any(|c| c.level == p.level) {
        format!(
            "{} is the starting class of the highest level ({list})",
            class_label(p)
        )
    } else {
        format!("{} is the highest class ({list})", class_label(p))
    }
}

fn auto(classes: &[ClassSnapshot]) -> DesignResolution {
    let Some(p) = primary(classes) else {
        return DesignResolution {
            design: general(),
            reason: "Borealis design: the character has no class yet".into(),
            fell_back: false,
        };
    };
    let class_name = p.class.as_ref().map_or("", |e| e.name.as_str());
    let why = why_primary(p, classes);
    let Some(class_design) = designs().iter().find(|d| {
        d.kind == DesignKind::Class && d.class_names.iter().any(|n| same_name(n, class_name))
    }) else {
        return DesignResolution {
            design: general(),
            reason: format!("Borealis design: {why}, and {class_name} has no class design"),
            fell_back: false,
        };
    };
    // Only the primary class's subclass counts (§9.2).
    let expansion = p.archetypes.iter().find_map(|sub| {
        designs()
            .iter()
            .find(|d| {
                d.kind == DesignKind::Expansion
                    && d.class_id.as_deref() == Some(class_design.id.as_str())
                    && d.subclass_names.iter().any(|n| same_name(n, &sub.name))
            })
            .map(|d| (d, sub.name.as_str()))
    });
    match expansion {
        Some((d, sub)) => DesignResolution {
            reason: format!(
                "{} expansion: {why}, and its subclass {sub} has an expansion",
                d.label()
            ),
            design: d.clone(),
            fell_back: false,
        },
        None => DesignResolution {
            reason: format!("{} design: {why}", class_design.label()),
            design: class_design.clone(),
            fell_back: false,
        },
    }
}
