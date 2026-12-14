//! Main-flow sections of page 1: weapons, senses and defences, training and proficiencies,
//! conditions with exhaustion, limited uses, features summary and notes.

use super::grid::{
    fit_size, wrap_lines, Align, Canvas, Grid, Txt, LABEL_SIZE, LEGIBLE_MIN, MIN_FIT,
};
use crate::fonts::{text_width, Style};
use crate::model_ids as id;
use crate::model_types::{Edition, EditionFields, FeatureData, LimitedUse, SheetData};
use crate::pdf_form::{Mark, Shape};
use crate::sheet_layout::TEXT_FLOOR_PT;

/// Attack rows printed on page 1.
pub(crate) const ATTACK_CAPACITY: usize = 6;
/// Limited-use rows printed on page 1.
pub(crate) const USE_CAPACITY: usize = 8;
/// Use boxes drawn per limited use.
pub(crate) const MAX_USE_BOXES: i32 = 24;
const ATTACK_ROW_H: f32 = 15.0;
const MIN_ATTACK_ROWS: usize = 5;
const SECTION_GAP: f32 = 8.0;
const LABEL_COL: f32 = 58.0;
const FEATURE_LINES: usize = 4;

fn more(c: &mut Canvas, x_right: f32, base: f32, n: usize, page: u32) -> f32 {
    let t = Txt::new(c.s(6.4), Style::SansItalic, c.pal.ink2).align(Align::End);
    c.put(x_right, base, &t, &format!("+{n} more on page {page}"));
    9.0
}

/// Heading of the weapons section for the sheet's edition.
pub(crate) fn weapons_title(d: &SheetData) -> &'static str {
    if d.edition == Edition::Dnd2024 {
        "Weapons & damage cantrips"
    } else {
        "Attacks & spellcasting"
    }
}

/// Weapons and damage cantrips. Returns `(y below, overflow)`.
pub(crate) fn weapons(
    c: &mut Canvas,
    (x, y, w): (f32, f32, f32),
    d: &SheetData,
    page: u32,
) -> (f32, usize) {
    let is24 = d.edition == Edition::Dnd2024;
    let mut y = attack_head(c, (x, y, w), d, Some(weapons_title(d)));
    let shown = d.combat.attacks.len().min(ATTACK_CAPACITY);
    for i in 0..shown {
        y = attack_row(c, (x, y, w), d, i);
    }
    for _ in shown..MIN_ATTACK_ROWS {
        y += ATTACK_ROW_H;
        c.hline(x, x + w, y, c.pal.rule, 0.5);
    }
    c.close_group();
    let over = d.combat.attacks.len() - shown;
    if over > 0 {
        y += more(c, x + w, y + 7.5, over, page) - 1.0;
    }
    if is24 && !mastery_list(d).is_empty() {
        y = mastery_chips(c, (x, y + 3.0, w), d);
    }
    (y + SECTION_GAP, over)
}

/// Height of one attack row.
pub(crate) const ATTACK_ROW: f32 = ATTACK_ROW_H;

/// The attack table head: the heading (`title`, none when `None`), the column labels and the
/// rule under them. Opens the `Table` group the rows go in (close it with `close_group`).
/// Returns the y of the first row.
fn attack_head(
    c: &mut Canvas,
    (x, y, w): (f32, f32, f32),
    d: &SheetData,
    title: Option<&str>,
) -> f32 {
    let is24 = d.edition == Edition::Dnd2024;
    let mut y = match title {
        Some(t) => c.heading(x, y, w, t, None),
        None => y,
    };
    let (bonus_r, dmg_x, props_x) = (x + 134.0, x + 142.0, x + 226.0);
    let hb = y + 6.0;
    c.open_group("Table");
    c.header_row(|c| {
        c.label(x + 2.0, hb, Align::Start, "NAME");
        c.label(bonus_r, hb, Align::End, "HIT / DC");
        c.label(dmg_x, hb, Align::Start, "DAMAGE & TYPE");
        c.label(
            props_x,
            hb,
            Align::Start,
            if is24 {
                "RANGE, PROPERTIES, MASTERY"
            } else {
                "RANGE, NOTES"
            },
        );
    });
    y += 9.5;
    c.hline(x, x + w, y, c.pal.ink, 0.9);
    y
}

