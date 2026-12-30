//! Classic arrangements, continued (spec §6.1): the attack table with ruled notes, coins and the
//! item list, captioned personality boxes, the casting header and spells by level.

use super::classic::{
    caption, rounded, value_box, value_depth, value_field, value_fit, CAPTION_H, FIT_SLACK,
};
use super::labels::fit_label;
use crate::fonts::{text_width, Style};
use crate::layout::grid::{
    fit_size, wrap_lines, Align, Canvas, Txt, FIELD_PAD, LABEL_SIZE, LEGIBLE_MIN,
};
use crate::layout::page_features::features_flow::{group_digits, Cx};
use crate::layout::page_spells::spells_slots;
use crate::layout::page_spells::spells_table::markers;
use crate::model_ids as id;
use crate::model_types::{CasterData, SheetData, SpellRow};
use crate::pdf_draw::{signed, typographic_minus, Paint, Path};
use crate::pdf_form::{Mark, Shape};
use crate::sheet_layout::LABEL_FLOOR_PT;

/// Row height of the attack table and the item list.
const ATTACK_ROW: f32 = 12.0;
const ITEM_ROW: f32 = 10.6;
/// Pitch and count of the ruled notes lines under the attacks.
const NOTE_PITCH: f32 = 10.0;
const NOTE_LINES: usize = 3;
/// Text lines a personality box keeps room for, even empty.
const PERSONALITY_LINES: usize = 3;
/// Height of a coin box.
const COIN_H: f32 = 22.0;
/// Height of the casting header boxes.
const CAST_H: f32 = 30.0;
/// Spell rows and level heads.
const SPELL_ROW: f32 = 10.4;
const LEVEL_H: f32 = 15.0;
const BUBBLE: f32 = 5.4;
const SLOT_STEP: f32 = 8.4;

/// Today's share of the attack table's width: name, bonus, damage.
const ATTACK_SHARE: [f32; 3] = [0.36, 0.26, 0.38];
/// Room a cell keeps beside its value (the field pads and the gap to the next column).
const ATTACK_CELL_PAD: f32 = 4.0;

/// Design sizes and styles of the attack values: name, bonus, damage.
fn attack_type(c: &Canvas) -> [(Style, f32); 3] {
    [
        (Style::SansBold, c.s(7.2)),
        (Style::SansBold, c.s(7.2)),
        (Style::Sans, c.s(6.8)),
    ]
}

/// Column starts of the attack table: name, bonus, damage. The columns keep today's shares
/// while every value fits its column at its design size; otherwise each column gets the share
/// of the width its widest value (or its short label) needs, so the values shrink evenly
/// instead of one being cut.
fn attack_cols(c: &Canvas, d: &SheetData, x: f32, w: f32) -> (f32, f32, f32) {
    let ty = attack_type(c);
    let label_size = LABEL_SIZE * c.k;
    let labels = ["NAME", "ATK", "DMG"];
    let need: Vec<f32> = (0..3)
        .map(|col| {
            let (style, size) = ty[col];
            let widest = d
                .combat
                .attacks
                .iter()
                .map(|a| {
                    let v = [&a.name, &a.bonus, &a.damage][col];
                    text_width(style, &typographic_minus(v), size)
                })
                .fold(0.0, f32::max);
            widest.max(crate::layout::grid::tracked_width(
                Style::SansBold,
                labels[col],
                label_size,
            )) + ATTACK_CELL_PAD
        })
        .collect();
    let fits = (0..3).all(|i| need[i] <= w * ATTACK_SHARE[i]);
    let share: [f32; 3] = if fits {
        ATTACK_SHARE
    } else {
        let total: f32 = need.iter().sum();
        [need[0] / total, need[1] / total, need[2] / total]
    };
    (x, x + w * share[0], x + w * (share[0] + share[1]))
}

