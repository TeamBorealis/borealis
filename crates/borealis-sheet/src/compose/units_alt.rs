//! The arrangements today's sheet does not have (spec §6): combat stats in a 3 x 2 grid,
//! conditions in a column, attunement in a row, coins in a column and spell slots in a 3 x 3
//! grid. They print the same values under the same field names as the arrangements they stand
//! in for.

use super::labels::fit_label;
use crate::fonts::Style;
use crate::layout::grid::{wrap_lines, Align, Canvas, Txt, LABEL_SIZE};
use crate::layout::page_features::features_flow::{group_digits, Cx};
use crate::model_ids as id;
use crate::model_types::{CasterData, Edition, SheetData};
use crate::pdf_draw::signed;
use crate::pdf_form::{Mark, Shape};

/// Height of one combat stat cell.
const STAT_H: f32 = 30.0;
const STAT_GAP: f32 = 4.0;
/// Row height of the conditions column and the attunement slots.
const ROW_H: f32 = 11.4;
/// Height of a coin box (column arrangement) and its gap.
const COIN_H: f32 = 15.0;
const COIN_GAP: f32 = 3.0;
/// Width of the coin label column.
const COIN_LABEL_W: f32 = 18.0;
/// Height of one slot cell of the 3 x 3 grid.
const SLOT_CELL_H: f32 = 26.0;
const SLOT_GAP: f32 = 4.0;
const BOX: f32 = 6.4;
const BOX_STEP: f32 = 8.4;

/// One combat stat: label, field, value, tooltip and a sub line.
struct Stat {
    label: &'static str,
    id: &'static str,
    value: String,
    tip: &'static str,
    sub: Option<String>,
}

/// The stats of the stat strip, in its order (2024: proficiency first; passive Perception and
/// heroic inspiration follow as their own cells).
fn stats(d: &SheetData) -> Vec<Stat> {
    let mut out = Vec::new();
    if d.edition == Edition::Dnd2024 {
        out.push(Stat {
            label: "PROFICIENCY",
            id: id::PROF_BONUS,
            value: signed(i64::from(d.proficiency_bonus)),
            tip: "Proficiency bonus",
            sub: None,
        });
    }
    let walk = d.combat.speeds.first().map_or(0, |s| s.1);
    let others: Vec<String> = d
        .combat
        .speeds
        .iter()
        .skip(1)
        .map(|(k, v)| format!("{} {v}", k.to_lowercase()))
        .collect();
    out.push(Stat {
        label: "INITIATIVE",
        id: id::INITIATIVE,
        value: signed(i64::from(d.combat.initiative)),
        tip: "Initiative",
        sub: d
            .combat
            .initiative_advantage
            .then(|| "advantage".to_string()),
    });
    out.push(Stat {
        label: "SPEED",
        id: id::SPEED,
        value: format!("{walk} ft"),
        tip: "Speed",
        sub: (!others.is_empty()).then(|| others.join(" \u{b7} ")),
    });
    out.push(Stat {
        label: "SIZE",
        id: id::CHAR_SIZE,
        value: d.identity.size.clone().unwrap_or_default(),
        tip: "Size",
        sub: None,
    });
    if d.edition == Edition::Dnd2024 {
        let p = d.passives.iter().find(|p| p.key == "perception");
        out.push(Stat {
            label: "PASSIVE PERC.",
            id: "passive.perception",
            value: p.map_or(String::new(), |p| p.value.to_string()),
            tip: "Passive Perception",
            sub: None,
        });
    }
    out
}