/// Attack row `i` (0-based; ids `atk.{i+1}.*`) at `y`, a `TR`. Returns the y below it.
fn attack_row(c: &mut Canvas, (x, y, w): (f32, f32, f32), d: &SheetData, i: usize) -> f32 {
    let Some(a) = d.combat.attacks.get(i) else {
        return y;
    };
    let is24 = d.edition == Edition::Dnd2024;
    let (bonus_r, dmg_x, props_x) = (x + 134.0, x + 142.0, x + 226.0);
    let pw = x + w - props_x;
    c.open_group("TR");
    let n = i + 1;
    let top = y;
    let cy = top + ATTACK_ROW_H / 2.0;
    let b = Txt::new(c.s(8.4), Style::SansBold, c.pal.ink);
    c.text_field(
        &id::atk(n, "name"),
        "Attack name",
        (x + 1.0, top + 1.0, 100.0, ATTACK_ROW_H - 2.0),
        cy + 3.0,
        &a.name,
        &b,
    );
    c.text_field(
        &id::atk(n, "bonus"),
        "Attack bonus or save DC",
        (bonus_r - 36.0, top + 1.0, 36.0, ATTACK_ROW_H - 2.0),
        cy + 3.0,
        &a.bonus,
        &b.align(Align::End),
    );
    let dt = Txt::new(c.s(8.0), Style::Sans, c.pal.ink);
    c.text_field(
        &id::atk(n, "damage"),
        "Damage",
        (dmg_x, top + 1.0, 80.0, ATTACK_ROW_H - 2.0),
        cy + 3.0,
        &a.damage,
        &dt,
    );
    let pt = Txt::new(c.s(6.0), Style::Sans, c.pal.ink2);
    let two = !a.notes.is_empty();
    let (b1, b2) = if two {
        (top + 6.2, top + 12.6)
    } else {
        (top + 9.0, top + 12.6)
    };
    let mastery = a.mastery.clone().unwrap_or_default();
    let mut rw = pw;
    if is24 {
        let mw = 30.0;
        if !mastery.is_empty() {
            c.put(
                props_x + pw - mw - 2.0,
                b1,
                &pt.align(Align::End),
                "mastery",
            );
        }
        c.text_field(
            &id::atk(n, "mastery"),
            "Weapon mastery",
            (props_x + pw - mw, top + b1 - top - 6.0, mw, 8.0),
            b1,
            &mastery,
            &pt.align(Align::End).colored(c.pal.ink),
        );
        rw = pw - mw - 28.0;
    }
    c.text_field(
        &id::atk(n, "range"),
        "Range",
        (props_x, b1 - 6.0, rw, 8.0),
        b1,
        &a.range,
        &pt,
    );
    c.text_field(
        &id::atk(n, "notes"),
        "Attack notes",
        (props_x, b2 - 6.0, pw, 8.0),
        b2,
        &a.notes,
        &pt,
    );
    let y = y + ATTACK_ROW_H;
    c.hline(x, x + w, y, c.pal.rule, 0.5);
    c.close_group();
    y
}

pub(crate) fn mastery_list(d: &SheetData) -> &[String] {
    match &d.edition_fields {
        EditionFields::Y2024(f) => &f.weapon_masteries,
        EditionFields::Y2014(_) => &[],
    }
}

