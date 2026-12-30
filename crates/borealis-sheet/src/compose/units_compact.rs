//! The compact arrangements of the Compact (one page) preset: spellcasting in one strip per
//! caster over a single row of slot levels, and coins with carrying in one strip. They print the
//! same values under the same field names as the row arrangements they stand in for.

use super::labels::{fit_label, short_form};
use crate::fonts::{text_width, Style};
use crate::layout::grid::{fit_size, tracked_width, Align, Canvas, Txt, FIELD_PAD, LABEL_SIZE};
use crate::layout::page_features::features_flow::{group_digits, trim_num, Cx};
use crate::model_ids as id;
use crate::model_types::{CasterData, SheetData};
use crate::pdf_draw::signed;
use crate::pdf_draw::typographic_minus;
use crate::pdf_form::{Mark, Shape};
use crate::sheet_layout::LABEL_FLOOR_PT;

/// Gap between the cells of a strip.
const CELL_GAP: f32 = 3.0;
/// Baseline of a cell's caption, from the strip top.
const CAPTION_BASE: f32 = 5.2;
/// Top and height of a cell's value field, from the strip top.
const VALUE_TOP: f32 = 6.6;
const VALUE_H: f32 = 10.5;
/// Baseline of a value, from the strip top.
const VALUE_BASE: f32 = 14.6;
/// Height of a strip (captions over values).
const STRIP_H: f32 = 17.5;
/// Gap between the parts of the slots block.
const PART_GAP: f32 = 3.0;
/// Slot tick boxes: size and step.
const BOX: f32 = 6.0;
const BOX_STEP: f32 = 7.4;
/// Height of a slot cell's top line (level and total) and the room for one row of ticks.
const LEVEL_LINE: f32 = 8.6;
const TICK_ROW: f32 = 8.0;
/// Room for the level number and the total beside the ticks of a slot cell.
const LEVEL_ROOM: f32 = 12.0;
/// Narrowest cell of a strip.
const MIN_CELL: f32 = 16.0;

/// One captioned value of a strip.
struct Cell {
    caption: &'static str,
    id: String,
    tip: &'static str,
    value: String,
}

/// Captioned values side by side in `w`; returns the height. Each cell gets the room its
/// caption (short form) and value need, and the rest is shared evenly; when even that is too
/// wide, the cells share `w` in proportion and the values shrink (never cut, spec §7 rule 11).
fn strip(c: &mut Canvas, (x, y, w): (f32, f32, f32), cells: &[Cell]) -> f32 {
    let k = c.k;
    let avail = w - CELL_GAP * (cells.len() as f32 - 1.0);
    let size = LABEL_SIZE * k;
    let t = Txt::new(8.4 * k, Style::SerifBold, c.pal.ink).align(Align::Center);
    let need: Vec<f32> = cells
        .iter()
        .map(|cell| {
            let short = short_form(cell.caption).unwrap_or(cell.caption);
            let caption = tracked_width(Style::SansBold, short, size) + 2.0;
            let value = text_width(t.style, &typographic_minus(&cell.value), t.size);
            caption.max(value + 2.0 * FIELD_PAD + 4.0).max(MIN_CELL)
        })
        .collect();
    let sum: f32 = need.iter().sum();
    let extra = ((avail - sum) / cells.len() as f32).max(0.0);
    let scale = (avail / sum).min(1.0);
    let mut left = x;
    for (cell, n) in cells.iter().zip(&need) {
        let cw = n * scale + extra;
        let caption = fit_label(cell.caption, size, cw - 1.0);
        c.label(
            left + cw / 2.0,
            y + CAPTION_BASE * k,
            Align::Center,
            &caption,
        );
        let value = typographic_minus(&cell.value);
        let room = cw - 2.0 * FIELD_PAD - 0.5;
        let vt = t.sized(fit_size(t.style, &value, t.size, LABEL_FLOOR_PT, room));
        c.tinted_field(
            &cell.id,
            cell.tip,
            (left, y + VALUE_TOP * k, cw, VALUE_H * k),
            y + VALUE_BASE * k,
            &cell.value,
            &vt,
        );
        left += cw + CELL_GAP;
    }
    STRIP_H * k
}

