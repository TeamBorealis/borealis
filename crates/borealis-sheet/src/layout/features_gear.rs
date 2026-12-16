//! Gear blocks: attunement slots, coins, carrying, and the first-page equipment layout.

use super::features_flow::{group_digits, trim_num, Cx};
use crate::fonts::Style;
use crate::layout::grid::{Align, Txt};
use crate::model_ids as id;
use crate::pdf_form::{Mark, Shape};

const ATTUNE_ROW_H: f32 = 17.0;
const COIN_BOX_H: f32 = 18.0;
const CARRY_ROW_H: f32 = 15.0;
const SECTION_GAP: f32 = 6.0;

/// Attunement slots; returns the y below.
pub(crate) fn attunement(cx: &mut Cx, (x, y, w): (f32, f32, f32)) -> f32 {
    let k = cx.c.k;
    let slots = cx.d.gear.attunement_limit;
    if slots == 0 {
        return y;
    }
    let hint = format!("{} / {}", cx.d.gear.attuned.len(), slots);
    let mut top = cx.c.heading(x, y, w, "Magic item attunement", Some(&hint));
    let t = Txt::new(8.0 * k, Style::Sans, cx.c.pal.ink);
    for n in 1..=slots as usize {
        let cid = cx.ids.make(&id::attune(n), cx.ordinal);
        cx.c.check(
            &cid,
            "Attuned",
            (x + 1.0, top + 2.0, 11.0 * k),
            Shape::Diamond,
            Mark::Fill,
            false,
            true,
        );
        let nid = cx.ids.make(&id::attune_name(n), cx.ordinal);
        let name = cx.d.gear.attuned.get(n - 1).cloned().unwrap_or_default();
        cx.c.tinted_field(
            &nid,
            "Attuned item",
            (x + 18.0, top + 1.5, w - 18.0, 13.0 * k),
            top + 10.8 * k,
            &name,
            &t,
        );
        top += ATTUNE_ROW_H * k;
    }
    top + SECTION_GAP * k
}

/// Coins CP SP EP GP PP; returns the y below.
pub(crate) fn coins(cx: &mut Cx, (x, y, w): (f32, f32, f32)) -> f32 {
    let k = cx.c.k;
    let top = cx.c.heading(x, y, w, "Coins", None);
    let gap = 5.0;
    let cw = (w - 4.0 * gap) / 5.0;
    let t = Txt::new(11.0 * k, Style::SansBold, cx.c.pal.ink).align(Align::Center);
    for (i, label) in ["CP", "SP", "EP", "GP", "PP"].iter().enumerate() {
        let bx = x + i as f32 * (cw + gap);
        cx.c.label(bx + cw / 2.0, top + 5.0 * k, Align::Center, label);
        let fid = cx.ids.make(id::COINS[i], cx.ordinal);
        cx.c.tinted_field(
            &fid,
            label,
            (bx, top + 8.0 * k, cw, COIN_BOX_H * k),
            top + 8.0 * k + 13.4 * k,
            &group_digits(&cx.d.gear.coins[i].to_string()),
            &t.within(cw - 2.0),
        );
    }
    top + (8.0 + COIN_BOX_H + SECTION_GAP) * k
}

/// Carried weight and capacity; returns the y below.
pub(crate) fn carry(cx: &mut Cx, (x, y, w): (f32, f32, f32)) -> f32 {
    let k = cx.c.k;
    let mut top = cx.c.heading(x, y, w, "Carrying", None);
    let t = Txt::new(8.4 * k, Style::SansBold, cx.c.pal.ink);
    let g = &cx.d.gear;
    let over = g.capacity > 0.0 && g.weight > g.capacity;
    let carried = format!("{} lb", trim_num(g.weight));
    let rows = [
        (
            "CARRIED",
            id::CARRY_WEIGHT,
            if over {
                format!("{carried} \u{b7} over")
            } else {
                carried
            },
        ),
        (
            "CAPACITY",
            id::CARRY_CAPACITY,
            format!("{} lb", trim_num(g.capacity)),
        ),
    ];
    for (label, fid, value) in rows {
        cx.c.label(x + 1.0, top + 9.6 * k, Align::Start, label);
        let fid = cx.ids.make(fid, cx.ordinal);
        cx.c.tinted_field(
            &fid,
            label,
            (x + 64.0, top + 1.0, 78.0, 12.5 * k),
            top + 10.0 * k,
            &value,
            &t,
        );
        top += CARRY_ROW_H * k;
    }
    top + SECTION_GAP * k
}