pub(crate) fn mastery_chips(c: &mut Canvas, (x, y, w): (f32, f32, f32), d: &SheetData) -> f32 {
    c.label(x + 2.0, y + 8.0, Align::Start, "MASTERY");
    let mut cx = x + LABEL_COL;
    let mut row = y;
    let t = Txt::new(c.s(6.8), Style::SansBold, c.pal.ink);
    for (i, m) in mastery_list(d).iter().enumerate() {
        let cw = text_width(t.style, m, t.size) + 9.0;
        if cx + cw > x + w {
            cx = x + LABEL_COL;
            row += 11.5;
        }
        c.text_field(
            &id::mastery(i + 1),
            "Weapon mastery",
            (cx, row, cw, 10.0),
            row + 7.2,
            m,
            &t.align(Align::Center),
        );
        cx += cw + 4.0;
    }
    row + 12.0
}

fn defenses(d: &SheetData) -> String {
    let x = &d.extras;
    let mut parts: Vec<String> = Vec::new();
    for (label, list) in [
        ("Resist", &x.resistances),
        ("Immune", &x.immunities),
        ("Vulnerable", &x.vulnerabilities),
        ("Condition immune", &x.condition_immunities),
    ] {
        if !list.is_empty() {
            parts.push(format!("{label} {}", list.join(", ")));
        }
    }
    parts.extend(x.advantages.iter().cloned());
    parts.join(" \u{b7} ")
}

fn labelled(
    c: &mut Canvas,
    (x, y, w): (f32, f32, f32),
    label: &str,
    (fid, value): (&str, &str),
    lines: usize,
) -> f32 {
    let lt = Txt::new(c.s(6.4), Style::SansBold, c.pal.ink2);
    c.put(x, y + 7.0, &lt.within(LABEL_COL - 4.0), label);
    let vt = Txt::new(c.s(7.4), Style::Sans, c.pal.ink);
    let h = c.multiline_field(
        fid,
        label,
        (x + LABEL_COL, y, w - LABEL_COL),
        value,
        &vt,
        lines,
    );
    let h = h.max(10.0) + 2.0;
    c.hline(x + LABEL_COL, x + w, y + h - 0.5, c.pal.rule, 0.4);
    h
}

/// Senses, defences and extra passive scores.
pub(crate) fn senses(c: &mut Canvas, (x, y, w): (f32, f32, f32), d: &SheetData) -> f32 {
    let mut y = c.heading(x, y, w, "Senses & defenses", None);
    let senses = d.extras.senses.join(" \u{b7} ");
    y += labelled(c, (x, y, w), "Senses", (id::SENSES, &senses), 2);
    y += labelled(c, (x, y, w), "Defenses", (id::DEFENSES, &defenses(d)), 3);
    for p in d.passives.iter().filter(|p| p.key != "perception") {
        let v = p.value.to_string();
        y += labelled(c, (x, y, w), &p.label, (&id::passive(&p.key), &v), 1);
    }
    y + SECTION_GAP - 2.0
}

fn join(list: &[String]) -> String {
    list.join(", ")
}

const ARMOR_TIP: &str = "Armor proficiencies";
/// Smallest scale today's pages let the armor note shrink to before it moves to its own line.
const ARMOR_NOTE_MIN_FIT: f32 = 0.78;

/// Whether a single-line field `w` wide would cut `value` set in `t` (it shrinks to the legible
/// size first).
fn field_cuts(value: &str, t: &Txt, w: f32) -> bool {
    let value = crate::pdf_draw::typographic_minus(value);
    let avail = w - 2.0 * super::grid::FIELD_PAD;
    let size = fit_size(t.style, &value, t.size, t.size.min(LEGIBLE_MIN), avail);
    text_width(t.style, &value, size) > avail
}