/// Column labels of the attack table, under an optional heading; returns the height.
pub(crate) fn attack_head(
    c: &mut Canvas,
    d: &SheetData,
    (x, y, w): (f32, f32, f32),
    title: Option<&str>,
) -> f32 {
    let top = match title {
        Some(t) => c.heading(x, y, w, t, None),
        None => y,
    };
    let (nx, bx, dx) = attack_cols(c, d, x, w);
    let size = LABEL_SIZE * c.k;
    let base = top + 6.0;
    c.open_group("Table");
    c.header_row(|c| {
        let n = fit_label("NAME", size, bx - nx - 2.0);
        c.label(nx + 1.0, base, Align::Start, &n);
        let b = fit_label("ATK BONUS", size, dx - bx - 2.0);
        c.label(dx - 3.0, base, Align::End, &b);
        let d = fit_label("DAMAGE/TYPE", size, x + w - dx - 2.0);
        c.label(dx + 2.0, base, Align::Start, &d);
    });
    let line = top + 8.5;
    c.hline(x, x + w, line, c.pal.ink, 0.8);
    line - y
}

/// One attack row; returns the height. A value too long for its column wraps between words and
/// the row grows (spec §7 rule 11).
pub(crate) fn attack_row(
    c: &mut Canvas,
    d: &SheetData,
    (x, y, w): (f32, f32, f32),
    i: usize,
) -> f32 {
    let Some(a) = d.combat.attacks.get(i) else {
        return 0.0;
    };
    let n = i + 1;
    let (nx, bx, dx) = attack_cols(c, d, x, w);
    let line_h = c.s(ATTACK_ROW);
    let base = y + line_h * 0.68;
    let ty = attack_type(c);
    let pad = 2.0 * crate::layout::grid::FIELD_PAD;
    let cells = [
        (
            id::atk(n, "name"),
            "Attack name",
            a.name.as_str(),
            (nx + 1.0, bx - nx - 2.0),
            Align::Start,
        ),
        (
            id::atk(n, "bonus"),
            "Attack bonus or save DC",
            a.bonus.as_str(),
            (bx, dx - bx - 3.0),
            Align::End,
        ),
        (
            id::atk(n, "damage"),
            "Damage",
            a.damage.as_str(),
            (dx + 2.0, x + w - dx - 3.0),
            Align::Start,
        ),
    ];
    let fits: Vec<(f32, usize)> = cells
        .iter()
        .zip(ty)
        .map(|((_, _, v, (_, cw), _), (style, size))| value_fit(style, size, v, cw - pad))
        .collect();
    let deepest = fits.iter().map(|f| value_depth(*f)).fold(0.0, f32::max);
    let h = line_h.max(base - y + deepest + 2.0);
    c.group("TR", |c| {
        for (((fid, tip, v, (cx, cw), align), (style, size)), fit) in
            cells.iter().zip(ty).zip(fits.iter().copied())
        {
            let t = Txt::new(size, style, c.pal.ink).align(*align);
            value_field(
                c,
                (fid, tip, v),
                (*cx, y + 1.0, *cw, line_h - 2.0),
                base,
                (&t, fit),
            );
        }
        c.hline(x, x + w, y + h, c.pal.rule, 0.5);
    });
    h
}

/// Ruled lines for notes under the attack table; returns the height.
pub(crate) fn attack_notes(c: &mut Canvas, (x, y, w): (f32, f32, f32)) -> f32 {
    let pitch = c.s(NOTE_PITCH);
    for i in 1..=NOTE_LINES {
        c.hline(x, x + w, y + 2.0 + pitch * i as f32, c.pal.rule, 0.5);
    }
    2.0 + pitch * NOTE_LINES as f32
}

