//! The full attack table of composed pages: name, hit / DC, damage, range and (2024) mastery,
//! each under its own column label. Every row is its own band between two rules: the same top
//! padding, then its lines, then the same bottom padding. Every cell's first line sits on the
//! row's one baseline; the notes (properties, off-hand damage, a cantrip's class) are a second
//! line under the range, and the row grows by that line only.
//! Labels take their short forms when a column is narrow, and values shrink to fit their own
//! column, so no cell runs into the next.

use super::labels::fit_label;
use crate::fonts::{text_width, Style};
use crate::layout::grid::{tracked_width, Align, Canvas, Txt, LABEL_SIZE, LEGIBLE_MIN};
use crate::layout::ATTACK_ROW;
use crate::model_ids as id;
use crate::model_types::{AttackRow, Edition, SheetData};

/// Width of the name cell.
const NAME_W: f32 = 100.0;
/// Right edge of the hit / DC column, from the table's left.
const BONUS_R: f32 = 134.0;
/// Width of the hit / DC cell.
const BONUS_W: f32 = 36.0;
/// Start of the damage column, from the table's left.
const DAMAGE_X: f32 = 142.0;
/// Start of the range column, from the table's left.
const RANGE_X: f32 = 226.0;
/// Space between two columns.
const COL_GAP: f32 = 4.0;
/// Widest the mastery column gets; the range keeps the rest.
const MASTERY_MAX_W: f32 = 64.0;
/// Size of the range, notes and mastery values.
const SMALL_PT: f32 = 6.0;
/// Baseline of every row's first line below the rule over it (the head's rule for the first row).
const FIRST_BASE: f32 = 10.5;
/// How far the second line (the notes under the range) sits below the first: the height a row
/// with notes grows by.
const NOTE_PITCH: f32 = 7.0;
/// Where the column labels sit below the head's top, and the rule under them.
const LABEL_BASE: f32 = 6.0;
const HEAD_RULE: f32 = 9.5;

/// Where the columns of a table `w` wide at `x` start and end.
#[derive(Debug, Clone, Copy)]
struct Cols {
    x: f32,
    end: f32,
    /// Start and width of the mastery column (2024 only).
    mastery: Option<(f32, f32)>,
}

impl Cols {
    fn new(x: f32, w: f32, d: &SheetData) -> Cols {
        let end = x + w;
        let mastery = (d.edition == Edition::Dnd2024).then(|| {
            // As wide as its label and its longest value; a narrow table gives it at most half the
            // room after the damage (the label then takes its short form).
            let label = tracked_width(Style::SansBold, "MASTERY", LABEL_SIZE) + 1.0;
            let widest = d
                .combat
                .attacks
                .iter()
                .filter_map(|a| a.mastery.as_deref())
                .map(|m| text_width(Style::Sans, m, SMALL_PT) + 2.0)
                .fold(label, f32::max);
            let mw = widest.min(MASTERY_MAX_W).min((end - x - RANGE_X) * 0.5);
            (end - mw, mw)
        });
        Cols { x, end, mastery }
    }

    fn range_x(&self) -> f32 {
        self.x + RANGE_X
    }

    /// Width of the range cell: up to the mastery column, or the table's end.
    fn range_w(&self) -> f32 {
        let stop = self.mastery.map_or(self.end, |(mx, _)| mx - COL_GAP);
        (stop - self.range_x()).max(1.0)
    }
}

/// The attack table head: the heading (`title`, none when `None`), the column labels and the
/// rule under them. Opens the `Table` group the rows go in (close it with `close_group`).
/// Returns the y of the first row.
pub(crate) fn head(
    c: &mut Canvas,
    (x, y, w): (f32, f32, f32),
    d: &SheetData,
    title: Option<&str>,
) -> f32 {
    let top = match title {
        Some(t) => c.heading(x, y, w, t, None),
        None => y,
    };
    let cols = Cols::new(x, w, d);
    let size = LABEL_SIZE * c.k;
    let hb = top + LABEL_BASE;
    c.open_group("Table");
    c.header_row(|c| {
        let name = fit_label("NAME", size, NAME_W - 2.0);
        c.label(x + 2.0, hb, Align::Start, &name);
        let hit = fit_label("HIT / DC", size, BONUS_W);
        c.label(x + BONUS_R, hb, Align::End, &hit);
        let dmg = fit_label("DAMAGE & TYPE", size, RANGE_X - DAMAGE_X - COL_GAP);
        c.label(x + DAMAGE_X, hb, Align::Start, &dmg);
        let range = fit_label("RANGE", size, cols.range_w());
        c.label(cols.range_x(), hb, Align::Start, &range);
        if let Some((mx, mw)) = cols.mastery {
            let m = fit_label("MASTERY", size, mw);
            c.label(mx, hb, Align::Start, &m);
        }
    });
    let line = top + HEAD_RULE;
    c.hline(x, x + w, line, c.pal.ink, 0.9);
    line
}