/// Training and proficiencies (2024) / proficiencies and languages (2014).
pub(crate) fn training(c: &mut Canvas, (x, y, w): (f32, f32, f32), d: &SheetData) -> f32 {
    let p = &d.proficiencies;
    if let EditionFields::Y2024(f) = &d.edition_fields {
        let mut y = c.heading(x, y, w, "Training & proficiencies", None);
        let lt = Txt::new(c.s(6.4), Style::SansBold, c.pal.ink2);
        c.put(x, y + 7.0, &lt.within(LABEL_COL - 4.0), "Armor training");
        let at = f.armor_training;
        let ticks = [
            ("Light", at.light),
            ("Medium", at.medium),
            ("Heavy", at.heavy),
            ("Shields", at.shields),
        ];
        let bt = Txt::new(c.s(7.4), Style::Sans, c.pal.ink);
        let mut cx = x + LABEL_COL;
        for (n, (label, on)) in ticks.into_iter().enumerate() {
            // A narrow block takes the ticks onto a second line.
            if n > 0 && cx + 10.0 + text_width(bt.style, label, bt.size) > x + w {
                cx = x + LABEL_COL;
                y += 10.5;
            }
            c.check(
                id::ARMOR_TRAINING[n],
                label,
                (cx, y + 0.2, 7.4),
                Shape::Square,
                Mark::Tick,
                on,
                true,
            );
            cx += 10.0 + c.put(cx + 10.0, y + 6.6, &bt, label) + 9.0;
        }
        let nt = Txt::new(c.s(6.0), Style::SansItalic, c.pal.ink2);
        let armor = join(&p.armor);
        let rest = (x + w - cx).max(20.0);
        // Today's pages keep the note beside the ticks while it fits at 78% (the field then
        // cuts it at the legible size); composed pages move it as soon as it would be cut.
        let fits = if c.uncut {
            !field_cuts(&armor, &nt, rest)
        } else {
            text_width(nt.style, &armor, nt.size * ARMOR_NOTE_MIN_FIT) <= x + w - cx - 2.0
        };
        if fits || armor.is_empty() {
            let field = (cx, y, rest, 9.5);
            c.text_field(id::PROF_ARMOR, ARMOR_TIP, field, y + 6.6, &armor, &nt);
            y += 12.5;
        } else {
            // The note would be cut ("Shie..."): give it its own line under the ticks, or its
            // own lines in a narrow block.
            y += 10.5;
            let room = w - LABEL_COL;
            if c.uncut && field_cuts(&armor, &nt, room) {
                let lines = crate::pdf_form::wrap(&armor, nt.style, nt.size, room - 2.0).len();
                let field = (x + LABEL_COL, y, room);
                y += c.multiline_field(id::PROF_ARMOR, ARMOR_TIP, field, &armor, &nt, lines) + 2.5;
            } else {
                let field = (x + LABEL_COL, y, room, 9.5);
                c.text_field(id::PROF_ARMOR, ARMOR_TIP, field, y + 6.6, &armor, &nt);
                y += 12.0;
            }
        }
        y += labelled(
            c,
            (x, y, w),
            "Weapons",
            (id::PROF_WEAPONS, &join(&p.weapons)),
            2,
        );
        y += labelled(c, (x, y, w), "Tools", (id::PROF_TOOLS, &join(&p.tools)), 2);
        y += labelled(
            c,
            (x, y, w),
            "Languages",
            (id::PROF_LANGUAGES, &join(&p.languages)),
            2,
        );
        return y + SECTION_GAP - 2.0;
    }
    let mut y = c.heading(x, y, w, "Proficiencies & languages", None);
    y += labelled(c, (x, y, w), "Armor", (id::PROF_ARMOR, &join(&p.armor)), 2);
    y += labelled(
        c,
        (x, y, w),
        "Weapons",
        (id::PROF_WEAPONS, &join(&p.weapons)),
        2,
    );
    y += labelled(c, (x, y, w), "Tools", (id::PROF_TOOLS, &join(&p.tools)), 2);
    y += labelled(
        c,
        (x, y, w),
        "Languages",
        (id::PROF_LANGUAGES, &join(&p.languages)),
        2,
    );
    y + SECTION_GAP - 2.0
}