/// A stat cell: card, label and big value (`None` value: the heroic inspiration diamond).
fn stat_cell(c: &mut Canvas, (x, y, w): (f32, f32, f32), s: Option<&Stat>, d: &SheetData) {
    let h = c.s(STAT_H);
    c.card((x, y, w, h), 4.0, None);
    let size = LABEL_SIZE * c.k;
    let Some(s) = s else {
        let label = fit_label("HEROIC INSP.", size, w - 4.0);
        c.label(x + w / 2.0, y + c.s(8.5), Align::Center, &label);
        let b = c.s(13.0);
        c.check(
            id::HEROIC_INSPIRATION,
            "Heroic Inspiration",
            (x + w / 2.0 - b / 2.0, y + c.s(11.5), b),
            Shape::Diamond,
            Mark::Fill,
            d.play.inspiration,
            true,
        );
        return;
    };
    let label = fit_label(s.label, size, w - 4.0);
    c.label(x + w / 2.0, y + c.s(8.5), Align::Center, &label);
    let big = if s.id == id::CHAR_SIZE { 11.0 } else { 14.0 };
    let t = Txt::new(c.s(big), Style::SerifBold, c.pal.ink).align(Align::Center);
    let base = y + c.s(if s.sub.is_some() { 20.4 } else { 23.5 });
    c.text_field(
        s.id,
        s.tip,
        (x + 3.0, y + c.s(10.5), w - 6.0, c.s(14.0)),
        base,
        &s.value,
        &t,
    );
    if let Some(sub) = &s.sub {
        let st = Txt::new(c.s(5.2), Style::Sans, c.pal.ink2)
            .align(Align::Center)
            .within(w - 6.0);
        c.put(x + w / 2.0, y + c.s(27.2), &st, sub);
    }
}

/// Combat stats in rows of three; returns the height.
pub(crate) fn stats_grid(c: &mut Canvas, (x, y, w): (f32, f32, f32), d: &SheetData) -> f32 {
    let list = stats(d);
    let mut cells: Vec<Option<&Stat>> = list.iter().map(Some).collect();
    if d.edition == Edition::Dnd2024 {
        cells.push(None);
    }
    let cols = 3;
    let cw = (w - STAT_GAP * (cols - 1) as f32) / cols as f32;
    let rows = cells.len().div_ceil(cols);
    let pitch = c.s(STAT_H) + STAT_GAP;
    for (i, s) in cells.into_iter().enumerate() {
        let (col, row) = (i % cols, i / cols);
        let at = (x + col as f32 * (cw + STAT_GAP), y + row as f32 * pitch, cw);
        stat_cell(c, at, s, d);
    }
    rows as f32 * pitch - STAT_GAP
}

/// Conditions one per row, then the exhaustion track and its rule; returns the height.
pub(crate) fn conditions_column(c: &mut Canvas, (x, y, w): (f32, f32, f32), d: &SheetData) -> f32 {
    let mut top = c.heading(x, y, w, "Conditions", Some("tick while active"));
    let t = Txt::new(c.s(7.2), Style::Sans, c.pal.ink).within((w - 12.0).max(10.0));
    let rh = c.s(ROW_H);
    c.open_group("L");
    for name in d.play.conditions {
        c.group("LI", |c| {
            c.check(
                &id::cond(name),
                name,
                (x, top + 0.3, 7.0),
                Shape::Square,
                Mark::Tick,
                false,
                true,
            );
            c.put(x + 10.0, top + 6.4, &t, name);
        });
        top += rh;
    }
    c.close_group();
    top += c.s(3.0);
    let label = fit_label("EXHAUSTION", LABEL_SIZE * c.k, w);
    c.label(x, top + 6.0, Align::Start, &label);
    top += c.s(9.0);
    let ex = d.play.exhaustion;
    let step = (w / ex.max_levels.max(1) as f32).min(11.0);
    for n in 1..=ex.max_levels {
        let bx = x + (n - 1) as f32 * step;
        c.check(
            &id::exh(n),
            "Exhaustion level",
            (bx, top, 8.0_f32.min(step - 1.0)),
            Shape::Square,
            Mark::Cross,
            n <= ex.level,
            true,
        );
    }
    top += c.s(11.0);
    let hint = if ex.linear {
        "each level: \u{2212}2 to d20 tests and \u{2212}5 ft speed; level 6 is death"
    } else {
        "1 disadvantage on checks, 2 speed halved, 3 disadvantage on attacks and saves, 4 HP max halved, 5 speed 0, 6 death"
    };
    let ht = Txt::new(c.s(5.6), Style::SansItalic, c.pal.ink2);
    let lead = c.s(6.8);
    let lines = wrap_lines(ht.style, ht.size, w, hint);
    for (i, line) in lines.iter().enumerate() {
        c.put(x, top + 4.4 + i as f32 * lead, &ht, line);
    }
    top + lines.len() as f32 * lead + c.s(4.0) - y
}

