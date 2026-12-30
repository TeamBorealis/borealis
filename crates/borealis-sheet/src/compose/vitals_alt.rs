//! Vitals in the arrangements today's sheet does not have: stacked (a narrow column) and Classic
//! (armour class, initiative and speed boxes, the hit point boxes, hit dice and death saves).
//! Both print the vitals' values under today's field names.

use super::classic::{caption, rounded, value_box, CAPTION_H};
use super::labels::fit_label;
use crate::fonts::{text_width, Style};
use crate::layout::grid::{fit_size, tracked_width, Align, Canvas, Txt, LABEL_SIZE, LEGIBLE_MIN};
use crate::model_ids as id;
use crate::model_types::{Edition, SheetData};
use crate::pdf_draw::signed;
use crate::pdf_form::{Mark, Shape};
use crate::sheet_layout::LABEL_FLOOR_PT;

const DICE_PER_ROW: u32 = 8;
const DIE_STEP: f32 = 7.6;
const DIE_ROW: f32 = 9.4;
const GAP: f32 = 6.0;
const CARD_R: f32 = 5.0;

/// A caps label shortened to `w`, from `x`.
fn label(c: &mut Canvas, (x, base, w): (f32, f32, f32), text: &str) {
    let t = fit_label(text, LABEL_SIZE * c.k, w);
    c.label(x, base, Align::Start, &t);
}

/// Rows the spent-dice boxes take in a box `w` wide.
fn per_row(w: f32) -> u32 {
    (((w - DIE_X) / DIE_STEP) as u32).clamp(1, DICE_PER_ROW)
}

/// Where the spent-dice boxes start after the die label.
const DIE_X: f32 = 26.0;

fn dice_rows(d: &SheetData, w: f32) -> u32 {
    let n = per_row(w);
    d.combat.hit_dice.iter().map(|h| h.count.div_ceil(n)).sum()
}

/// Hit dice: the total, then per die size a label and spent boxes; returns the height used.
fn hit_dice(c: &mut Canvas, (x, y, w): (f32, f32, f32), d: &SheetData) -> f32 {
    let total: String = d
        .combat
        .hit_dice
        .iter()
        .map(|h| format!("{}d{}", h.count, h.die))
        .collect::<Vec<_>>()
        .join(" + ");
    let tt = Txt::new(c.s(6.2), Style::SansBold, c.pal.ink).align(Align::End);
    let (lw, tx, tw) = total_room(c, &total, tt.size, w);
    label(c, (x, y + 7.0, lw), "HIT DICE");
    let size = fit_size(tt.style, &total, tt.size, LABEL_FLOOR_PT, tw - 2.0 - 0.05);
    c.text_field(
        id::HD_TOTAL,
        "Hit dice",
        (x + tx, y + 0.5, tw, 8.5),
        y + 7.0,
        &total,
        &tt.sized(size),
    );
    let n = per_row(w);
    let mut ry = y + 11.0;
    for hd in &d.combat.hit_dice {
        let lt = Txt::new(c.s(6.2), Style::SansBold, c.pal.ink2);
        c.text_field(
            &id::hd_total(hd.die),
            "Hit dice of this size",
            (x, ry, DIE_X - 2.0, 8.0),
            ry + 6.2,
            &format!("d{} \u{d7}{}", hd.die, hd.count),
            &lt,
        );
        for k in 0..hd.count {
            let (col, row) = (k % n, k / n);
            c.check(
                &id::hd_spent(hd.die, k + 1),
                "Hit die spent",
                (
                    x + DIE_X + col as f32 * DIE_STEP,
                    ry + row as f32 * DIE_ROW + 0.5,
                    6.2,
                ),
                Shape::Square,
                Mark::Cross,
                false,
                true,
            );
        }
        ry += hd.count.div_ceil(n) as f32 * DIE_ROW + 1.0;
    }
    ry - y
}

/// Room for the hit dice label and total in a row `w` wide: the label's width, then the total
/// field's start and width. The total keeps today's place while it fits there at the legible
/// size; otherwise the label shortens ("HD") when that is what lets the total fit whole.
fn total_room(c: &Canvas, total: &str, size: f32, w: f32) -> (f32, f32, f32) {
    // As the field sets it: shrunk to `min` (a hair inside `room` with `slack`), not cut.
    let fits = |room: f32, min: f32, slack: f32| {
        let s = fit_size(Style::SansBold, total, size, min, room - slack);
        text_width(Style::SansBold, total, s) <= room
    };
    if fits(w * 0.55 - 2.0, LEGIBLE_MIN, 0.0) {
        return (w * 0.5, w * 0.45, w * 0.55);
    }
    let caps = LABEL_SIZE * c.k;
    let full = tracked_width(Style::SansBold, "HIT DICE", caps);
    let short = tracked_width(Style::SansBold, "HD", caps);
    let label_w = if fits(w - full - 5.0, LABEL_FLOOR_PT, 0.05) {
        full
    } else {
        short
    };
    (label_w, label_w + 3.0, w - label_w - 3.0)
}