/// Conditions (tick boxes) and the exhaustion track.
pub(crate) fn conditions(c: &mut Canvas, (x, y, w): (f32, f32, f32), d: &SheetData) -> f32 {
    let mut y = c.heading(x, y, w, "Conditions", Some("tick while active"));
    let t = Txt::new(c.s(7.2), Style::Sans, c.pal.ink);
    let mut cx = x;
    for name in d.play.conditions {
        let cw = 10.0 + text_width(t.style, name, t.size) + 11.0;
        if cx + cw > x + w + 8.0 {
            cx = x;
            y += c.s(11.4);
        }
        c.check(
            &id::cond(name),
            name,
            (cx, y + 0.3, 7.0),
            Shape::Square,
            Mark::Tick,
            false,
            true,
        );
        c.put(cx + 10.0, y + 6.4, &t, name);
        cx += cw;
    }
    y += c.s(13.0);
    c.label(x, y + 6.0, Align::Start, "EXHAUSTION");
    let ex = d.play.exhaustion;
    for n in 1..=ex.max_levels {
        let bx = x + LABEL_COL + (n - 1) as f32 * 11.0;
        c.check(
            &id::exh(n),
            "Exhaustion level",
            (bx, y, 8.0),
            Shape::Square,
            Mark::Cross,
            n <= ex.level,
            true,
        );
    }
    let hx = x + LABEL_COL + ex.max_levels as f32 * 11.0 + 5.0;
    let hint = if ex.linear {
        "each level: \u{2212}2 to d20 tests and \u{2212}5 ft speed; level 6 is death"
    } else {
        "1 disadvantage on checks, 2 speed halved, 3 disadvantage on attacks and saves, 4 HP max halved, 5 speed 0, 6 death"
    };
    let ht = Txt::new(c.s(5.6), Style::SansItalic, c.pal.ink2);
    for (i, line) in wrap_lines(ht.style, ht.size, x + w - hx, hint)
        .iter()
        .take(3)
        .enumerate()
    {
        c.put(hx, y + 4.4 + i as f32 * 6.8, &ht, line);
    }
    y + 16.0 + SECTION_GAP
}

/// Limited uses with tick boxes. Returns `(y below, overflow)`.
pub(crate) fn limited_uses(
    c: &mut Canvas,
    (x, y, w): (f32, f32, f32),
    d: &SheetData,
    page: u32,
) -> (f32, usize) {
    let mut y = uses_head(c, (x, y, w), Some("Limited uses"));
    let shown = d.limited_uses.len().min(USE_CAPACITY);
    for i in 0..shown {
        y = use_row(c, (x, y, w), d, i);
    }
    c.close_group();
    let over = d.limited_uses.len() - shown;
    if over > 0 {
        y += more(c, x + w, y + 7.5, over, page);
    }
    (y + SECTION_GAP, over)
}

/// The limited-uses head: heading (none for `None`), column labels and rule. Opens the `L` group
/// the rows go in (close it with `close_group`). Returns the y of the first row.
pub(crate) fn uses_head(c: &mut Canvas, (x, y, w): (f32, f32, f32), title: Option<&str>) -> f32 {
    let mut y = match title {
        Some(t) => c.heading(x, y, w, t, Some("refill on the rest shown")),
        None => y,
    };
    if w >= USES_FULL_W {
        let (boxes_x, rech_x) = (x + 158.0, x + w - 64.0);
        c.label(x + 2.0, y + 5.0, Align::Start, "FEATURE");
        c.label(boxes_x, y + 5.0, Align::Start, "USES");
        c.label(rech_x, y + 5.0, Align::Start, "RECHARGE");
    } else {
        let size = LABEL_SIZE * c.k;
        let fit = crate::compose::labels::fit_label;
        let rw = NARROW_RECHARGE_W.min(w * 0.4);
        c.label(
            x + 2.0,
            y + 5.0,
            Align::Start,
            &fit("FEATURE", size, w - rw - 4.0),
        );
        c.label(x + w, y + 5.0, Align::End, &fit("RECHARGE", size, rw));
    }
    y += 8.0;
    c.hline(x, x + w, y, c.pal.ink, 0.9);
    c.open_group("L");
    y
}

