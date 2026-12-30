//! Table units: attack, limited-use and spell rows with their heads, and the slots block. Rows
//! never split (spec §7 rule 7); a table that continues repeats its column labels.

use super::items::Dx;
use super::labels::fit_label;
use super::plan::Title;
use super::units::{set_heading, Atk, SlotStyle, Unit};
use super::{attack_table, classic_more, units_alt};
use crate::fonts::Style;
use crate::layout::grid::{Align, Canvas, Txt, LABEL_SIZE};
use crate::layout::lists;
use crate::layout::page_spells::spells_slots::{self, SlotIds};
use crate::layout::page_spells::spells_table;
use crate::layout::page_spells::BLOCK_GAP;
use crate::model_ids as id;
use crate::model_types::{CasterData, SheetData, SpellRow};

/// Row height of the narrow attack table.
const NARROW_ROW: f32 = 13.0;
/// Below this width the attack table uses its narrow arrangement (name, hit, damage).
pub(crate) const FULL_ATTACK_W: f32 = 300.0;

/// The id suffix of a chain's page ordinal: none on its first page, then `@2`, `@3`...
fn sfx(ordinal: u32) -> String {
    if ordinal <= 1 {
        String::new()
    } else {
        format!("@{ordinal}")
    }
}

fn caster(d: &SheetData, n: usize) -> Option<&CasterData> {
    n.checked_sub(1).and_then(|i| d.spellcasting.casters.get(i))
}

/// Spell row `index` (1-based over cantrips then spells, the field id index) of a caster.
pub(crate) fn spell_row(c: &CasterData, index: usize) -> Option<&SpellRow> {
    let i = index.checked_sub(1)?;
    if i < c.cantrips.len() {
        c.cantrips.get(i)
    } else {
        c.spells.get(i - c.cantrips.len())
    }
}

/// Draw a table unit; returns the height used.
pub(crate) fn draw(dx: &mut Dx, u: &Unit, (x, y, w): (f32, f32, f32), avail: f32) -> f32 {
    let d = dx.env.d;
    let sfx = sfx(dx.cx.ordinal);
    let c = &mut *dx.cx.c;
    let rect = (x, y, w);
    match u {
        Unit::AtkHead(title, Atk::Classic) => {
            classic_more::attack_head(c, d, rect, title.as_deref())
        }
        Unit::AtkRow(i, Atk::Classic) => classic_more::attack_row(c, d, rect, *i),
        Unit::AtkNotes => classic_more::attack_notes(c, rect),
        Unit::AtkHead(title, style) if narrow(*style, w) => narrow_head(c, rect, title.as_deref()),
        Unit::AtkHead(title, _) => attack_table::head(c, rect, d, title.as_deref()) - y,
        Unit::AtkRow(i, style) if narrow(*style, w) => narrow_row(c, d, rect, *i),
        Unit::AtkRow(i, _) => attack_table::row(c, rect, d, *i) - y,
        Unit::UseHead(list, title) => lists::uses_head(c, rect, *list, title.as_deref()) - y,
        Unit::UseRow(list, i) => lists::use_row(c, rect, d, (*list, *i)) - y,
        Unit::SpellPooled(t) => match d.spellcasting.pooled {
            Some(pool) => {
                set_heading(c, t);
                let h = spells_slots::pooled(c, rect, pool, &sfx) + BLOCK_GAP;
                c.next_heading = None;
                h
            }
            None => 0.0,
        },
        Unit::SpellHead(_, t) if dx.env.slots_placed => {
            set_heading(c, t);
            let h = spells_table::intro(c, rect);
            c.next_heading = None;
            h
        }
        Unit::SpellHead(n, t) => match caster(d, *n) {
            Some(k) => {
                let h = slots(c, rect, (*n, k), (SlotStyle::Row, &Title::Default), &sfx);
                set_heading(c, t);
                let i = spells_table::intro(c, (x, y + h, w));
                c.next_heading = None;
                h + i
            }
            None => 0.0,
        },
        Unit::Slots(n, style, t) => match caster(d, *n) {
            Some(k) => slots(c, rect, (*n, k), (*style, t), &sfx),
            None => 0.0,
        },
        Unit::ClassicCasting => classic_casting(c, d, rect, &sfx),
        Unit::ClassicLevel {
            caster: n,
            level,
            cont,
        } => c.group("TR", |c| {
            if *cont {
                classic_more::spell_level_continued(c, rect, *level)
            } else {
                classic_more::spell_level(c, d, rect, (*n, *level), &sfx)
            }
        }),
        Unit::ClassicSpell {
            caster: n, index, ..
        } => match caster(d, *n).and_then(|k| spell_row(k, *index).map(|r| (k, r))) {
            Some((k, row)) => c.group("TR", |c| {
                classic_more::spell(c, rect, (*n, *index), (row, k), &sfx)
            }),
            None => 0.0,
        },
        Unit::SpellCaster(n) => match caster(d, *n) {
            Some(k) => caster_line(c, rect, &k.class),
            None => 0.0,
        },
        Unit::SpellContHead(n) => match caster(d, *n) {
            Some(k) => spells_table::continued_head(c, rect, &k.class),
            None => 0.0,
        },
        Unit::SpellLevel {
            caster: n,
            level,
            cont,
        } => {
            let pooled = d.spellcasting.pooled.map(|s| s.slots);
            let sub = match caster(d, *n) {
                Some(k) if !*cont && !k.other => {
                    if k.slots_pooled {
                        pooled
                    } else {
                        Some(k.slots)
                    }
                }
                _ => None,
            };
            c.group("TR", |c| {
                spells_table::level_header(c, rect, *level, *cont, sub)
            })
        }
        Unit::SpellRow {
            caster: n, index, ..
        } => match caster(d, *n).and_then(|k| spell_row(k, *index).map(|r| (k, r))) {
            Some((k, row)) => c.group("TR", |cv| {
                spells_table::row(cv, rect, (*n, *index), (row, k), &sfx)
            }),
            None => 0.0,
        },
        Unit::SpellEmpty(_) => spells_table::empty(c, rect),
        Unit::SpellNames { level, names, .. } => spell_names(c, rect, *level, names),
        _ => {
            let _ = avail;
            0.0
        }
    }
}