/// Attack row `i` (0-based; ids `atk.{i+1}.*`) at `y`, a `TR`. Returns the y below it.
pub(crate) fn row(c: &mut Canvas, (x, y, w): (f32, f32, f32), d: &SheetData, i: usize) -> f32 {
    let Some(a) = d.combat.attacks.get(i) else {
        return y;
    };
    let cols = Cols::new(x, w, d);
    let n = i + 1;
    let grow = if a.notes.is_empty() { 0.0 } else { NOTE_PITCH };
    let (b1, b2) = (y + FIRST_BASE, y + FIRST_BASE + grow);
    // One-line cells keep the row's height; each value is set on the row's baseline.
    let cell = |cx: f32, cw: f32| (cx, y + 1.0, cw, ATTACK_ROW - 2.0);
    c.open_group("TR");
    let bold = Txt::new(c.s(8.4), Style::SansBold, c.pal.ink);
    c.text_field(
        &id::atk(n, "name"),
        "Attack name",
        cell(x + 1.0, NAME_W),
        b1,
        &a.name,
        &bold,
    );
    c.text_field(
        &id::atk(n, "bonus"),
        "Attack bonus or save DC",
        cell(x + BONUS_R - BONUS_W, BONUS_W),
        b1,
        &a.bonus,
        &bold.align(Align::End),
    );
    let dt = Txt::new(c.s(8.0), Style::Sans, c.pal.ink);
    c.text_field(
        &id::atk(n, "damage"),
        "Damage",
        cell(x + DAMAGE_X - 1.0, RANGE_X - DAMAGE_X - COL_GAP + 1.0),
        b1,
        &a.damage,
        &dt,
    );
    small_cells(c, &cols, a, n, (b1, b2));
    let below = y + ATTACK_ROW + grow;
    c.hline(x, x + w, below, c.pal.rule, 0.5);
    c.close_group();
    below
}

/// The range and mastery on the row's baseline, and the notes under the range.
fn small_cells(c: &mut Canvas, cols: &Cols, a: &AttackRow, n: usize, (b1, b2): (f32, f32)) {
    let size = c.s(SMALL_PT);
    let st = Txt::new(size, Style::Sans, c.pal.ink2);
    // A one-line cell around baseline `base`.
    let line = |cx: f32, cw: f32, base: f32| (cx, base - size - 1.0, cw, size + 3.0);
    let (rx, rw) = (cols.range_x() - 1.0, cols.range_w() + 1.0);
    c.text_field(
        &id::atk(n, "range"),
        "Range",
        line(rx, rw, b1),
        b1,
        &a.range,
        &st,
    );
    if let Some((mx, mw)) = cols.mastery {
        let m = a.mastery.clone().unwrap_or_default();
        c.text_field(
            &id::atk(n, "mastery"),
            "Weapon mastery",
            line(mx - 1.0, mw + 1.0, b1),
            b1,
            &m,
            &st.colored(c.pal.ink),
        );
    }
    // The notes stay under the range; when they are longer than it, they run on under the
    // mastery column (the mastery has no second line).
    let room = if text_width(Style::Sans, &a.notes, size.max(LEGIBLE_MIN)) <= rw - 2.0 {
        rw
    } else {
        cols.end - rx
    };
    c.text_field(
        &id::atk(n, "notes"),
        "Attack notes",
        line(rx, room, b2),
        b2,
        &a.notes,
        &st,
    );
}