/// Width from which the uses table keeps its fixed name column; a narrower table sets each use
/// on two lines (name; boxes and recharge).
const USES_FULL_W: f32 = 265.0;
/// Width of the recharge column of a narrow table.
const NARROW_RECHARGE_W: f32 = 52.0;

/// Limited use `i` (0-based; ids `use.{i+1}.*`) at `y`, an `LI`. Returns the y below it.
pub(crate) fn use_row(c: &mut Canvas, (x, y, w): (f32, f32, f32), d: &SheetData, i: usize) -> f32 {
    let Some(u) = d.limited_uses.get(i) else {
        return y;
    };
    if w < USES_FULL_W {
        return use_row_narrow(c, (x, y, w), u, i + 1);
    }
    let (boxes_x, rech_x) = (x + 158.0, x + w - 64.0);
    let per_row = (((rech_x - 6.0 - boxes_x) / 9.2) as i32).max(4);
    c.open_group("LI");
    let n = i + 1;
    let drawn = u.max.min(MAX_USE_BOXES);
    let rows = ((drawn + per_row - 1) / per_row).max(1);
    let rh = 12.5 + (rows - 1) as f32 * 9.0;
    let bt = Txt::new(c.s(8.0), Style::SansBold, c.pal.ink);
    c.text_field(
        &id::use_name(n),
        "Limited use name",
        (x + 1.0, y + 1.0, 152.0, 11.0),
        y + 8.8,
        &u.name,
        &bt,
    );
    for m in 1..=drawn {
        let (col, row) = ((m - 1) % per_row, (m - 1) / per_row);
        let (bx, by) = (boxes_x + col as f32 * 9.2, y + 2.6 + row as f32 * 9.0);
        c.check(
            &id::use_box(n, m),
            "Use",
            (bx, by, 7.0),
            Shape::Circle,
            Mark::Fill,
            false,
            true,
        );
    }
    let boxes_end = boxes_x + drawn.clamp(0, per_row) as f32 * 9.2;
    let y = y + rh + wide_note(c, (rech_x, y, x + w), boxes_end, &u.note());
    c.hline(x, x + w, y, c.pal.rule, 0.5);
    c.close_group();
    y
}

/// The recharge note of a wide use row, in the recharge column `(rech_x, y, right)`; returns
/// the extra height it takes. Today's pages cut a note too long for the column. Composed pages
/// never cut it (spec §7 rule 11): it moves left into the room the boxes leave (from
/// `boxes_end`), else it goes on its own lines under the row.
fn wide_note(
    c: &mut Canvas,
    (rech_x, y, right): (f32, f32, f32),
    boxes_end: f32,
    note: &str,
) -> f32 {
    let rt = Txt::new(c.s(6.8), Style::Sans, c.pal.ink2);
    let col = right - rech_x;
    let fits_col = text_width(rt.style, note, rt.size * MIN_FIT) <= col;
    if !c.uncut || fits_col {
        c.put(rech_x, y + 8.6, &rt.within(col), note);
        return 0.0;
    }
    let need = text_width(rt.style, note, rt.size);
    if right - need >= boxes_end + 6.0 {
        c.put(right - need, y + 8.6, &rt, note);
        return 0.0;
    }
    let lead = rt.size * 1.25;
    let lines = wrap_lines(rt.style, rt.size, col.max(right - boxes_end - 6.0), note);
    let end = rt.align(Align::End);
    let mut extra = 0.0;
    for (i, line) in lines.iter().enumerate() {
        let base = y + 8.6 + lead * i as f32;
        c.put(right, base, &end.within(right - boxes_end - 6.0), line);
        if i > 0 {
            extra += lead;
        }
    }
    extra
}