/// Gap between the casting headers of several casters.
const CASTING_GAP: f32 = 10.0;

/// The Classic casting header of every caster side by side; returns the height.
fn classic_casting(c: &mut Canvas, d: &SheetData, (x, y, w): (f32, f32, f32), sfx: &str) -> f32 {
    let casters = &d.spellcasting.casters;
    let n = casters.len().max(1) as f32;
    let cw = (w - CASTING_GAP * (n - 1.0)) / n;
    casters
        .iter()
        .enumerate()
        .map(|(i, k)| {
            let at = x + i as f32 * (cw + CASTING_GAP);
            classic_more::casting_header(c, (at, y, cw), (i + 1, k), sfx)
        })
        .fold(0.0, f32::max)
}

/// Whether an attack table is set narrow (name, hit, damage).
fn narrow(style: Atk, w: f32) -> bool {
    style == Atk::Narrow || w < FULL_ATTACK_W
}

/// Cast strip, slot tracker and pact slots of caster `n`; returns the height.
fn slots(
    c: &mut Canvas,
    (x, y, w): (f32, f32, f32),
    (n, k): (usize, &CasterData),
    (style, title): (SlotStyle, &Title),
    sfx: &str,
) -> f32 {
    let mut h = spells_slots::strip(c, (x, y, w), n, k, sfx) + BLOCK_GAP;
    set_heading(c, title);
    if k.has_slot_tracker() && style == SlotStyle::Grid {
        h += units_alt::slots_grid(c, (x, y + h, w), n, k, sfx);
    } else if k.has_slot_tracker() {
        let head = ("Spell slots", "tick when expended", None);
        h += spells_slots::slot_table(c, (x, y + h, w), SlotIds::Class(n), k.slots, head, sfx);
    }
    c.next_heading = None;
    if let Some(pact) = k.pact {
        h += spells_slots::pact(c, (x, y + h, w), n, pact, sfx);
    }
    h
}

/// Column starts of the narrow attack table: name, hit, damage.
fn narrow_cols(x: f32, w: f32) -> (f32, f32, f32) {
    (x, x + w * 0.52, x + w * 0.70)
}

fn narrow_head(c: &mut Canvas, (x, y, w): (f32, f32, f32), title: Option<&str>) -> f32 {
    let top = match title {
        Some(t) => c.heading(x, y, w, t, None),
        None => y,
    };
    let (nx, hx, dx) = narrow_cols(x, w);
    let size = LABEL_SIZE * c.k;
    let hb = top + 6.0;
    c.open_group("Table");
    c.header_row(|c| {
        let name = fit_label("NAME", size, hx - nx - 4.0);
        c.label(nx + 2.0, hb, Align::Start, &name);
        let hit = fit_label("HIT / DC", size, dx - hx - 2.0);
        c.label(dx - 2.0, hb, Align::End, &hit);
        let dmg = fit_label("DAMAGE & TYPE", size, x + w - dx - 4.0);
        c.label(dx + 2.0, hb, Align::Start, &dmg);
    });
    let line = top + 9.5;
    c.hline(x, x + w, line, c.pal.ink, 0.9);
    line - y
}