/// Death saves: successes and failures, three circles each; returns the height used.
fn death_saves(c: &mut Canvas, (x, y, w): (f32, f32, f32), with_label: bool) -> f32 {
    let mut top = y;
    if with_label {
        label(c, (x, y + 7.0, w), "DEATH SAVES");
        top += 10.0;
    }
    let lt = Txt::new(c.s(6.2), Style::Sans, c.pal.ink2);
    let step = 9.0;
    let marks_w = 2.0 * step + 7.0;
    let lw = (w - marks_w - 3.0).max(6.0);
    // Shrink to the text floor, then both rows take their short forms; never cut (spec §7
    // rule 11).
    let use_short = ["Successes", "Failures"].iter().any(|full| {
        let size = fit_size(lt.style, full, lt.size, LABEL_FLOOR_PT, lw);
        text_width(lt.style, full, size) > lw
    });
    for (row, (full, short, ok)) in [("Successes", "Succ.", true), ("Failures", "Fail.", false)]
        .into_iter()
        .enumerate()
    {
        let by = top + row as f32 * 9.4;
        let text = if use_short { short } else { full };
        let size = fit_size(lt.style, text, lt.size, LABEL_FLOOR_PT, lw);
        c.put(x, by + 6.0, &lt.sized(size).within(lw), text);
        for n in 1..=3u32 {
            let fid = if ok {
                id::death_success(n)
            } else {
                id::death_failure(n)
            };
            c.check(
                &fid,
                full,
                (x + w - marks_w + (n - 1) as f32 * step, by, 7.0),
                Shape::Circle,
                Mark::Fill,
                false,
                true,
            );
        }
    }
    top + 2.0 * 9.4 - y
}

/// The armour class box with its note (and the 2024 shield tick); returns the height.
fn armor_class(c: &mut Canvas, (x, y, w, h): (f32, f32, f32, f32), d: &SheetData) {
    c.card((x, y, w, h), CARD_R, None);
    let l = fit_label("ARMOR CLASS", LABEL_SIZE * c.k, w - 4.0);
    c.label(x + w / 2.0, y + 9.0, Align::Center, &l);
    let at = Txt::new(c.s(20.0), Style::SerifBold, c.pal.ink).align(Align::Center);
    c.text_field(
        id::AC,
        "Armor class",
        (x + 4.0, y + 11.0, w - 8.0, 22.0),
        y + 28.0,
        &d.combat.armor_class.to_string(),
        &at,
    );
    let nt = Txt::new(c.s(5.6), Style::Sans, c.pal.ink2).align(Align::Center);
    let lines = if h > 50.0 { 2 } else { 1 };
    c.multiline_field(
        id::AC_NOTE,
        "Armor class note",
        (x + 3.0, y + 32.0, w - 6.0),
        &d.combat.ac_note,
        &nt,
        lines,
    );
    if d.edition == Edition::Dnd2024 {
        let ty = y + h - 11.0;
        c.check(
            id::AC_SHIELD,
            "Shield equipped",
            (x + 5.0, ty, 7.0),
            Shape::Square,
            Mark::Tick,
            d.combat.shield_equipped,
            true,
        );
        c.put(
            x + 15.0,
            ty + 6.0,
            &Txt::new(c.s(6.0), Style::Sans, c.pal.ink2),
            "shield",
        );
    }
}

/// A write-in box under a caps label; returns the height used.
fn write_in(
    c: &mut Canvas,
    (x, y, w, h): (f32, f32, f32, f32),
    (fid, tip): (&str, &str),
    text: &str,
) -> f32 {
    label(c, (x, y + 6.0, w), text);
    c.write_box(fid, tip, (x, y + 8.5, w, h - 8.5), 12.0);
    h
}

/// Vitals stacked in a narrow column: armour class beside the hit point maximum, current and
/// temporary hit points, hit dice, death saves; returns the height.
pub(crate) fn stacked(c: &mut Canvas, (x, y, w): (f32, f32, f32), d: &SheetData) -> f32 {
    let top_h = if d.edition == Edition::Dnd2024 {
        58.0
    } else {
        50.0
    };
    let aw = (w * 0.38).clamp(40.0, 64.0);
    armor_class(c, (x, y, aw, top_h), d);
    let hx = x + aw + GAP;
    let hw = w - aw - GAP;
    c.card((hx, y, hw, top_h), CARD_R, None);
    label(c, (hx + 6.0, y + 9.0, hw - 12.0), "HP MAX");
    let ht = Txt::new(c.s(20.0), Style::SerifBold, c.pal.ink);
    c.text_field(
        id::HP_MAX,
        "Hit points, maximum",
        (hx + 5.0, y + 12.0, hw - 10.0, 24.0),
        y + 31.0,
        &d.combat.hp_max.to_string(),
        &ht,
    );
    let mut top = y + top_h + GAP;
    let bw = (w - GAP) / 2.0;
    write_in(
        c,
        (x, top, bw, 34.0),
        (id::HP_CURRENT, "Hit points, current"),
        "CURRENT",
    );
    write_in(
        c,
        (x + bw + GAP, top, bw, 34.0),
        (id::HP_TEMP, "Hit points, temporary"),
        "TEMPORARY",
    );
    top += 34.0 + GAP;
    let hd_h =
        15.0 + dice_rows(d, w - 12.0) as f32 * DIE_ROW + d.combat.hit_dice.len() as f32 + 4.0;
    c.card((x, top, w, hd_h), CARD_R, None);
    hit_dice(c, (x + 6.0, top + 3.0, w - 12.0), d);
    top += hd_h + GAP;
    let ds_h = 34.0;
    c.card((x, top, w, ds_h), CARD_R, None);
    death_saves(c, (x + 6.0, top + 3.0, w - 12.0), true);
    top + ds_h - y
}