/// A use in a narrow table on a composed page, in one line when the name, the boxes and the
/// recharge note all fit side by side (text at the block's scale); `None` when they do not.
fn use_line_narrow(
    c: &mut Canvas,
    (x, y, w): (f32, f32, f32),
    u: &LimitedUse,
    n: usize,
) -> Option<f32> {
    let bt = Txt::new(c.s(8.0), Style::SansBold, c.pal.ink);
    let rt = Txt::new(c.s(6.8), Style::Sans, c.pal.ink2).align(Align::End);
    let note = u.note();
    let drawn = u.max.min(MAX_USE_BOXES);
    let (step, size) = (c.s(9.2).max(USE_BOX_MIN + 1.5), c.s(7.0).max(USE_BOX_MIN));
    let name_w = text_width(bt.style, &u.name, bt.size) + 2.0;
    let note_w = text_width(rt.style, &note, rt.size);
    let boxes_w = drawn.max(0) as f32 * step;
    if name_w + USE_GAP + boxes_w + USE_GAP + note_w > w - 2.0 {
        return None;
    }
    let h = c.s(12.0).max(size + 3.0);
    c.open_group("LI");
    let base = y + h / 2.0 + bt.size * 0.35;
    c.text_field(
        &id::use_name(n),
        "Limited use name",
        (x + 1.0, y + 0.5, name_w, h - 1.0),
        base,
        &u.name,
        &bt,
    );
    let left = x + 1.0 + name_w + USE_GAP;
    for m in 1..=drawn {
        c.check(
            &id::use_box(n, m),
            "Use",
            (left + (m - 1) as f32 * step, y + (h - size) / 2.0, size),
            Shape::Circle,
            Mark::Fill,
            false,
            true,
        );
    }
    c.put(x + w, base, &rt, &note);
    c.hline(x, x + w, y + h, c.pal.rule, 0.5);
    c.close_group();
    Some(y + h)
}

/// Smallest use box on a composed page, and the gap between the parts of a one-line use.
const USE_BOX_MIN: f32 = 5.5;
const USE_GAP: f32 = 4.0;

/// A use in a narrow table: the name on its own line, then the boxes and the recharge note
/// (composed pages put it in one line when it fits, [`use_line_narrow`]).
fn use_row_narrow(c: &mut Canvas, (x, y, w): (f32, f32, f32), u: &LimitedUse, n: usize) -> f32 {
    if c.uncut {
        if let Some(end) = use_line_narrow(c, (x, y, w), u, n) {
            return end;
        }
    }
    c.open_group("LI");
    let size = fit_size(Style::SansBold, &u.name, c.s(8.0), LEGIBLE_MIN, w - 2.0);
    let bt = Txt::new(size, Style::SansBold, c.pal.ink);
    c.text_field(
        &id::use_name(n),
        "Limited use name",
        (x + 1.0, y + 1.0, w - 2.0, 11.0),
        y + 8.8,
        &u.name,
        &bt,
    );
    let rw = NARROW_RECHARGE_W.min(w * 0.4);
    let per_row = (((w - rw - 4.0) / 9.2) as i32).max(1);
    let drawn = u.max.min(MAX_USE_BOXES);
    let rows = ((drawn + per_row - 1) / per_row).max(1);
    let top = y + 12.0;
    for m in 1..=drawn {
        let (col, row) = ((m - 1) % per_row, (m - 1) / per_row);
        let at = (
            x + 1.0 + col as f32 * 9.2,
            top + 1.0 + row as f32 * 9.0,
            7.0,
        );
        c.check(
            &id::use_box(n, m),
            "Use",
            at,
            Shape::Circle,
            Mark::Fill,
            false,
            true,
        );
    }
    let mut y = top + 9.5 + (rows - 1) as f32 * 9.0;
    // The recharge note takes the room the boxes leave, shrinking to the text floor; a note
    // still too long goes on its own lines under the boxes (never cut, spec §7 rule 11).
    let note = u.note();
    let boxes_end = x + 1.0 + drawn.clamp(0, per_row) as f32 * 9.2;
    let room = (x + w - boxes_end - 4.0).max(rw);
    let rt = Txt::new(c.s(6.8), Style::Sans, c.pal.ink2).align(Align::End);
    let size = fit_size(rt.style, &note, rt.size, TEXT_FLOOR_PT, room);
    if !c.uncut {
        let rt = rt.within(rw);
        c.put(x + w, top + 7.0, &rt, &note);
    } else if text_width(rt.style, &note, size) <= room {
        c.put(x + w, top + 7.0, &rt.sized(size).within(room), &note);
    } else {
        let lead = rt.size * 1.25;
        for line in wrap_lines(rt.style, rt.size, w - 2.0, &note) {
            y += lead;
            c.put(x + w, y - 2.0, &rt.within(w - 2.0), &line);
        }
        y += 1.5;
    }
    c.hline(x, x + w, y, c.pal.rule, 0.5);
    c.close_group();
    y
}