fn narrow_row(c: &mut Canvas, d: &SheetData, (x, y, w): (f32, f32, f32), i: usize) -> f32 {
    let Some(a) = d.combat.attacks.get(i) else {
        return 0.0;
    };
    let n = i + 1;
    let (nx, hx, dx) = narrow_cols(x, w);
    let base = y + NARROW_ROW * 0.68;
    let h = NARROW_ROW - 2.0;
    let b = Txt::new(c.s(7.6), Style::SansBold, c.pal.ink);
    c.group("TR", |c| {
        c.text_field(
            &id::atk(n, "name"),
            "Attack name",
            (nx + 1.0, y + 1.0, hx - nx - 2.0, h),
            base,
            &a.name,
            &b,
        );
        c.text_field(
            &id::atk(n, "bonus"),
            "Attack bonus or save DC",
            (hx, y + 1.0, dx - hx - 2.0, h),
            base,
            &a.bonus,
            &b.align(Align::End),
        );
        let t = Txt::new(c.s(7.2), Style::Sans, c.pal.ink);
        c.text_field(
            &id::atk(n, "damage"),
            "Damage",
            (dx + 1.0, y + 1.0, x + w - dx - 2.0, h),
            base,
            &a.damage,
            &t,
        );
        c.hline(x, x + w, y + NARROW_ROW, c.pal.rule, 0.5);
    });
    NARROW_ROW
}

/// One level of the by-level names arrangement: the level and its spell names, wrapped.
/// A caster's name over its spells (by level, names): the class, then "spells".
fn caster_line(c: &mut Canvas, (x, y, w): (f32, f32, f32), class: &str) -> f32 {
    let t = Txt::new(c.s(7.6), Style::SerifBold, c.pal.ink).within(w * 0.7);
    let sub = Txt::new(c.s(6.6), Style::SansItalic, c.pal.ink2);
    let base = y + c.s(8.0);
    let used = c.put(x, base, &t, class);
    c.put(x + 4.0 + used, base, &sub.within(w - used - 4.0), "spells");
    c.hline(x, x + w, y + c.s(10.5), c.pal.rule, 0.5);
    c.s(12.5)
}

fn spell_names(c: &mut Canvas, (x, y, w): (f32, f32, f32), level: u32, names: &[String]) -> f32 {
    let title = if level == 0 {
        "Cantrips".to_string()
    } else {
        format!("{} level", spells_table::ordinal(level))
    };
    // The level leads the first line; the names follow it and wrap under it, indented.
    let lt = Txt::new(c.s(7.2), Style::SerifBold, c.pal.ink);
    let lead = c.s(9.0);
    let base = y + c.s(7.0);
    let label_w = c.put(x, base, &lt.within(w * 0.5), &title);
    let t = Txt::new(c.s(7.0), Style::Sans, c.pal.ink);
    let first = x + label_w + c.s(4.0);
    let lines = name_lines(t.style, t.size, (x + w - first, w - INDENT), names);
    for (i, l) in lines.iter().enumerate() {
        let (lx, room) = if i == 0 {
            (first, x + w - first)
        } else {
            (x + INDENT, w - INDENT)
        };
        c.put(lx, base + lead * i as f32, &t.within(room), l);
    }
    lead * lines.len().max(1) as f32 + c.s(2.0)
}

/// Indent of the wrapped lines of a spell level's names.
const INDENT: f32 = 6.0;

/// `names` joined with middots into lines of at most `first` points (the first line), then
/// `rest`; a name never breaks across lines (one longer than a line gets a line of its own).
fn name_lines(style: Style, size: f32, (first, rest): (f32, f32), names: &[String]) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut cur = String::new();
    for name in names {
        let max = if lines.is_empty() { first } else { rest };
        if lines.is_empty() && cur.is_empty() && crate::fonts::text_width(style, name, size) > max {
            // Too long beside the level: the names start on the next line.
            lines.push(String::new());
        }
        let max = if lines.is_empty() { first } else { rest };
        let trial = if cur.is_empty() {
            name.clone()
        } else {
            format!("{cur} \u{b7} {name}")
        };
        if cur.is_empty() || crate::fonts::text_width(style, &trial, size) <= max {
            cur = trial;
        } else {
            lines.push(std::mem::replace(&mut cur, name.clone()));
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    lines
}
