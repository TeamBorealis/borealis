//! The equipment summary with coins (an equipment block's preview of the gear: carried
//! weight, coins and the first inventory lines). Its coins and lines are fields of their own
//! (`summary.coin.*`, `summary.equip.N.*`): fillable in a fillable PDF, flattened otherwise.

use super::grid::{Align, Canvas, Txt, FIELD_PAD};
use super::page_features::features_flow::{group_digits, trim_num, PITCH};
use crate::fonts::Style;
use crate::model_ids as id;
use crate::model_types::SheetData;

/// Heading height (as `Canvas::heading`).
const HEAD_H: f32 = 17.5;
/// Coin labels and boxes.
const COIN_H: f32 = 25.0;
/// Column labels above the equipment lines.
const COLHEAD_H: f32 = 8.0;
/// Width of the quantity column of the equipment lines.
const QTY_W: f32 = 18.0;
/// Aurora's character page lists the first 15 inventory rows.
const MAX_ROWS: usize = id::SUMMARY_ROWS;

/// Rows of the summary equipment list that fit `h` points below its head at scale `k`, with
/// lines every `pitch` (at most Aurora's 15).
pub(crate) fn summary_rows(h: f32, k: f32, pitch: f32) -> usize {
    let rows = ((h - (HEAD_H + COIN_H + COLHEAD_H) * k) / pitch)
        .floor()
        .max(0.0);
    (rows as usize).min(MAX_ROWS)
}

/// The equipment summary (Aurora's character-page list): heading, coin boxes and `rows` lines
/// every `pitch` from `top`. When items are left over, the last line says `more(hidden)`.
pub(crate) fn summary_equipment(
    c: &mut Canvas,
    d: &SheetData,
    (x, top, w): (f32, f32, f32),
    (rows, pitch): (usize, f32),
    more: &dyn Fn(usize) -> String,
) {
    let k = c.k;
    let g = &d.gear;
    let hint = format!("{} lb carried", trim_num(g.weight));
    let top = c.heading(x, top, w, "Equipment", Some(&hint));
    coins(c, d, (x, top, w));
    let head = top + COIN_H * k;
    let mut row_top = head + COLHEAD_H * k;
    let shown = if g.items.len() > rows {
        rows.saturating_sub(1)
    } else {
        g.items.len()
    };
    let hidden = g.items.len() - shown;
    // The summary is a table (design §8: Table > TR > TH/TD) of the lines it prints.
    c.open_table();
    c.header_row(|c| {
        c.label(x + QTY_W - 3.0, head + 6.0 * k, Align::End, "QTY");
        c.label(x + QTY_W, head + 6.0 * k, Align::Start, "ITEM");
    });
    c.hline(x, x + w, row_top, c.pal.ink, 0.9);
    for (i, item) in g.items.iter().take(shown).enumerate() {
        let value = (item.quantity.to_string(), item.name.as_str());
        line(c, i + 1, (x, row_top, w), (&value.0, value.1));
        row_top += pitch;
        c.hline(x, x + w, row_top, c.pal.rule, 0.5);
    }
    if hidden == 0 || rows <= shown {
        // Blank lines are write-in fields too (widgets in a fillable PDF), as Aurora's 15 rows.
        for row in shown..rows {
            line(c, row + 1, (x, row_top, w), ("", ""));
            row_top += pitch;
            c.hline(x, x + w, row_top, c.pal.rule, 0.5);
        }
        c.close_table();
        return;
    }
    c.close_table();
    // The last line points at the full list (`shown` is `rows - 1` here).
    let note = Txt::new(c.s(6.4), Style::SansItalic, c.pal.ink2)
        .align(Align::End)
        .within(w);
    c.put(x + w, row_top + pitch - 3.4 * k, &note, &more(hidden));
    c.hline(x, x + w, row_top + pitch, c.pal.rule, 0.5);
}

/// The five coin boxes under the Equipment heading (`top` is the y below it).
fn coins(c: &mut Canvas, d: &SheetData, (x, top, w): (f32, f32, f32)) {
    let k = c.k;
    let gap = 3.0;
    let cw = (w - 4.0 * gap) / 5.0;
    let value = Txt::new(c.s(8.6), Style::SansBold, c.pal.ink).align(Align::Center);
    for (i, label) in ["CP", "SP", "EP", "GP", "PP"].iter().enumerate() {
        let bx = x + i as f32 * (cw + gap);
        c.label(bx + cw / 2.0, top + 5.0 * k, Align::Center, label);
        let r = (bx, top + 7.5 * k, cw, 14.0 * k);
        c.card(r, 2.5, None);
        c.text_field(
            id::SUMMARY_COINS[i],
            label,
            r,
            top + 17.6 * k,
            &group_digits(&d.gear.coins[i].to_string()),
            &value,
        );
    }
}

/// Summary line `n` (a `TR`): quantity and item name fields in the row at `y`.
fn line(c: &mut Canvas, n: usize, (x, y, w): (f32, f32, f32), (qty, name): (&str, &str)) {
    let pitch = PITCH * c.k;
    let base = y + pitch - 3.4 * c.k;
    let t = Txt::new(c.s(7.2), Style::Sans, c.pal.ink);
    c.group("TR", |c| {
        c.text_field(
            &id::summary_equip(n, "qty"),
            "Quantity",
            (x, y, QTY_W - 3.0 + FIELD_PAD, pitch),
            base,
            qty,
            &t.align(Align::End),
        );
        c.text_field(
            &id::summary_equip(n, "name"),
            "Item name",
            (x + QTY_W - FIELD_PAD, y, w - QTY_W, pitch),
            base,
            name,
            &t,
        );
    });
}
