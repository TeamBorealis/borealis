//! Built-in layouts (spec §10): read-only JSON resources compiled into the crate.
//!
//! Borealis is an edition pair: [`BOREALIS_ID`] resolves to the 2014 or 2024 layout, which
//! reproduce today's page sets. A test keeps every built-in valid, so a bad resource fails CI.

use super::model::{Layout, LayoutEdition, LayoutStyle};
use super::validate::parse_layout;

/// Id of the default layout; resolves per edition ([`builtin_for`]).
pub const BOREALIS_ID: &str = "builtin:borealis";
/// Prefix of every built-in id. User layouts may not use it.
pub const BUILTIN_PREFIX: &str = "builtin:";
/// Id of the built-in Classic layout (§10.1).
pub const CLASSIC_ID: &str = "builtin:classic";

/// The built-in layout files, in picker order (the Borealis pair first).
const BUILTIN_FILES: &[&str] = &[
    include_str!("../../layouts/borealis-2024.sheet-layout.json"),
    include_str!("../../layouts/borealis-2014.sheet-layout.json"),
    include_str!("../../layouts/compact.sheet-layout.json"),
    include_str!("../../layouts/classic.sheet-layout.json"),
    include_str!("../../layouts/blank.sheet-layout.json"),
];

/// Every built-in layout, in picker order. A resource that fails to load is left out (and fails the tests).
#[must_use]
pub fn builtin_layouts() -> Vec<Layout> {
    BUILTIN_FILES
        .iter()
        .filter_map(|src| match parse_layout(src.as_bytes()) {
            Ok(import) => Some(import.layout),
            Err(err) => {
                tracing::error!(%err, "a built-in sheet layout does not load");
                None
            }
        })
        .collect()
}

/// The built-in layout with this id for a character of `edition` (`Y2014` or `Y2024`).
/// [`BOREALIS_ID`] picks the Borealis layout of that edition.
#[must_use]
pub fn builtin_for(id: &str, edition: LayoutEdition) -> Option<Layout> {
    let wanted = if id == BOREALIS_ID {
        match edition {
            LayoutEdition::Y2014 => "builtin:borealis-2014",
            LayoutEdition::Y2024 | LayoutEdition::Any => "builtin:borealis-2024",
        }
    } else {
        id
    };
    builtin_layouts().into_iter().find(|l| l.id == wanted)
}

/// Whether a layout id names a built-in (read-only) layout.
#[must_use]
pub fn is_builtin_id(id: &str) -> bool {
    id.starts_with(BUILTIN_PREFIX)
}

/// Whether a layout uses the Classic look (§10.1: the Classic switch is on while it is the default).
#[must_use]
pub fn is_classic(layout: &Layout) -> bool {
    layout.style == LayoutStyle::Classic
}
