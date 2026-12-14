//! Compact (one page) holds real characters (#87): the two characters of the 1.6 showcase and a
//! sweep of every SRD class at levels 1, 3, 5, 10 and 20 in both editions plus multiclass
//! characters, on Letter and A4. Its blocks move their shared edges to the rows each character's
//! content needs (`flex`), the feature list steps down from full text to summaries to names, and
//! nothing continues on a second page.
//!
//! The bound (spec §7: continuation only beyond a stated bound): with the app's default of
//! prepared spells only, every sweep character prints on one page. With "include unprepared
//! spells" on, a caster who lists more than [`SPELL_BOUND`] spells (high-level 2024 casters who
//! prepare from their whole list: 115 to 200 spells) continues the spell list, and only the
//! spell list, on a second page; 103 spells (a 2014 Cleric 20) still fit.

use super::tests::{compose_opts, options};
use super::tests_props::check;
use super::*;
use crate::model_fixtures_demo as demo;
use crate::model_fixtures_sweep as sweep;
use crate::sheet_layout::{builtin_for, LayoutEdition};
use crate::{Paper, SheetOptions, SheetTheme};
use borealis_content::Ruleset;
use std::sync::OnceLock;

/// Spells a sweep character may list before Compact continues its spell list (see the bound in
/// the module docs); every sweep character at or under it prints on one page.
const SPELL_BOUND: usize = 100;

fn compact() -> Layout {
    builtin_for("builtin:compact", LayoutEdition::Any).expect("compact")
}

/// Compose options in the general design at today's art amount; `unprepared` lists the spells
/// a caster has not prepared too (off in the app by default).
fn options_for(paper: Paper, theme: SheetTheme, unprepared: bool) -> ComposeOptions {
    let o = SheetOptions {
        paper,
        theme,
        include_non_prepared_spells: unprepared,
        ..options()
    };
    ComposeOptions {
        art: Some(ArtLook::new(crate::design::catalogue::general(), 45, false)),
        ..compose_opts(&o)
    }
}

/// What keeps a Compact composition from being one clean page.
fn one_page_problems(at: &str, c: &Composed, min: f32) -> Vec<String> {
    let mut out = Vec::new();
    if c.kinds != [PageKind::Designed(0)] {
        out.push(format!("{at}: pages {:?}", c.kinds));
    }
    for r in &c.blocks {
        if r.printed_whole_on.is_some() {
            out.push(format!("{at}: {} moved whole", r.block_id));
        }
        if r.fitted_size < min - 0.01 {
            out.push(format!("{at}: {} at {} pt", r.block_id, r.fitted_size));
        }
        for w in r.warnings.iter().filter(|w| w.contains("outside")) {
            out.push(format!("{at}: {} {w}", r.block_id));
        }
    }
    out
}

#[test]
fn compact_prints_the_showcase_characters_on_one_page() {
    let l = compact();
    let mut problems = Vec::new();
    for (name, d) in [
        ("Brannoc", demo::brannoc_2014()),
        ("Seraphine", demo::seraphine_2024()),
    ] {
        for paper in [Paper::Letter, Paper::A4] {
            for theme in [SheetTheme::Colour, SheetTheme::Ink] {
                for unprepared in [false, true] {
                    let at = format!("{name} {paper:?} {theme:?} unprepared {unprepared}");
                    let c = compose(&d, &l, &options_for(paper, theme, unprepared));
                    problems.extend(one_page_problems(&at, &c, l.text.min));
                }
            }
            let at = format!("{name} {paper:?}");
            problems.extend(check(
                &at,
                &d,
                &l,
                &options_for(paper, SheetTheme::Colour, false),
            ));
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// The sweep of `ruleset`, built once.
fn sweep_of(ruleset: Ruleset) -> &'static [(String, SheetData)] {
    static Y2014: OnceLock<Vec<(String, SheetData)>> = OnceLock::new();
    static Y2024: OnceLock<Vec<(String, SheetData)>> = OnceLock::new();
    let cell = if ruleset == Ruleset::Dnd2014 {
        &Y2014
    } else {
        &Y2024
    };
    cell.get_or_init(|| sweep::sweep(ruleset))
}

/// Spells the sheet lists for `d` (cantrips and leveled spells, every caster).
fn listed_spells(d: &SheetData, unprepared: bool) -> usize {
    d.spellcasting
        .casters
        .iter()
        .map(|k| k.cantrips.len() + k.listed(unprepared).len())
        .sum()
}

/// Every sweep character of `ruleset` on one page with the app's default of prepared spells
/// only; with unprepared spells, one page up to [`SPELL_BOUND`] spells, past it only the spell
/// list continues.
fn sweep_problems(ruleset: Ruleset, unprepared: bool) -> Vec<String> {
    let l = compact();
    let mut problems = Vec::new();
    for (name, d) in sweep_of(ruleset) {
        let spells = listed_spells(d, unprepared);
        if unprepared && spells == listed_spells(d, false) {
            // Prints as with prepared spells only (tested there).
            continue;
        }
        for paper in [Paper::Letter, Paper::A4] {
            let at = format!("{name} {paper:?} unprepared {unprepared} ({spells} spells)");
            let c = compose(d, &l, &options_for(paper, SheetTheme::Colour, unprepared));
            if spells <= SPELL_BOUND || c.kinds == [PageKind::Designed(0)] {
                problems.extend(one_page_problems(&at, &c, l.text.min));
                continue;
            }
            let continued: Vec<&str> = c
                .blocks
                .iter()
                .filter(|r| {
                    r.continues_on.is_some_and(|to| to != r.page) || r.printed_whole_on.is_some()
                })
                .map(|r| r.block_id.as_str())
                .collect();
            if continued != ["p1-spells"] {
                problems.push(format!(
                    "{at}: past the bound only spells continue: {continued:?}"
                ));
            }
        }
    }
    problems
}

#[test]
fn compact_prints_every_2014_sweep_character_on_one_page() {
    let problems = sweep_problems(Ruleset::Dnd2014, false);
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn compact_prints_every_2024_sweep_character_on_one_page() {
    let problems = sweep_problems(Ruleset::Dnd2024, false);
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn compact_continues_only_a_spell_list_past_the_bound() {
    let mut problems = sweep_problems(Ruleset::Dnd2014, true);
    problems.extend(sweep_problems(Ruleset::Dnd2024, true));
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}