/// The caster's casting values (the row arrangement's cast strip, in one line).
fn caster_cells(n: usize, k: &CasterData, sfx: &str) -> Vec<Cell> {
    let known = |v: String| {
        if k.ability_name.is_empty() {
            String::new()
        } else {
            v
        }
    };
    let prepared = if k.prepares {
        match k.prepare_limit {
            Some(limit) => format!("{} / {limit}", k.prepared_count),
            None => k.prepared_count.to_string(),
        }
    } else if k.other {
        String::new()
    } else {
        format!("{} known", k.cantrips.len() + k.spells.len())
    };
    let cell = |caption, part: &str, tip, value| Cell {
        caption,
        id: format!("{}{sfx}", id::spell_head(n, part)),
        tip,
        value,
    };
    vec![
        cell(
            "SPELLCASTING CLASS",
            "class",
            "Spellcasting class",
            k.class.clone(),
        ),
        cell(
            "SPELLCASTING ABILITY",
            "ability",
            "Spellcasting ability",
            k.ability_name.clone(),
        ),
        cell(
            "MODIFIER",
            "mod",
            "Spellcasting modifier",
            known(signed(i64::from(k.ability_modifier))),
        ),
        cell(
            "SPELL SAVE DC",
            "dc",
            "Spell save DC",
            known(k.dc.to_string()),
        ),
        cell(
            "SPELL ATTACK BONUS",
            "attack",
            "Spell attack bonus",
            known(signed(i64::from(k.attack))),
        ),
        cell(
            if k.prepares { "PREPARED" } else { "SPELLS" },
            "prepared",
            "Spells prepared",
            prepared,
        ),
    ]
}

/// Field names of one slot tracker.
struct SlotNames<'a> {
    total: &'a dyn Fn(usize) -> String,
    used: &'a dyn Fn(usize, i32) -> String,
}

/// Ticks per row a level cell `cw` wide holds beside nothing (under its top line).
fn per_row(cw: f32) -> i32 {
    (((cw - 2.0) / BOX_STEP) as i32).max(1)
}

/// The nine slot levels in one row: each cell is as wide as its ticks need (unused levels are
/// faint); when the row is too narrow, the cells share it evenly and the ticks wrap. Returns
/// the height.
fn slot_row(c: &mut Canvas, (x, y, w): (f32, f32, f32), slots: [i32; 9], names: &SlotNames) -> f32 {
    let k = c.k;
    let gap = 2.0;
    let avail = w - 8.0 * gap;
    let need: Vec<f32> = slots
        .iter()
        .map(|&s| LEVEL_ROOM.max(s.max(1) as f32 * BOX_STEP + 2.0))
        .collect();
    let sum: f32 = need.iter().sum();
    let widths: Vec<f32> = if sum <= avail {
        need.iter().map(|n| n * avail / sum).collect()
    } else {
        vec![avail / 9.0; 9]
    };
    let rows = slots
        .iter()
        .zip(&widths)
        .map(|(&s, &cw)| (s.max(1) + per_row(cw) - 1) / per_row(cw))
        .max()
        .unwrap_or(1);
    let h = LEVEL_LINE * k + rows as f32 * BOX_STEP + 2.0;
    let mut left = x;
    for (i, (&total, &cw)) in slots.iter().zip(&widths).enumerate() {
        let level = i + 1;
        let total = total.max(0);
        let active = total > 0;
        c.card((left, y, cw, h), 2.5, None);
        let col = if active { c.pal.ink } else { c.pal.rule };
        let lt = Txt::new(7.0 * k, Style::SerifBold, col);
        c.put(left + 2.5, y + 7.0 * k, &lt, &level.to_string());
        let tcol = if active { c.pal.ink2 } else { c.pal.rule };
        let tt = Txt::new(6.0 * k, Style::SansBold, tcol).align(Align::End);
        c.text_field(
            &(names.total)(level),
            &format!("Level {level} slots"),
            (left + cw - 10.0, y + 0.8, 9.0, 7.6 * k),
            y + 6.8 * k,
            &total.to_string(),
            &tt,
        );
        let n = per_row(cw);
        for t in 1..=total {
            let (bc, br) = ((t - 1) % n, (t - 1) / n);
            let in_row = (total - br * n).min(n);
            let start = left + (cw - (in_row as f32 * BOX_STEP - (BOX_STEP - BOX))) / 2.0;
            let by = y + LEVEL_LINE * k + br as f32 * BOX_STEP;
            c.check(
                &(names.used)(level, t),
                "Slot expended",
                (start + bc as f32 * BOX_STEP, by, BOX),
                Shape::Circle,
                Mark::Fill,
                false,
                true,
            );
        }
        left += cw + gap;
    }
    h.max(LEVEL_LINE * k + TICK_ROW)
}

