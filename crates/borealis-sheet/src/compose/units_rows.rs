//! Table units: attack, limited-use and spell rows with their heads, and the slots block. Rows
//! never split (spec §7 rule 7); a table that continues repeats its column labels.

use super::items::Dx;
use super::labels::fit_label;
use super::units::Unit;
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
        Unit::AtkHead(title) if w < FULL_ATTACK_W => narrow_head(c, rect, title.as_deref()),
        Unit::AtkHead(title) => lists::attack_head(c, rect, d, title.as_deref()) - y,
        Unit::AtkRow(i) if w < FULL_ATTACK_W => narrow_row(c, d, rect, *i),
        Unit::AtkRow(i) => lists::attack_row(c, rect, d, *i) - y,
        Unit::UseHead(title) => lists::uses_head(c, rect, title.as_deref()) - y,
        Unit::UseRow(i) => lists::use_row(c, rect, d, *i) - y,
        Unit::SpellPooled => match d.spellcasting.pooled {
            Some(pool) => spells_slots::pooled(c, rect, pool, &sfx) + BLOCK_GAP,
            None => 0.0,
        },
        Unit::SpellHead(_) if dx.env.slots_placed => spells_table::intro(c, rect),
        Unit::SpellHead(n) => match caster(d, *n) {
            Some(k) => {
                let h = slots(c, rect, *n, k, &sfx);
                h + spells_table::intro(c, (x, y + h, w))
            }
            None => 0.0,
        },
        Unit::Slots(n) => match caster(d, *n) {
            Some(k) => slots(c, rect, *n, k, &sfx),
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

/// Cast strip, slot tracker and pact slots of caster `n`; returns the height.
fn slots(c: &mut Canvas, (x, y, w): (f32, f32, f32), n: usize, k: &CasterData, sfx: &str) -> f32 {
    let mut h = spells_slots::strip(c, (x, y, w), n, k, sfx) + BLOCK_GAP;
    if k.has_slot_tracker() {
        let head = ("Spell slots", "tick when expended", None);
        h += spells_slots::slot_table(c, (x, y + h, w), SlotIds::Class(n), k.slots, head, sfx);
    }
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
fn spell_names(c: &mut Canvas, (x, y, w): (f32, f32, f32), level: u32, names: &[String]) -> f32 {
    let title = if level == 0 {
        "Cantrips".to_string()
    } else {
        format!("{} level", spells_table::ordinal(level))
    };
    let lt = Txt::new(c.s(7.2), Style::SerifBold, c.pal.ink);
    let lead = c.s(9.0);
    c.put(x, y + c.s(7.0), &lt.within(w), &title);
    let t = Txt::new(c.s(7.0), Style::Sans, c.pal.ink);
    let lines = name_lines(t.style, t.size, w - 6.0, names);
    for (i, l) in lines.iter().enumerate() {
        c.put(
            x + 6.0,
            y + lead * (i as f32 + 1.0) + c.s(7.0),
            &t.within(w - 6.0),
            l,
        );
    }
    lead * (lines.len() as f32 + 1.0) + c.s(3.0)
}

/// `names` joined with middots into lines of at most `max` points; a name never breaks across
/// lines (one longer than a line gets a line of its own).
fn name_lines(style: Style, size: f32, max: f32, names: &[String]) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut cur = String::new();
    for name in names {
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