/// Attunement slots side by side; returns the height used.
pub(crate) fn attunement_row(cx: &mut Cx, (x, y, w): (f32, f32, f32)) -> f32 {
    let slots = cx.d.gear.attunement_limit as usize;
    if slots == 0 {
        return 0.0;
    }
    let k = cx.c.k;
    let hint = format!("{} / {}", cx.d.gear.attuned.len(), slots);
    let top = cx.c.heading(x, y, w, "Magic item attunement", Some(&hint));
    let gap = 6.0;
    let sw = (w - gap * (slots - 1) as f32) / slots as f32;
    let t = Txt::new(7.4 * k, Style::Sans, cx.c.pal.ink);
    let mark = 9.0 * k;
    for n in 1..=slots {
        let sx = x + (n - 1) as f32 * (sw + gap);
        let cid = cx.ids.make(&id::attune(n), cx.ordinal);
        cx.c.check(
            &cid,
            "Attuned",
            (sx, top + 2.0, mark),
            Shape::Diamond,
            Mark::Fill,
            false,
            true,
        );
        let nid = cx.ids.make(&id::attune_name(n), cx.ordinal);
        let name = cx.d.gear.attuned.get(n - 1).cloned().unwrap_or_default();
        let fx = sx + mark + 3.0;
        cx.c.tinted_field(
            &nid,
            "Attuned item",
            (fx, top + 1.0, (sw - mark - 3.0).max(8.0), 12.0 * k),
            top + 9.6 * k,
            &name,
            &t,
        );
    }
    top + 15.0 * k - y
}

/// Coins one under the other, then carried weight and capacity; returns the height used.
pub(crate) fn coins_column(cx: &mut Cx, (x, y, w): (f32, f32, f32)) -> f32 {
    let k = cx.c.k;
    let mut top = cx.c.heading(x, y, w, "Coins", None);
    let t = Txt::new(9.0 * k, Style::SansBold, cx.c.pal.ink).align(Align::End);
    let bh = COIN_H * k;
    for (i, label) in ["CP", "SP", "EP", "GP", "PP"].iter().enumerate() {
        cx.c.label(x + 1.0, top + bh * 0.68, Align::Start, label);
        let fid = cx.ids.make(id::COINS[i], cx.ordinal);
        let fw = (w - COIN_LABEL_W).max(10.0);
        cx.c.tinted_field(
            &fid,
            label,
            (x + COIN_LABEL_W, top, fw, bh),
            top + bh * 0.7,
            &group_digits(&cx.d.gear.coins[i].to_string()),
            &t.within(fw - 4.0),
        );
        top += bh + COIN_GAP;
    }
    top += 2.0;
    let g = &cx.d.gear;
    let rows = [
        (
            "CARRIED",
            id::CARRY_WEIGHT,
            format!(
                "{} lb",
                crate::layout::page_features::features_flow::trim_num(g.weight)
            ),
        ),
        (
            "CAPACITY",
            id::CARRY_CAPACITY,
            format!(
                "{} lb",
                crate::layout::page_features::features_flow::trim_num(g.capacity)
            ),
        ),
    ];
    let vt = Txt::new(7.4 * k, Style::SansBold, cx.c.pal.ink);
    for (label, fid, value) in rows {
        let size = LABEL_SIZE * k;
        let label = fit_label(label, size, w);
        cx.c.label(x + 1.0, top + 6.0 * k, Align::Start, &label);
        let fid = cx.ids.make(fid, cx.ordinal);
        cx.c.tinted_field(
            &fid,
            &label,
            (x, top + 8.0 * k, w, 11.0 * k),
            top + 16.4 * k,
            &value,
            &vt,
        );
        top += 22.0 * k;
    }
    top - y
}