/// Every caster's strip with its slots (pooled slots after the casters; a caster without slots
/// of its own has no slot row), then pact magic.
/// Returns the height.
pub(crate) fn slots(c: &mut Canvas, d: &SheetData, (x, y, w): (f32, f32, f32), sfx: &str) -> f32 {
    let mut top = c.heading(x, y, w, "Spellcasting", Some("tick slots when expended"));
    for (i, k) in d.spellcasting.casters.iter().enumerate() {
        let n = i + 1;
        top += strip(c, (x, top, w), &caster_cells(n, k, sfx)) + PART_GAP;
        // A caster with no slots of its own (a species or feat's spells) has nothing to tick.
        if k.has_slot_tracker() && k.slots.iter().any(|&s| s > 0) {
            let total = |level| format!("{}{sfx}", id::spell_slot_total(n, level));
            let used = |level, t| format!("{}{sfx}", id::spell_slot_used(n, level, t));
            let names = SlotNames {
                total: &total,
                used: &used,
            };
            top += slot_row(c, (x, top, w), k.slots, &names) + PART_GAP;
        }
        if let Some(pact) = k.pact {
            top += crate::layout::page_spells::spells_slots::pact(c, (x, top, w), n, pact, sfx);
        }
    }
    if let Some(pool) = d.spellcasting.pooled {
        top += pooled_line(c, (x, top, w), pool.caster_level, sfx);
        let total = |level| format!("{}{sfx}", id::pool_slot_total(level));
        let used = |level, t| format!("{}{sfx}", id::pool_slot_used(level, t));
        let names = SlotNames {
            total: &total,
            used: &used,
        };
        top += slot_row(c, (x, top, w), pool.slots, &names) + PART_GAP;
    }
    top - y
}

/// The caption of the pooled slots: what they are and the combined caster level.
fn pooled_line(c: &mut Canvas, (x, y, w): (f32, f32, f32), level: u32, sfx: &str) -> f32 {
    let k = c.k;
    let size = LABEL_SIZE * k;
    let base = y + 6.4 * k;
    let field_w = 16.0;
    let level_label = fit_label("CASTER LEVEL", size, w / 2.0);
    let lw = c.label(x + w - field_w - 2.0, base, Align::End, &level_label);
    let room = w - field_w - lw - 8.0;
    let caption = fit_label("SPELL SLOTS, ALL CLASSES", size, room);
    c.label(x, base, Align::Start, &caption);
    let t = Txt::new(7.0 * k, Style::SansBold, c.pal.ink).align(Align::Center);
    c.text_field(
        &format!("{}{sfx}", id::POOL_LEVEL),
        "Combined caster level",
        (x + w - field_w, y, field_w, 8.6 * k),
        base,
        &level.to_string(),
        &t,
    );
    8.6 * k + 1.0
}

/// Coins, carried weight and capacity in one strip under the coins heading; returns the height.
pub(crate) fn coins(cx: &mut Cx, (x, y, w): (f32, f32, f32)) -> f32 {
    let top = cx.c.heading(x, y, w, "Coins & carrying", None);
    let g = &cx.d.gear;
    let over = g.capacity > 0.0 && g.weight > g.capacity;
    let carried = format!("{} lb", trim_num(g.weight));
    let mut cells: Vec<Cell> = ["CP", "SP", "EP", "GP", "PP"]
        .iter()
        .enumerate()
        .map(|(i, label)| Cell {
            caption: label,
            id: cx.ids.make(id::COINS[i], cx.ordinal),
            tip: label,
            value: group_digits(&g.coins[i].to_string()),
        })
        .collect();
    cells.push(Cell {
        caption: "CARRIED",
        id: cx.ids.make(id::CARRY_WEIGHT, cx.ordinal),
        tip: "Weight carried",
        value: if over {
            format!("{carried} \u{b7} over")
        } else {
            carried
        },
    });
    cells.push(Cell {
        caption: "CAPACITY",
        id: cx.ids.make(id::CARRY_CAPACITY, cx.ordinal),
        tip: "Carrying capacity",
        value: format!("{} lb", trim_num(g.capacity)),
    });
    let h = strip(cx.c, (x, top, w), &cells);
    top + h + 2.0 - y
}