/// The five coin boxes in a row; returns the height used.
pub(crate) fn coins(cx: &mut Cx, (x, y, w): (f32, f32, f32)) -> f32 {
    let k = cx.c.k;
    let gap = 3.0;
    let bw = (w - 4.0 * gap) / 5.0;
    let h = COIN_H * k;
    let t = Txt::new(8.0 * k, Style::SansBold, cx.c.pal.ink).align(Align::Center);
    for (i, label) in ["CP", "SP", "EP", "GP", "PP"].iter().enumerate() {
        let bx = x + i as f32 * (bw + gap);
        rounded(cx.c, (bx, y, bw, h));
        cx.c.label(bx + bw / 2.0, y + 7.5 * k, Align::Center, label);
        let fid = cx.ids.make(id::COINS[i], cx.ordinal);
        cx.c.text_field(
            &fid,
            label,
            (bx + 1.5, y + 9.0 * k, bw - 3.0, 11.0 * k),
            y + 17.5 * k,
            &group_digits(&cx.d.gear.coins[i].to_string()),
            &t.within(bw - 3.0),
        );
    }
    h + 4.0
}

/// One item: quantity, then the name; returns the height.
pub(crate) fn item(cx: &mut Cx, (x, y, w): (f32, f32, f32), i: usize) -> f32 {
    let Some(it) = cx.d.gear.items.get(i) else {
        return 0.0;
    };
    let k = cx.c.k;
    let n = i + 1;
    let h = ITEM_ROW * k;
    let base = y + h * 0.7;
    let t = Txt::new(7.2 * k, Style::Sans, cx.c.pal.ink);
    let qw = 14.0 * k;
    let qid = cx.ids.make(&id::equip(n, "qty"), cx.ordinal);
    cx.c.text_field(
        &qid,
        "Quantity",
        (x, y, qw, h),
        base,
        &it.quantity.to_string(),
        &t.align(Align::End),
    );
    let nid = cx.ids.make(&id::equip(n, "name"), cx.ordinal);
    cx.c.text_field(
        &nid,
        "Item name",
        (x + qw + 3.0, y, (w - qw - 3.0).max(8.0), h),
        base,
        &it.name,
        &t,
    );
    h
}

/// A captioned personality box: the text, then its caption; returns the height used.
pub(crate) fn personality_box(
    cx: &mut Cx,
    (x, y, w): (f32, f32, f32),
    (fid, label, text): (&str, &str, &str),
) -> f32 {
    let k = cx.c.k;
    let size = 7.0 * k;
    let t = Txt::new(size, Style::Sans, cx.c.pal.ink).align(Align::Center);
    let inner = (w - 10.0).max(10.0);
    let lines = wrap_lines(t.style, size, inner - 2.0, text)
        .len()
        .max(PERSONALITY_LINES);
    let lead = size * 1.3;
    let text_h = lead * lines as f32 + 1.0;
    let h = text_h + CAPTION_H + 6.0;
    rounded(cx.c, (x, y, w, h));
    let rid = cx.ids.make(fid, cx.ordinal);
    cx.c.multiline_field(&rid, label, (x + 5.0, y + 3.0, inner), text, &t, lines);
    caption(cx.c, (x + w / 2.0, y + h - 2.5, w - 4.0), label);
    h + 4.0
}