/// A caster's slot tracker as a 3 x 3 grid of levels; returns the height.
pub(crate) fn slots_grid(
    c: &mut Canvas,
    (x, y, w): (f32, f32, f32),
    n: usize,
    k: &CasterData,
    sfx: &str,
) -> f32 {
    let top = c.heading(x, y, w, "Spell slots", Some("tick when expended"));
    let cw = (w - 2.0 * SLOT_GAP) / 3.0;
    let ch = c.s(SLOT_CELL_H);
    for level in 1..=9usize {
        let total = k.slots[level - 1].max(0);
        let (col, row) = ((level - 1) % 3, (level - 1) / 3);
        let cx = x + col as f32 * (cw + SLOT_GAP);
        let cy = top + row as f32 * (ch + SLOT_GAP);
        let active = total > 0;
        c.card((cx, cy, cw, ch), 3.0, None);
        let col = if active { c.pal.ink } else { c.pal.rule };
        let lt = Txt::new(c.s(8.0), Style::SerifBold, col);
        c.put(cx + 4.0, cy + c.s(10.0), &lt, &level.to_string());
        let tcol = if active { c.pal.ink2 } else { c.pal.rule };
        let tt = Txt::new(c.s(6.6), Style::SansBold, tcol).align(Align::End);
        c.text_field(
            &format!("{}{sfx}", id::spell_slot_total(n, level)),
            &format!("Level {level} slots"),
            (cx + cw - 22.0, cy + 2.0, 19.0, 9.5),
            cy + c.s(9.6),
            &total.to_string(),
            &tt,
        );
        let per_row = (((cw - 6.0) / BOX_STEP) as i32).max(1);
        for t in 1..=total {
            let (bc, br) = ((t - 1) % per_row, (t - 1) / per_row);
            let bx = cx + 4.0 + bc as f32 * BOX_STEP;
            let by = cy + c.s(14.0) + br as f32 * BOX_STEP;
            c.check(
                &format!("{}{sfx}", id::spell_slot_used(n, level, t)),
                "Slot expended",
                (bx, by, BOX),
                Shape::Circle,
                Mark::Fill,
                false,
                true,
            );
        }
    }
    top + 3.0 * ch + 2.0 * SLOT_GAP + c.s(4.0) - y
}

/// Width an appearance field wants; the grid takes as many columns as fit (two to four).
const APPEARANCE_CELL_W: f32 = 80.0;
const APPEARANCE_ROW_H: f32 = 24.0;

/// The appearance fields alone, in a grid under the heading (the page has its own portrait
/// block); returns the height.
pub(crate) fn appearance_fields(cx: &mut Cx, (x, y, w): (f32, f32, f32), y2014: bool) -> f32 {
    let k = cx.c.k;
    let top = cx.c.heading(x, y, w, "Appearance", None);
    let s = &cx.d.story;
    let mut cells: Vec<(&str, &str, String)> = vec![
        ("GENDER", "story.gender", s.gender.clone()),
        ("AGE", "story.age", s.age.clone()),
        ("HEIGHT", "story.height", s.height.clone()),
        ("WEIGHT", "story.weight", s.weight.clone()),
        ("EYES", "story.eyes", s.eyes.clone()),
        ("SKIN", "story.skin", s.skin.clone()),
        ("HAIR", "story.hair", s.hair.clone()),
    ];
    if y2014 {
        cells.push(("DEITY", id::CHAR_DEITY, cx.d.identity.deity.clone()));
    }
    let gap = 6.0;
    let cols = ((w / (APPEARANCE_CELL_W * k)) as usize).clamp(2, 4);
    let cw = (w - gap * (cols - 1) as f32) / cols as f32;
    let rh = APPEARANCE_ROW_H * k;
    let t = Txt::new(8.0 * k, Style::Sans, cx.c.pal.ink);
    for (i, (label, fid, value)) in cells.iter().enumerate() {
        let (col, row) = (i % cols, i / cols);
        let cxp = x + col as f32 * (cw + gap);
        let cyp = top + row as f32 * rh;
        let l = fit_label(label, LABEL_SIZE * k, cw);
        cx.c.label(cxp + 1.0, cyp + 5.0 * k, Align::Start, &l);
        let fid = cx.ids.make(fid, cx.ordinal);
        let r = (cxp, cyp + 7.0 * k, cw, 14.0 * k);
        cx.c.tinted_field(&fid, label, r, cyp + 17.6 * k, value, &t.within(cw - 6.0));
    }
    let rows = cells.len().div_ceil(cols);
    top + rows as f32 * rh - y
}
