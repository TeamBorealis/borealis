//! Classic arrangements (spec §6.1, §17.1): the familiar dense arrangement drawn with our own
//! plain shapes: 1 pt rounded boxes, pills and bubbles, captions in small capitals under the
//! values, no ornament. This file has the shared shapes and the core blocks (header, ability
//! score boxes, inspiration and proficiency pills, save, skill and passive lists).

use super::labels::fit_label;
use crate::fonts::{text_width, Style};
use crate::layout::grid::{fit_size, Align, Canvas, Txt, FIELD_PAD, LABEL_SIZE, LEGIBLE_MIN};
use crate::model_ids as id;
use crate::model_types::{EditionFields, SheetData, SkillData};
use crate::pdf::PageOp;
use crate::pdf_draw::typographic_minus;
use crate::pdf_draw::{signed, Paint, Path};
use crate::pdf_form::{FieldKind, FormField, TextField};
use crate::pdf_form::{Mark, Shape};
use crate::sheet_layout::LABEL_FLOOR_PT;

/// Line weight and corner radius of a Classic box.
pub(crate) const BOX_W: f32 = 1.0;
pub(crate) const BOX_R: f32 = 6.0;
/// Caption height under a value (5.4 pt caps and air).
pub(crate) const CAPTION_H: f32 = 8.0;
/// Row height of the bubble lists.
const LIST_ROW: f32 = 10.6;
/// Diameter of a proficiency bubble.
const BUBBLE: f32 = 5.6;
/// Height of a pill.
const PILL_H: f32 = 17.0;
const PILL_GAP: f32 = 4.0;
/// Width of a pill's value cell.
const PILL_VALUE_W: f32 = 22.0;
/// Gap between the ability score boxes.
const ABILITY_GAP: f32 = 5.0;

/// A plain rounded box (no fill, S14).
pub(crate) fn rounded(c: &mut Canvas, (x, y, w, h): (f32, f32, f32, f32)) {
    let r = BOX_R.min(h / 2.0).min(w / 2.0);
    c.path(
        Path::rounded_rect(x, y, w, h, r),
        Paint::stroke(c.pal.ink, BOX_W),
    );
}

/// A caption in small capitals centred at `cx` with its baseline at `base`, shortened to `w`.
pub(crate) fn caption(c: &mut Canvas, (cx, base, w): (f32, f32, f32), text: &str) {
    let label = fit_label(&text.to_uppercase(), LABEL_SIZE * c.k, w);
    c.label(cx, base, Align::Center, &label);
}

/// Most lines a Classic value wraps to.
const VALUE_MAX_LINES: usize = 3;
/// Leading of a wrapped value, in em.
const VALUE_LEAD: f32 = 1.2;
/// Points a fitted value stays inside its room (float rounding of scaled widths).
pub(crate) const FIT_SLACK: f32 = 0.05;

/// How a value is set in `room` points at design size `size`: on one line, shrunk no smaller
/// than the legible size; else wrapped between words (at most three lines) at the design size,
/// the legible size or the text floor; as a last resort one line at the floor, where the field
/// shortens a single word too long for any line (spec §7 rule 11: values wrap, never cut).
/// Returns the size and the line count.
pub(crate) fn value_fit(style: Style, size: f32, text: &str, room: f32) -> (f32, usize) {
    let text = typographic_minus(text);
    // Fit a hair inside the room: a size scaled to the exact width can measure a rounding over.
    let one = fit_size(style, &text, size, size.min(LEGIBLE_MIN), room - FIT_SLACK);
    if text_width(style, &text, one) <= room {
        return (one, 1);
    }
    for s in [size, size.min(LEGIBLE_MIN), LABEL_FLOOR_PT] {
        let words_fit = text
            .split_whitespace()
            .all(|word| text_width(style, word, s) <= room);
        let lines = crate::pdf_form::wrap(&text, style, s, room).len();
        if words_fit && lines <= VALUE_MAX_LINES {
            return (s, lines);
        }
    }
    (fit_size(style, &text, size, LABEL_FLOOR_PT, room), 1)
}

/// Height a value set as `(size, lines)` takes below its first baseline: the further lines and
/// the descender.
pub(crate) fn value_depth((size, lines): (f32, usize)) -> f32 {
    (lines.max(1) - 1) as f32 * size * VALUE_LEAD + size * 0.3
}