/// The casting header of caster `n`: class, ability and modifier, save DC, attack bonus and
/// prepared spells in captioned boxes, then its pact slots; returns the height.
pub(crate) fn casting_header(
    c: &mut Canvas,
    (x, y, w): (f32, f32, f32),
    (n, k): (usize, &CasterData),
    sfx: &str,
) -> f32 {
    let h = c.s(CAST_H);
    let gap = 5.0;
    let rel = [1.4, 1.2, 1.0, 1.0, 1.0];
    let total: f32 = rel.iter().sum();
    let inner = w - 4.0 * gap;
    let f = |part: &str| format!("{}{sfx}", id::spell_head(n, part));
    let known = |v: String| {
        if k.ability_name.is_empty() {
            String::new()
        } else {
            v
        }
    };
    let prepared = match (k.prepares, k.prepare_limit) {
        (true, Some(limit)) => format!("{} / {limit}", k.prepared_count),
        (true, None) => k.prepared_count.to_string(),
        (false, _) if k.other => String::new(),
        (false, _) => format!("{} known", k.cantrips.len() + k.spells.len()),
    };
    let mut cx = x;
    let widths: Vec<f32> = rel.iter().map(|r| inner * r / total).collect();
    value_box(
        c,
        (cx, y, widths[0], h),
        (&f("class"), "Spellcasting class", &k.class),
        "Spellcasting class",
    );
    cx += widths[0] + gap;
    ability_box(c, (cx, y, widths[1], h), (&f("ability"), &f("mod")), k);
    cx += widths[1] + gap;
    value_box(
        c,
        (cx, y, widths[2], h),
        (&f("dc"), "Spell save DC", &known(k.dc.to_string())),
        "Spell save DC",
    );
    cx += widths[2] + gap;
    value_box(
        c,
        (cx, y, widths[3], h),
        (
            &f("attack"),
            "Spell attack bonus",
            &known(signed(i64::from(k.attack))),
        ),
        "Spell attack bonus",
    );
    cx += widths[3] + gap;
    let label = if k.prepares { "Prepared" } else { "Spells" };
    value_box(
        c,
        (cx, y, widths[4], h),
        (&f("prepared"), "Spells prepared", &prepared),
        label,
    );
    let mut used = h + 4.0;
    if let Some(pact) = k.pact {
        used += spells_slots::pact(c, (x, y + used, w), n, pact, sfx);
    }
    used
}

/// The ability box: the ability's short name and the modifier side by side, or one over the
/// other when the box is too narrow for both at the legible size.
fn ability_box(
    c: &mut Canvas,
    (x, y, w, h): (f32, f32, f32, f32),
    (ab_id, mod_id): (&str, &str),
    k: &CasterData,
) {
    rounded(c, (x, y, w, h));
    let half = (w - 6.0) / 2.0;
    let short = k.ability.to_uppercase();
    let known = !k.ability_name.is_empty();
    let name = if known { short.clone() } else { String::new() };
    let m = if known {
        signed(i64::from(k.ability_modifier))
    } else {
        String::new()
    };
    let side = fit_size(
        Style::SerifBold,
        &short,
        c.s(11.0),
        0.0,
        half - 2.0 * FIELD_PAD - FIT_SLACK,
    );
    if side < LEGIBLE_MIN {
        ability_stacked(c, (x, y, w, h), (ab_id, mod_id), (&name, &m));
    } else {
        let size = side.min((h - CAPTION_H) * 0.75);
        let t = Txt::new(size, Style::SerifBold, c.pal.ink);
        let base = y + (h - CAPTION_H) / 2.0 + size * 0.36 + 1.0;
        c.text_field(
            ab_id,
            "Spellcasting ability",
            (x + 3.0, base - size, half, size * 1.25),
            base,
            &name,
            &t.align(Align::End),
        );
        c.text_field(
            mod_id,
            "Spellcasting modifier",
            (x + 3.0 + half + 3.0, base - size, half - 3.0, size * 1.25),
            base,
            &m,
            &t,
        );
    }
    caption(
        c,
        (x + w / 2.0, y + h - 2.5, w - 4.0),
        "Spellcasting ability",
    );
}

/// The ability's short name over its modifier, centred (a narrow ability box).
fn ability_stacked(
    c: &mut Canvas,
    (x, y, w, h): (f32, f32, f32, f32),
    (ab_id, mod_id): (&str, &str),
    (name, m): (&str, &str),
) {
    let room = w - 4.0;
    let line = (h - CAPTION_H - 2.0) / 2.0;
    let widest = if text_width(Style::SerifBold, name, 1.0) >= text_width(Style::SerifBold, m, 1.0)
    {
        name
    } else {
        m
    };
    let size = fit_size(
        Style::SerifBold,
        widest,
        (line * 0.85).min(c.s(11.0)),
        LABEL_FLOOR_PT,
        room - 2.0,
    );
    let t = Txt::new(size, Style::SerifBold, c.pal.ink).align(Align::Center);
    for (i, (fid, tip, v)) in [
        (ab_id, "Spellcasting ability", name),
        (mod_id, "Spellcasting modifier", m),
    ]
    .into_iter()
    .enumerate()
    {
        let top = y + 1.5 + i as f32 * line;
        let base = top + line / 2.0 + size * 0.36;
        c.text_field(fid, tip, (x + 2.0, top, room, line), base, v, &t);
    }
}