/// Feature names (2014 summary; the full text lives on the features page).
pub(crate) fn features_summary(
    c: &mut Canvas,
    (x, y, w): (f32, f32, f32),
    d: &SheetData,
    page: u32,
) -> f32 {
    if d.features.is_empty() {
        return y;
    }
    let mut y = c.heading(
        x,
        y,
        w,
        "Features & traits",
        Some("full text on the next pages"),
    );
    let t = Txt::new(c.s(7.2), Style::Sans, c.pal.ink);
    let (lines, used) = summary_lines(d, t.size, w);
    let total = d.features.len();
    for l in &lines {
        c.put(x, y + 6.0, &t.within(w), l);
        y += c.s(9.4);
    }
    if used < total {
        y += more(c, x + w, y + 5.0, total - used, page);
    }
    y + SECTION_GAP - 2.0
}

/// The 2014 features summary as printed on page 1: feature names joined with " · " on at most
/// [`FEATURE_LINES`] lines of width `w` at type `size`, and how many names they hold. The HTML
/// preview prints the same names (B-146).
pub(crate) fn summary_lines(d: &SheetData, size: f32, w: f32) -> (Vec<String>, usize) {
    let mut lines: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut used = 0;
    for name in d.features.iter().map(FeatureData::shown_name) {
        let trial = if cur.is_empty() {
            name.clone()
        } else {
            format!("{cur} \u{b7} {name}")
        };
        if text_width(Style::Sans, &trial, size) > w {
            if lines.len() + 1 >= FEATURE_LINES {
                break;
            }
            lines.push(std::mem::take(&mut cur));
            cur = name;
        } else {
            cur = trial;
        }
        used += 1;
    }
    lines.push(cur);
    (lines, used)
}

/// Notes: a ruled filler down to the page body bottom.
pub(crate) fn notes(c: &mut Canvas, (x, y, w): (f32, f32, f32), g: &Grid) {
    notes_to(c, (x, y, w), g.body_bottom, Some("Notes"));
}

/// Notes: a heading (none for `None`) and ruled lines down to `bottom`.
pub(crate) fn notes_to(
    c: &mut Canvas,
    (x, y, w): (f32, f32, f32),
    bottom: f32,
    title: Option<&str>,
) {
    rule_notes(c, (x, y, w), title, |y, pitch| y + pitch * 0.5 < bottom);
}

/// Notes lines down to `bottom` and never past it (composed pages: a block draws only inside
/// its rectangle).
pub(crate) fn notes_within(
    c: &mut Canvas,
    (x, y, w): (f32, f32, f32),
    bottom: f32,
    title: Option<&str>,
) {
    rule_notes(c, (x, y, w), title, |y, pitch| y + pitch <= bottom + 0.01);
}

/// The heading and a ruled line every pitch while `more(y, pitch)` allows the next one.
fn rule_notes(
    c: &mut Canvas,
    (x, y, w): (f32, f32, f32),
    title: Option<&str>,
    more: impl Fn(f32, f32) -> bool,
) {
    let mut y = match title {
        Some(t) => c.heading(x, y, w, t, None),
        None => y,
    } + 4.0;
    let pitch = c.s(11.0);
    while more(y, pitch) {
        y += pitch;
        c.hline(x, x + w, y, c.pal.rule, 0.5);
    }
}