/// A value field set as [`value_fit`] decided, its first baseline at `base`: one line in
/// `(x, w)` (the field `h` tall from `top`), or wrapped lines from `top` down.
pub(crate) fn value_field(
    c: &mut Canvas,
    (fid, tip, value): (&str, &str, &str),
    (x, top, w, h): (f32, f32, f32, f32),
    base: f32,
    (t, (size, lines)): (&Txt, (f32, usize)),
) {
    let t = t.sized(size);
    if lines <= 1 {
        c.text_field(fid, tip, (x, top, w, h), base, value, &t);
        return;
    }
    let lead = size * VALUE_LEAD;
    let fh = (base - top) + value_depth((size, lines)) + 0.5;
    let mut tf = TextField::new(&typographic_minus(value), size);
    tf.style = t.style;
    tf.color = t.color;
    tf.align = t.align.into();
    tf.multiline = true;
    tf.leading = Some(lead);
    tf.pad = FIELD_PAD;
    tf.baseline = Some(base - top);
    let f = FormField::new(fid, x, top, w, fh.max(h), FieldKind::Text(tf)).with_tooltip(tip);
    c.push(PageOp::Field(f));
}

/// A boxed value with its caption under it (armour class, save DC...). A value too long for
/// one line wraps, centred in the box.
pub(crate) fn value_box(
    c: &mut Canvas,
    (x, y, w, h): (f32, f32, f32, f32),
    (fid, tip, value): (&str, &str, &str),
    label: &str,
) {
    rounded(c, (x, y, w, h));
    let size = c.s(12.0).min((h - CAPTION_H) * 0.75);
    let t = Txt::new(size, Style::SerifBold, c.pal.ink).align(Align::Center);
    let room = w - 4.0 - 2.0 * FIELD_PAD;
    let fit = value_fit(t.style, size, value, room);
    let (fs, lines) = fit;
    let shift = (lines - 1) as f32 * fs * VALUE_LEAD / 2.0;
    let base_size = if lines > 1 { fs } else { size };
    let base = y + (h - CAPTION_H) / 2.0 + base_size * 0.36 + 1.0 - shift;
    let top = base - if lines > 1 { fs * 1.05 } else { size };
    value_field(
        c,
        (fid, tip, value),
        (x + 2.0, top, w - 4.0, size * 1.25),
        base,
        (&t, fit),
    );
    caption(c, (x + w / 2.0, y + h - 2.5, w - 4.0), label);
}

/// A proficiency bubble (filled when proficient, ringed for expertise).
fn bubble(
    c: &mut Canvas,
    (x, cy): (f32, f32),
    (fid, tip, on): (&str, &str, bool),
    expertise: Option<(&str, bool)>,
) {
    let y = cy - BUBBLE / 2.0;
    c.check(
        fid,
        tip,
        (x, y, BUBBLE),
        Shape::Circle,
        Mark::Fill,
        on,
        true,
    );
    if let Some((eid, on)) = expertise {
        let r = BUBBLE / 2.0 + 1.6;
        if on {
            c.path(
                Path::circle(x + BUBBLE / 2.0, cy, r),
                Paint::stroke(c.pal.ink, 0.6),
            );
        }
        c.check(
            eid,
            &format!("{tip} (expertise)"),
            (x - 1.6, y - 1.6, BUBBLE + 3.2),
            Shape::Circle,
            Mark::Fill,
            on,
            false,
        );
    }
}

/// One bubble row: bubble, value first, label, an optional tag.
struct BubbleRow<'a> {
    prof: (String, bool),
    exp: Option<(String, bool)>,
    value_id: String,
    value: i32,
    label: &'a str,
    tag: Option<String>,
}

fn bubble_row(c: &mut Canvas, (x, y, w): (f32, f32, f32), r: &BubbleRow<'_>) {
    let rh = c.s(LIST_ROW);
    let cy = y + rh / 2.0;
    let size = c.s(7.2);
    let base = cy + 0.36 * size;
    let tip = format!("{} proficiency", r.label);
    let exp = r.exp.as_ref().map(|(i, on)| (i.as_str(), *on));
    bubble(c, (x + 1.0, cy), (&r.prof.0, &tip, r.prof.1), exp);
    let vt = Txt::new(size, Style::SansBold, c.pal.ink).align(Align::End);
    let vx = x + 10.0;
    let vw = c.s(16.0);
    c.text_field(
        &r.value_id,
        r.label,
        (vx, y, vw, rh),
        base,
        &signed(i64::from(r.value)),
        &vt,
    );
    let lx = vx + vw + 3.0;
    let lt = Txt::new(size, Style::Sans, c.pal.ink);
    let room = (x + w - lx).max(8.0);
    let tag_t = Txt::new(c.s(5.6), Style::Sans, c.pal.ink2);
    let tag_w = r.tag.as_deref().map_or(0.0, |t| {
        crate::fonts::text_width(tag_t.style, t, tag_t.size) + 3.0
    });
    // The tag is dropped from a row too narrow for it (spec §7 rule 11).
    let keep_tag = tag_w > 0.0 && crate::fonts::text_width(lt.style, r.label, size) + tag_w <= room;
    let nw = c.put(lx, base, &lt.within(room), r.label);
    if let (true, Some(tag)) = (keep_tag, &r.tag) {
        c.put(lx + nw + 3.0, base, &tag_t, tag);
    }
}