/// Whose slots a level head ticks: a caster's own, or the pooled table's.
#[derive(Clone, Copy)]
enum SlotOwner {
    Caster(usize),
    Pool,
}

impl SlotOwner {
    fn total_id(self, level: usize) -> String {
        match self {
            SlotOwner::Caster(n) => id::spell_slot_total(n, level),
            SlotOwner::Pool => id::pool_slot_total(level),
        }
    }

    fn used_id(self, level: usize, tick: i32) -> String {
        match self {
            SlotOwner::Caster(n) => id::spell_slot_used(n, level, tick),
            SlotOwner::Pool => id::pool_slot_used(level, tick),
        }
    }
}

/// The slots of a caster's level and whose they are (none: cantrips, feat spells, or pooled
/// slots shown on another caster).
fn slot_owner(d: &SheetData, n: usize, k: &CasterData, level: usize) -> Option<(i32, SlotOwner)> {
    if k.other || level == 0 {
        return None;
    }
    if k.slots_pooled {
        // The shared slots go with the first caster that pools them.
        let first = d.spellcasting.casters.iter().position(|c| c.slots_pooled)? + 1;
        if n != first {
            return None;
        }
        let pool = d.spellcasting.pooled?;
        return Some((pool.slots[level - 1], SlotOwner::Pool));
    }
    Some((k.slots[level - 1], SlotOwner::Caster(n)))
}

/// The numbered level box of a level head at `(x, y)`; returns its side.
fn level_box(c: &mut Canvas, (x, y): (f32, f32), level: u32) -> f32 {
    let bs = c.s(LEVEL_H) - 3.0;
    c.path(
        Path::rounded_rect(x, y + 1.0, bs, bs, 3.0),
        Paint::stroke(c.pal.ink, 1.0),
    );
    let nt = Txt::new(c.s(8.0), Style::SerifBold, c.pal.ink).align(Align::Center);
    c.put(
        x + bs / 2.0,
        y + 1.0 + bs / 2.0 + c.s(2.9),
        &nt,
        &level.to_string(),
    );
    bs
}

/// The level head repeated at the top of a column its spells run into: the numbered box and
/// "continued" (the slots stay with the first head); returns the height.
pub(crate) fn spell_level_continued(c: &mut Canvas, (x, y, w): (f32, f32, f32), level: u32) -> f32 {
    let h = c.s(LEVEL_H);
    let bs = level_box(c, (x, y), level);
    let base = y + 1.0 + bs / 2.0 + c.s(2.0);
    let at = x + bs + 4.0;
    let l = fit_label("CONTINUED", LABEL_SIZE * c.k, x + w - at);
    c.label(at, base, Align::Start, &l);
    c.hline(x, x + w, y + h, c.pal.ink, 0.8);
    h + 2.0
}