/// The Classic vitals: armour class, initiative and speed boxes; the hit point maximum on a
/// rule over room for current hit points; temporary hit points; hit dice and death saves side
/// by side. The hit point box takes the room left (`avail`); returns the height.
pub(crate) fn classic(
    c: &mut Canvas,
    (x, y, w): (f32, f32, f32),
    d: &SheetData,
    avail: f32,
) -> f32 {
    let row_h = c.s(30.0);
    let cw = (w - 2.0 * 4.0) / 3.0;
    let walk = d.combat.speeds.first().map_or(0, |s| s.1);
    let cells = [
        (
            id::AC,
            "Armor class",
            d.combat.armor_class.to_string(),
            "Armor class",
        ),
        (
            id::INITIATIVE,
            "Initiative",
            signed(i64::from(d.combat.initiative)),
            "Initiative",
        ),
        (id::SPEED, "Speed", format!("{walk} ft"), "Speed"),
    ];
    for (i, (fid, tip, v, l)) in cells.iter().enumerate() {
        value_box(
            c,
            (x + i as f32 * (cw + 4.0), y, cw, row_h),
            (fid, tip, v),
            l,
        );
    }
    let mut top = y + row_h + GAP;
    let temp_h = c.s(28.0);
    let dice_h = dice_box_h(d, (w - GAP) / 2.0).max(c.s(40.0));
    let fixed = row_h + temp_h + dice_h + 3.0 * GAP;
    let hp_h = (avail - fixed).clamp(c.s(44.0), c.s(110.0));
    rounded(c, (x, top, w, hp_h));
    let pad = 5.0;
    let lt = fit_label("HIT POINT MAXIMUM", LABEL_SIZE * c.k, w * 0.62);
    c.label(x + pad, top + c.s(10.0), Align::Start, &lt);
    let mt = Txt::new(c.s(9.0), Style::SerifBold, c.pal.ink).align(Align::End);
    c.text_field(
        id::HP_MAX,
        "Hit points, maximum",
        (x + w * 0.64, top + 2.5, w * 0.36 - pad, c.s(11.0)),
        top + c.s(10.5),
        &d.combat.hp_max.to_string(),
        &mt,
    );
    c.hline(x + pad, x + w - pad, top + c.s(13.5), c.pal.rule, 0.6);
    let room = (
        x + pad,
        top + c.s(16.0),
        w - 2.0 * pad,
        hp_h - c.s(16.0) - CAPTION_H - 3.0,
    );
    c.write_box(id::HP_CURRENT, "Hit points, current", room, 14.0);
    caption(
        c,
        (x + w / 2.0, top + hp_h - 2.5, w - 4.0),
        "Current hit points",
    );
    top += hp_h + GAP;
    rounded(c, (x, top, w, temp_h));
    c.write_box(
        id::HP_TEMP,
        "Hit points, temporary",
        (x + pad, top + 3.0, w - 2.0 * pad, temp_h - CAPTION_H - 4.0),
        12.0,
    );
    caption(
        c,
        (x + w / 2.0, top + temp_h - 2.5, w - 4.0),
        "Temporary hit points",
    );
    top += temp_h + GAP;
    let bw = (w - GAP) / 2.0;
    rounded(c, (x, top, bw, dice_h));
    hit_dice(c, (x + 4.0, top + 3.0, bw - 8.0), d);
    caption(c, (x + bw / 2.0, top + dice_h - 2.5, bw - 4.0), "Hit dice");
    let sx = x + bw + GAP;
    rounded(c, (sx, top, bw, dice_h));
    death_saves(c, (sx + 4.0, top + 4.0, bw - 8.0), false);
    caption(
        c,
        (sx + bw / 2.0, top + dice_h - 2.5, bw - 4.0),
        "Death saves",
    );
    top + dice_h - y
}

/// Height of the Classic hit dice box `w` wide.
fn dice_box_h(d: &SheetData, w: f32) -> f32 {
    11.0 + dice_rows(d, w - 8.0) as f32 * DIE_ROW
        + d.combat.hit_dice.len() as f32
        + 3.0
        + CAPTION_H
        + 3.0
}