/// Rows in a list group; returns the height.
fn bubble_list(c: &mut Canvas, (x, y, w): (f32, f32, f32), rows: &[BubbleRow<'_>]) -> f32 {
    let rh = c.s(LIST_ROW);
    c.open_group("L");
    for (i, r) in rows.iter().enumerate() {
        c.group("LI", |c| bubble_row(c, (x, y + i as f32 * rh, w), r));
    }
    c.close_group();
    rows.len() as f32 * rh
}

fn heading(c: &mut Canvas, (x, y, w): (f32, f32, f32), title: Option<&str>) -> f32 {
    match title {
        Some(t) => c.heading(x, y, w, t, None),
        None => y,
    }
}

/// Saving throws: bubble, value, ability name; returns the height.
pub(crate) fn saves(
    c: &mut Canvas,
    d: &SheetData,
    rect: (f32, f32, f32),
    title: Option<&str>,
) -> f32 {
    let (x, y, w) = rect;
    let top = heading(c, rect, title);
    let rows: Vec<BubbleRow> = d
        .abilities
        .iter()
        .map(|a| BubbleRow {
            prof: (id::save_prof(a.key), a.save_proficient),
            exp: None,
            value_id: id::save(a.key),
            value: a.save,
            label: &a.name,
            tag: None,
        })
        .collect();
    top + bubble_list(c, (x, top, w), &rows) - y
}

/// Skills: bubble (expertise ringed), value, name, ability tag; returns the height.
pub(crate) fn skills(
    c: &mut Canvas,
    d: &SheetData,
    rect: (f32, f32, f32),
    (title, by_ability): (Option<&str>, bool),
) -> f32 {
    let (x, y, w) = rect;
    let top = heading(c, rect, title);
    let mut list: Vec<&SkillData> = d.skills.iter().collect();
    if by_ability {
        let order = |k: &str| {
            d.abilities
                .iter()
                .position(|a| a.key == k)
                .unwrap_or(usize::MAX)
        };
        list.sort_by_key(|s| order(s.ability));
    } else {
        list.sort_by(|a, b| a.name.cmp(&b.name));
    }
    let rows: Vec<BubbleRow> = list
        .iter()
        .map(|s| BubbleRow {
            prof: (id::skill_prof(&s.key), s.proficient),
            exp: Some((id::skill_exp(&s.key), s.expertise)),
            value_id: id::skill(&s.key),
            value: s.total,
            label: &s.name,
            tag: Some(crate::layout::abilities::ability_tag(s.ability)),
        })
        .collect();
    top + bubble_list(c, (x, top, w), &rows) - y
}

/// A pill: a value cell, then its label; returns its height.
fn pill(c: &mut Canvas, (x, y, w): (f32, f32, f32), value: (&str, &str, &str), label: &str) -> f32 {
    let h = c.s(PILL_H);
    let (fid, tip, v) = value;
    c.path(
        Path::rounded_rect(x, y, w, h, h / 2.0),
        Paint::stroke(c.pal.ink, BOX_W),
    );
    let vw = c.s(PILL_VALUE_W);
    c.vline_at(x + vw, y, y + h);
    let t = Txt::new(c.s(9.0), Style::SerifBold, c.pal.ink).align(Align::Center);
    let base = y + h / 2.0 + c.s(3.2);
    if !fid.is_empty() {
        c.text_field(fid, tip, (x + 3.0, y + 1.5, vw - 4.0, h - 3.0), base, v, &t);
    }
    let room = (w - vw - 8.0).max(6.0);
    let text = fit_label(&label.to_uppercase(), LABEL_SIZE * c.k, room);
    c.label(x + vw + 5.0, base - c.s(1.0), Align::Start, &text);
    h
}

/// Passive scores as pills; returns the height.
pub(crate) fn passives(
    c: &mut Canvas,
    d: &SheetData,
    rect: (f32, f32, f32),
    title: Option<&str>,
) -> f32 {
    let (x, y, w) = rect;
    let mut top = heading(c, rect, title);
    for p in &d.passives {
        let v = p.value.to_string();
        let label = format!("Passive {}", p.label.trim_start_matches("Passive "));
        top += pill(c, (x, top, w), (&id::passive(&p.key), &p.label, &v), &label) + PILL_GAP;
    }
    top - PILL_GAP - y
}

/// Inspiration (a box to tick) and the proficiency bonus as two pills; returns the height.
pub(crate) fn stats(c: &mut Canvas, d: &SheetData, (x, y, w): (f32, f32, f32)) -> f32 {
    let h = c.s(PILL_H);
    c.path(
        Path::rounded_rect(x, y, w, h, h / 2.0),
        Paint::stroke(c.pal.ink, BOX_W),
    );
    let vw = c.s(PILL_VALUE_W);
    c.vline_at(x + vw, y, y + h);
    let (insp_id, tip, label) = match d.edition_fields {
        EditionFields::Y2014(_) => (id::INSPIRATION, "Inspiration", "Inspiration"),
        EditionFields::Y2024(_) => (
            id::HEROIC_INSPIRATION,
            "Heroic Inspiration",
            "Heroic inspiration",
        ),
    };
    let b = c.s(9.0);
    c.check(
        insp_id,
        tip,
        (x + (vw - b) / 2.0 + 1.0, y + (h - b) / 2.0, b),
        Shape::Square,
        Mark::Tick,
        d.play.inspiration,
        true,
    );
    let room = (w - vw - 8.0).max(6.0);
    let text = fit_label(&label.to_uppercase(), LABEL_SIZE * c.k, room);
    c.label(x + vw + 5.0, y + h / 2.0 + c.s(2.2), Align::Start, &text);
    let top = y + h + PILL_GAP;
    let pb = signed(i64::from(d.proficiency_bonus));
    let h2 = pill(
        c,
        (x, top, w),
        (id::PROF_BONUS, "Proficiency bonus", &pb),
        "Proficiency bonus",
    );
    top + h2 - y
}

/// Six stacked score boxes: caption, big number, the other number in a pill; returns the
/// height (the boxes share the room they are given, between a floor and a ceiling).
pub(crate) fn abilities(
    c: &mut Canvas,
    d: &SheetData,
    (x, y, w): (f32, f32, f32),
    avail: f32,
    swap: bool,
) -> f32 {
    let n = d.abilities.len().max(1) as f32;
    let floor = c.s(44.0);
    let bh = ((avail - ABILITY_GAP * (n - 1.0)) / n).clamp(floor, c.s(78.0));
    for (i, a) in d.abilities.iter().enumerate() {
        let by = y + i as f32 * (bh + ABILITY_GAP);
        rounded(c, (x, by, w, bh));
        caption(c, (x + w / 2.0, by + c.s(8.0), w - 4.0), &a.name);
        let (big_id, big, small_id, small) = if swap {
            (
                id::abil_score(a.key),
                a.score.to_string(),
                id::abil_mod(a.key),
                signed(i64::from(a.modifier)),
            )
        } else {
            (
                id::abil_mod(a.key),
                signed(i64::from(a.modifier)),
                id::abil_score(a.key),
                a.score.to_string(),
            )
        };
        let size = c.s(18.0).min(bh * 0.4);
        let bt = Txt::new(size, Style::SerifBold, c.pal.ink).align(Align::Center);
        let pill_h = c.s(11.0);
        let mid = by + c.s(10.0) + (bh - c.s(10.0) - pill_h - 4.0) / 2.0;
        let base = mid + size * 0.36;
        c.text_field(
            &big_id,
            &a.name,
            (x + 3.0, base - size, w - 6.0, size * 1.25),
            base,
            &big,
            &bt,
        );
        let pw = (w * 0.55).min(c.s(30.0));
        let pill = (x + (w - pw) / 2.0, by + bh - pill_h - 3.0, pw, pill_h);
        c.path(
            Path::rounded_rect(pill.0, pill.1, pill.2, pill.3, pill_h / 2.0),
            Paint::stroke(c.pal.ink, BOX_W),
        );
        let st = Txt::new(c.s(7.6), Style::SansBold, c.pal.ink).align(Align::Center);
        c.text_field(
            &small_id,
            &a.name,
            pill,
            pill.1 + pill_h / 2.0 + c.s(2.7),
            &small,
            &st,
        );
    }
    n * bh + (n - 1.0) * ABILITY_GAP
}

/// One captioned field of the header's details box: value over a rule, caption under it.
fn detail(
    c: &mut Canvas,
    (x, y, w): (f32, f32, f32),
    (fid, tip, value): (&str, &str, &str),
    label: &str,
) {
    let t = Txt::new(c.s(7.6), Style::Sans, c.pal.ink);
    let base = y + c.s(9.0);
    c.text_field(fid, tip, (x, y, w, c.s(11.0)), base, value, &t);
    c.hline(x, x + w, y + c.s(11.5), c.pal.rule, 0.6);
    let text = fit_label(&label.to_uppercase(), LABEL_SIZE * c.k, w);
    c.label(x, y + c.s(17.5), Align::Start, &text);
}

/// The Classic header: a name box and a box of eight captioned details; returns the height.
pub(crate) fn header(c: &mut Canvas, d: &SheetData, (x, y, w): (f32, f32, f32)) -> f32 {
    let h = c.s(50.0);
    let gap = 8.0;
    let nw = (w * 0.34).max(60.0);
    rounded(c, (x, y, nw, h));
    let i = &d.identity;
    let nsize = crate::layout::grid::fit_size(Style::SerifBold, &i.name, c.s(17.0), 9.0, nw - 14.0);
    let base = y + h - c.s(15.0);
    c.group("H1", |c| {
        c.text_field(
            id::CHAR_NAME,
            "Character name",
            (x + 7.0, base - nsize, nw - 14.0, nsize * 1.3),
            base,
            &i.name,
            &Txt::new(nsize, Style::SerifBold, c.pal.ink),
        );
    });
    c.hline(x + 7.0, x + nw - 7.0, base + 3.0, c.pal.rule, 0.6);
    caption_start(c, (x + 7.0, base + c.s(9.5), nw - 14.0), "Character name");
    let dx = x + nw + gap;
    let dw = w - nw - gap;
    rounded(c, (dx, y, dw, h));
    let (race_id, race) = match &d.edition_fields {
        EditionFields::Y2014(f) => (id::RACE, f.race.as_str()),
        EditionFields::Y2024(f) => (id::SPECIES, f.species.as_str()),
    };
    let race_label = if race_id == id::RACE {
        "Race"
    } else {
        "Species"
    };
    let xp = i.experience.to_string();
    let size = i.size.clone().unwrap_or_default();
    let cells: [(&str, &str, &str, &str); 8] = [
        (
            id::CHAR_CLASS,
            "Class and level",
            &i.class_label,
            "Class & level",
        ),
        (
            id::CHAR_BACKGROUND,
            "Background",
            &i.background,
            "Background",
        ),
        (id::CHAR_PLAYER, "Player", &i.player, "Player name"),
        (id::CHAR_XP, "Experience points", &xp, "Experience"),
        (race_id, "Race or species", race, race_label),
        (id::CHAR_ALIGNMENT, "Alignment", &i.alignment, "Alignment"),
        (id::CHAR_SIZE, "Size", &size, "Size"),
        (id::CHAR_DEITY, "Deity", &i.deity, "Deity"),
    ];
    let pad = 7.0;
    let colw = [1.6, 1.0, 1.0, 1.0];
    let total: f32 = colw.iter().sum();
    let inner = dw - 2.0 * pad - 3.0 * gap;
    for (n, (fid, tip, value, label)) in cells.into_iter().enumerate() {
        let (col, row) = (n % 4, n / 4);
        let cx = dx + pad + colw[..col].iter().sum::<f32>() / total * inner + col as f32 * gap;
        let cw = colw[col] / total * inner;
        let cy = y + c.s(4.0) + row as f32 * c.s(22.0);
        detail(c, (cx, cy, cw), (fid, tip, value), label);
    }
    h
}

/// A caption in small capitals from `x`.
fn caption_start(c: &mut Canvas, (x, base, w): (f32, f32, f32), text: &str) {
    let label = fit_label(&text.to_uppercase(), LABEL_SIZE * c.k, w);
    c.label(x, base, Align::Start, &label);
}

/// A vertical rule in ink at Classic box weight.
pub(crate) trait VLine {
    fn vline_at(&mut self, x: f32, y0: f32, y1: f32);
}

impl VLine for Canvas {
    fn vline_at(&mut self, x: f32, y0: f32, y1: f32) {
        self.ops.push(crate::pdf::PageOp::Line {
            x1: x,
            y1: y0,
            x2: x,
            y2: y1,
            color: self.pal.ink,
            width: BOX_W,
        });
    }
}