/// A level head: the numbered level box, then slots total and expended circles (cantrips: the
/// word); returns the height.
pub(crate) fn spell_level(
    c: &mut Canvas,
    d: &SheetData,
    (x, y, w): (f32, f32, f32),
    (n, level): (usize, u32),
    sfx: &str,
) -> f32 {
    let Some(k) = n.checked_sub(1).and_then(|i| d.spellcasting.casters.get(i)) else {
        return 0.0;
    };
    let h = c.s(LEVEL_H);
    let bs = level_box(c, (x, y), level);
    let base = y + 1.0 + bs / 2.0 + c.s(2.0);
    let mut at = x + bs + 4.0;
    let size = LABEL_SIZE * c.k;
    match slot_owner(d, n, k, level as usize) {
        None => {
            let word = if level == 0 { "CANTRIPS" } else { "SPELLS" };
            let l = fit_label(word, size, x + w - at);
            c.label(at, base, Align::Start, &l);
        }
        Some((total, owner)) => {
            let total_id = owner.total_id(level as usize);
            let total = total.max(0);
            c.label(at, base, Align::Start, "SLOTS");
            at += crate::layout::grid::tracked_width(Style::SansBold, "SLOTS", size) + 2.0;
            let tt = Txt::new(c.s(7.4), Style::SansBold, c.pal.ink);
            c.text_field(
                &format!("{total_id}{sfx}"),
                &format!("Level {level} slots"),
                (at, y + 1.5, 10.0, bs - 1.0),
                base + 0.5,
                &total.to_string(),
                &tt,
            );
            at += 12.0;
            let room = x + w - at;
            let fits = crate::layout::grid::tracked_width(Style::SansBold, "EXPENDED", size)
                + 4.0
                + total as f32 * SLOT_STEP
                <= room;
            if fits {
                c.label(at, base, Align::Start, "EXPENDED");
                at += crate::layout::grid::tracked_width(Style::SansBold, "EXPENDED", size) + 4.0;
            }
            let per = (((x + w - at) / SLOT_STEP) as i32).max(1);
            for t in 1..=total {
                let (col, row) = ((t - 1) % per, (t - 1) / per);
                let cy = y + 1.0 + (bs - 6.4) / 2.0 + row as f32 * SLOT_STEP;
                c.check(
                    &format!("{}{sfx}", owner.used_id(level as usize, t)),
                    "Slot expended",
                    (at + col as f32 * SLOT_STEP, cy, 6.4),
                    Shape::Circle,
                    Mark::Fill,
                    false,
                    true,
                );
            }
        }
    }
    c.hline(x, x + w, y + h, c.pal.ink, 0.8);
    h + 2.0
}

/// Whether a spell is ready to cast: prepared, always prepared, a cantrip, or a known caster's
/// (#39; Aurora's "Other Spells" stay open).
fn on_list(row: &SpellRow, caster: &CasterData) -> bool {
    row.prepared || row.always_prepared || row.level == 0 || (!caster.prepares && !caster.other)
}

/// One spell: a prepared bubble (cantrips: none), the name and its C/R/M tag; returns the height.
pub(crate) fn spell(
    c: &mut Canvas,
    (x, y, w): (f32, f32, f32),
    (n, r): (usize, usize),
    (row, caster): (&SpellRow, &CasterData),
    sfx: &str,
) -> f32 {
    let h = c.s(SPELL_ROW);
    let cy = y + h / 2.0;
    let fid = |part: &str| format!("{}{sfx}", id::spell_row(n, r, part));
    if row.level > 0 {
        let on = on_list(row, caster) && row.level > 0;
        c.check(
            &fid("prep"),
            "Prepared",
            (x + 1.0, cy - BUBBLE / 2.0, BUBBLE),
            Shape::Circle,
            Mark::Fill,
            on,
            true,
        );
    }
    let size = c.s(7.0);
    let base = cy + 0.36 * size;
    let tag = markers(row.facts.as_ref());
    let tt = Txt::new(c.s(5.4), Style::Sans, c.pal.ink2);
    let tw = if tag.is_empty() {
        0.0
    } else {
        text_width(tt.style, &tag, tt.size) + 3.0
    };
    let nx = x + 9.0;
    let room = (x + w - nx - tw).max(8.0);
    let style = if on_list(row, caster) {
        Style::SansBold
    } else {
        Style::Sans
    };
    let t = Txt::new(size, style, c.pal.ink);
    let nw = text_width(style, &row.name, size).min(room);
    c.text_field(
        &fid("name"),
        "Spell name",
        (nx, y, room, h),
        base,
        &row.name,
        &t,
    );
    if !tag.is_empty() {
        c.put(nx + nw + 3.0, base, &tt, &tag);
    }
    h
}
