//! Units: sections drawn as one piece (whole blocks, list sections, table heads and rows). Most
//! wrap today's section drawers on a rectangle; the arrangements today's sheet does not have
//! (a row of six ability cards, skills in columns, the slim header...) are drawn here.

use super::geom::translate;
use super::items::Dx;
use super::labels::fit_label;
use super::units_rows;
use crate::fonts::Style;
use crate::layout::abilities;
use crate::layout::chrome;
use crate::layout::grid::{Align, Canvas, Grid, Palette, Txt, LABEL_SIZE, MARGIN_X};
use crate::layout::lists;
use crate::layout::page_companion::score_boxes_in;
use crate::layout::page_features::features_flow::{
    self as flow, AppKind, Piece, PORTRAIT_H, PORTRAIT_W,
};
use crate::layout::page_features::{deity_row, features_gear, DEITY_H};
use crate::layout::vitals;
use crate::model_ids as id;
use crate::model_types::{EditionFields, SheetData, SkillData};
use crate::pdf::PageOp;
use crate::pdf_draw::{signed, Paint, Path};
use crate::pdf_form::{Mark, Shape};

/// Height of the full header block content (5 grid rows on Letter).
pub(crate) const FULL_HEADER_H: f32 = 54.0;
/// Height of the slim header (3 grid rows on Letter).
pub(crate) const SLIM_HEADER_H: f32 = 30.0;
/// Where today's header is drawn from: the grid top less the cap of the name, which rises
/// above it (the header block's box holds the whole name).
const HEADER_TOP: f32 = 37.0;
/// The ribbon starts this far above and beside the header block.
const RIBBON_OUTSET: (f32, f32) = (18.0, 16.0);
/// Image index placeholders, replaced by real images once a page is finished.
pub(crate) const PORTRAIT_SLOT: usize = usize::MAX;
pub(crate) const COMPANION_SLOT: usize = usize::MAX - 1;
/// Tallest basic spell block: a page body.
const BASIC_MAX_H: f32 = 700.0;
/// A column this tall is a page's (a continuation page, a full-page block): the basic rows are
/// drawn there even when some spells do not fit, as on the basic page.
const BASIC_PAGE_H: f32 = 450.0;
/// Space under the companion's portrait frame (today's companion page).
const COMPANION_PORTRAIT_GAP: f32 = 6.0;
/// Row height of composed skill, save and passive lists.
const LIST_ROW: f32 = 11.0;
/// Height of a mini ability card (row and grid arrangements).
const MINI_CARD_H: f32 = 52.0;
const MINI_GAP: f32 = 4.0;
/// Heading, coin boxes and column labels of the equipment summary.
const SUMMARY_HEAD: f32 = 17.5 + 25.0 + 8.0;

/// A section drawn as one.
#[derive(Debug, Clone)]
pub(crate) enum Unit {
    HeaderFull,
    HeaderSlim,
    /// Ability cards with saves and skills nested (2024 start column).
    AbilitiesNested,
    /// Ability cards with their save (2014: and the inspiration / proficiency / passive block).
    AbilitiesColumn,
    /// Small ability cards, `cols` per row.
    AbilitiesCards(usize),
    /// Saving throws in `cols` columns under `title`.
    Saves(Option<String>, usize),
    /// Today's 2014 skills card (rows fill the block).
    SkillsCard,
    /// Skills in `cols` columns under `title`, by name or by ability.
    Skills(Option<String>, usize, bool),
    Passives(Option<String>),
    Stats,
    Vitals,
    Conditions,
    Senses,
    Training,
    Deity,
    Mastery,
    Attunement,
    Coins,
    /// The equipment summary with coins (Classic: coins + list); the page of the full list.
    SummaryEquipment(Option<u32>),
    /// Features names-only: heading.
    NamesHead(Option<String>),
    /// One line of feature names and how many names it holds.
    NameLine(String, usize),
    Portrait(bool),
    /// A custom title over a kind that draws its own headings, or none (spec §7: every block can
    /// be renamed).
    Title(String),
    /// The companion's portrait frame at the head of its stat block (today's companion page).
    CompanionPortrait,
    /// The appearance fields beside the portrait frame (the picture goes in the frame).
    Appearance(AppKind),
    CompanionScores,
    AtkHead(Option<String>),
    AtkRow(usize),
    UseHead(Option<String>),
    UseRow(usize),
    SpellPooled,
    SpellHead(usize),
    SpellContHead(usize),
    SpellLevel {
        caster: usize,
        level: u32,
        cont: bool,
    },
    SpellRow {
        caster: usize,
        index: usize,
        level: u32,
    },
    SpellEmpty(usize),
    /// One caster (0-based) in the basic fixed rows (the basic spell page's layout): it takes
    /// the rest of its column.
    SpellBasic(usize),
    /// A caster's cast strip, slot tracker and pact slots (the slots block).
    Slots(usize),
    /// A short list of spell names of one level (the by-level arrangement).
    SpellNames {
        level: u32,
        names: Vec<String>,
    },
}

impl Unit {
    /// Heads stay with what follows them.
    pub fn keeps_next(&self) -> bool {
        self.is_head()
    }

    /// A head or band that prints nothing on its own.
    pub fn is_head(&self) -> bool {
        matches!(
            self,
            Unit::AtkHead(_)
                | Unit::UseHead(_)
                | Unit::SpellHead(_)
                | Unit::SpellContHead(_)
                | Unit::SpellLevel { .. }
                | Unit::NamesHead(_)
                | Unit::Title(_)
        )
    }

    /// Content entries shown.
    pub fn entries(&self) -> usize {
        match self {
            Unit::NameLine(_, n) => *n,
            Unit::SpellNames { names, .. } => names.len(),
            u if u.is_head() => 0,
            _ => 1,
        }
    }
}

/// Draw `u`; returns the height used.
pub(crate) fn draw(dx: &mut Dx, u: &Unit, (x, y, w): (f32, f32, f32), avail: f32) -> f32 {
    match u {
        Unit::HeaderFull => return header_full(dx, (x, y, w)),
        Unit::Deity => {
            let k = dx.cx.c.k;
            deity_row(&mut dx.cx, (x, y, w));
            return DEITY_H * k;
        }
        Unit::Attunement => return features_gear::attunement(&mut dx.cx, (x, y, w)) - y,
        Unit::Appearance(kind) => return appearance(dx, *kind, (x, y, w)),
        Unit::SpellBasic(i) => return spell_basic(dx, *i, (x, y, w), avail),
        Unit::Coins => {
            let below = features_gear::coins(&mut dx.cx, (x, y, w));
            return features_gear::carry(&mut dx.cx, (x, below, w)) - y;
        }
        Unit::AtkHead(_)
        | Unit::AtkRow(_)
        | Unit::UseHead(_)
        | Unit::UseRow(_)
        | Unit::SpellPooled
        | Unit::SpellHead(_)
        | Unit::SpellContHead(_)
        | Unit::SpellLevel { .. }
        | Unit::SpellRow { .. }
        | Unit::SpellEmpty(_)
        | Unit::Slots(_)
        | Unit::SpellNames { .. } => return units_rows::draw(dx, u, (x, y, w), avail),
        _ => {}
    }
    let d = dx.env.d;
    let look = (dx.env.o.lopts.swap_ability_positions, dx.env.o.lopts.ink);
    let c = &mut *dx.cx.c;
    match u {
        Unit::HeaderSlim => header_slim(c, d, (x, y, w)),
        Unit::AbilitiesNested => abilities::column_nested(c, (x, y, w), y + avail, d, look) - y,
        Unit::AbilitiesColumn => {
            let below = abilities::cards_2014(c, (x, y, w), d, look);
            let below = if d.edition == crate::model_types::Edition::Dnd2014 {
                abilities::core_block_2014(c, (x, below, w), d)
            } else {
                below
            };
            below - y
        }
        Unit::AbilitiesCards(cols) => mini_cards(c, d, (x, y, w), *cols, look.0),
        Unit::Saves(title, cols) => saves(c, d, (x, y, w), title.as_deref(), *cols),
        Unit::SkillsCard => abilities::skills_2014(c, (x, y, w), y + avail, d) - y,
        Unit::Skills(title, cols, by_ability) => {
            skills(c, d, (x, y, w), title.as_deref(), (*cols, *by_ability))
        }
        Unit::Passives(title) => passives(c, d, (x, y, w), title.as_deref()),
        Unit::Stats => vitals::strip(c, (x, y, w), d),
        Unit::Vitals => vitals::vitals(c, (x, y, w), d),
        Unit::Conditions => lists::conditions(c, (x, y, w), d) - y,
        Unit::Senses => lists::senses(c, (x, y, w), d) - y,
        Unit::Training => lists::training(c, (x, y, w), d) - y,
        Unit::Mastery => lists::mastery_chips(c, (x, y + 3.0, w), d) - y,
        Unit::SummaryEquipment(page) => summary_equipment(c, d, (x, y, w), avail, *page),
        Unit::NamesHead(Some(t)) => c.heading(x, y, w, t, Some("full text on the next pages")) - y,
        Unit::NamesHead(None) => 0.0,
        Unit::NameLine(text, _) => {
            let t = Txt::new(c.s(7.2), Style::Sans, c.pal.ink);
            c.put(x, y + 6.0, &t.within(w), text);
            c.s(9.4)
        }
        Unit::Portrait(companion) => {
            let h = avail.min(PORTRAIT_H.max(w * 1.3)).max(20.0);
            portrait(c, (x, y, w, h), *companion)
        }
        Unit::Title(t) => c.heading(x, y, w, t, None) - y,
        Unit::CompanionPortrait => {
            let h = avail.clamp(20.0, PORTRAIT_H);
            portrait(c, (x, y, w.min(PORTRAIT_W), h), true) + COMPANION_PORTRAIT_GAP
        }
        Unit::CompanionScores => companion_scores(c, d, (x, y, w), look),
        _ => 0.0,
    }
}

/// One caster's basic fixed rows, filling the rest of the column (at most a page body). Rows
/// that cannot hold every spell there are drawn at the height that does, so the caster moves on
/// to the next block or the continuation page; in a column of a page's height they are drawn
/// anyway and say how many spells are not shown, as on the basic page.
fn spell_basic(dx: &mut Dx, i: usize, (x, y, w): (f32, f32, f32), avail: f32) -> f32 {
    use crate::layout::page_legacy_spells::{caster_block, caster_fits};
    let env = dx.env;
    let Some(caster) = env.d.spellcasting.casters.get(i) else {
        return 0.0;
    };
    let include = env.o.include_unprepared;
    let c = &mut *dx.cx.c;
    let room = avail.min(BASIC_MAX_H);
    let h = if caster_fits(c, caster, include, room) || room >= BASIC_PAGE_H {
        room
    } else {
        // The smallest height that holds every spell (the fit is monotone in the height).
        let (mut lo, mut hi) = (room, BASIC_MAX_H);
        if !caster_fits(c, caster, include, hi) {
            lo = hi;
        }
        while hi - lo > 1.0 {
            let mid = (lo + hi) / 2.0;
            if caster_fits(c, caster, include, mid) {
                hi = mid;
            } else {
                lo = mid;
            }
        }
        hi
    };
    caster_block(c, (x, y, w, y + h), (i + 1, caster), include);
    h
}

/// The ribbon (header band) box of a full header drawn at `(x, y, w)`: today's ribbon outset.
pub(crate) fn ribbon_box((x, y, w): (f32, f32, f32)) -> (f32, f32, f32) {
    let (ox, oy) = RIBBON_OUTSET;
    let oy = oy - (40.0 - HEADER_TOP);
    (x - ox, y - oy, w + 2.0 * ox)
}

/// Today's full header (name, identity line, meta cells, divider) moved into `(x, y, w)`, over
/// the aurora ribbon.
fn header_full(dx: &mut Dx, (x, y, w): (f32, f32, f32)) -> f32 {
    let ink = dx.env.o.lopts.ink;
    let page_h = dx.env.o.lopts.paper.points().1;
    let c = &mut *dx.cx.c;
    // A design draws its own band with the page art (see `ribbon_box`).
    if dx.env.o.art.is_none() {
        c.artifact(|c| chrome::ribbon(c, ink, ribbon_box((x, y, w))));
    }
    let g = Grid {
        w: w + 2.0 * MARGIN_X,
        h: page_h,
        ..Grid::new(dx.env.o.lopts.paper)
    };
    let mut sub = Canvas::new(Palette::new(ink), false, g.w - MARGIN_X);
    chrome::header(&mut sub, &g, dx.env.d);
    translate(&mut sub.ops, x - MARGIN_X, y - HEADER_TOP);
    c.ops.extend(sub.ops);
    FULL_HEADER_H
}

/// The appearance section with the portrait placeholder in its frame.
fn appearance(dx: &mut Dx, kind: AppKind, (x, y, w): (f32, f32, f32)) -> f32 {
    let k = dx.cx.c.k;
    let piece = Piece::Appearance(kind);
    let h = flow::height(&piece, k, w);
    flow::draw(&mut dx.cx, &piece, (x, y, w), h);
    let top = y + dx.cx.c.s(17.5);
    dx.cx.c.push(PageOp::Image {
        x,
        y: top,
        w: PORTRAIT_W,
        h: PORTRAIT_H,
        index: PORTRAIT_SLOT,
        alt: "Character portrait",
    });
    h
}

/// The slim header: name, the class and origin line, and the rules edition.
fn header_slim(c: &mut Canvas, d: &SheetData, (x, y, w): (f32, f32, f32)) -> f32 {
    let ink = c.pal.ink;
    let edition = match d.edition {
        crate::model_types::Edition::Dnd2014 => "2014 rules",
        crate::model_types::Edition::Dnd2024 => "2024 rules",
    };
    let et = Txt::new(7.0, Style::SerifBold, c.pal.teal).align(Align::End);
    let ew = c.put(x + w, y + 12.0, &et, edition);
    let name_w = (w - ew - 12.0).max(10.0);
    let nt = Txt::new(14.0, Style::SerifBold, ink).within(name_w);
    c.leaf("H1", None, |c| c.put(x, y + 13.0, &nt, &d.identity.name));
    let origin = match &d.edition_fields {
        EditionFields::Y2014(f) => f.race.clone(),
        EditionFields::Y2024(f) => f.species.clone(),
    };
    let line: Vec<&str> = [
        d.identity.class_label.as_str(),
        origin.as_str(),
        d.identity.background.as_str(),
    ]
    .into_iter()
    .filter(|s| !s.trim().is_empty())
    .collect();
    let it = Txt::new(7.4, Style::Sans, c.pal.ink2).within(w);
    c.put(x, y + 24.0, &it, &line.join(" \u{b7} "));
    c.hline(x, x + w, y + SLIM_HEADER_H - 2.0, c.pal.rule, 0.6);
    SLIM_HEADER_H
}

/// Six small ability cards, `cols` per row: abbreviation, the big number, the other number and
/// the saving throw.
fn mini_cards(
    c: &mut Canvas,
    d: &SheetData,
    (x, y, w): (f32, f32, f32),
    cols: usize,
    swap: bool,
) -> f32 {
    let cols = cols.max(1);
    let cw = (w - MINI_GAP * (cols - 1) as f32) / cols as f32;
    let rows = d.abilities.len().div_ceil(cols);
    for (i, a) in d.abilities.iter().enumerate() {
        let (col, row) = (i % cols, i / cols);
        let cx = x + col as f32 * (cw + MINI_GAP);
        let cy = y + row as f32 * (MINI_CARD_H + MINI_GAP);
        c.card((cx, cy, cw, MINI_CARD_H), 4.0, None);
        let label = fit_label(&a.key.to_uppercase(), LABEL_SIZE * c.k, cw - 6.0);
        c.label(cx + cw / 2.0, cy + 8.0, Align::Center, &label);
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
        let bt = Txt::new(c.s(16.0), Style::SerifBold, c.pal.ink).align(Align::Center);
        c.text_field(
            &big_id,
            &a.name,
            (cx + 3.0, cy + 10.0, cw - 6.0, 18.0),
            cy + 24.0,
            &big,
            &bt,
        );
        let st = Txt::new(c.s(8.0), Style::SerifBold, c.pal.ink).align(Align::Center);
        let pill = (cx + cw / 2.0 - 13.0, cy + 29.0, 26.0, 10.0);
        c.path(
            Path::rounded_rect(pill.0, pill.1, pill.2, pill.3, 5.0),
            Paint::stroke(c.pal.gold, 0.7),
        );
        c.text_field(&small_id, &a.name, pill, cy + 36.6, &small, &st);
        let base = cy + 47.5;
        c.check(
            &id::save_prof(a.key),
            &format!("{} saving throw proficiency", a.name),
            (cx + 4.0, base - 5.6, 5.6),
            Shape::Circle,
            Mark::Fill,
            a.save_proficient,
            true,
        );
        let sl = fit_label("SAVE", LABEL_SIZE * c.k, cw - 40.0);
        c.label(cx + 12.0, base, Align::Start, &sl);
        let vt = Txt::new(c.s(7.4), Style::SansBold, c.pal.ink).align(Align::End);
        c.text_field(
            &id::save(a.key),
            &format!("{} saving throw", a.name),
            (cx + cw - 26.0, base - 7.5, 22.0, 10.0),
            base,
            &signed(i64::from(a.save)),
            &vt,
        );
    }
    rows as f32 * (MINI_CARD_H + MINI_GAP) - MINI_GAP
}

/// Draws row `i` of a list in its rect at a row height.
type RowFn<'a> = dyn FnMut(&mut Canvas, usize, (f32, f32, f32), f32) + 'a;

/// Rows in `cols` columns: `n` rows drawn by `row(i, rect)`; returns the height used.
fn in_columns(
    c: &mut Canvas,
    (x, y, w): (f32, f32, f32),
    n: usize,
    cols: usize,
    row: &mut RowFn,
) -> f32 {
    let cols = cols.max(1);
    let gap = 8.0;
    let cw = (w - gap * (cols - 1) as f32) / cols as f32;
    let per = n.div_ceil(cols).max(1);
    let rh = c.s(LIST_ROW);
    c.open_group("L");
    for i in 0..n {
        let (col, r) = (i / per, i % per);
        let rx = x + col as f32 * (cw + gap);
        c.group("LI", |c| row(c, i, (rx, y + r as f32 * rh, cw), rh));
    }
    c.close_group();
    per as f32 * rh
}

fn heading(c: &mut Canvas, (x, y, w): (f32, f32, f32), title: Option<&str>) -> f32 {
    match title {
        Some(t) => c.heading(x, y, w, t, None),
        None => y,
    }
}

fn saves(
    c: &mut Canvas,
    d: &SheetData,
    (x, y, w): (f32, f32, f32),
    title: Option<&str>,
    cols: usize,
) -> f32 {
    let top = heading(c, (x, y, w), title);
    let h = in_columns(
        c,
        (x, top, w),
        d.abilities.len(),
        cols,
        &mut |c, i, r, rh| {
            abilities::save_line(c, r, rh, &d.abilities[i]);
        },
    );
    top + h - y
}

fn skills(
    c: &mut Canvas,
    d: &SheetData,
    (x, y, w): (f32, f32, f32),
    title: Option<&str>,
    (cols, by_ability): (usize, bool),
) -> f32 {
    let top = heading(c, (x, y, w), title);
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
    let h = in_columns(c, (x, top, w), list.len(), cols, &mut |c, i, r, rh| {
        let hint = abilities::ability_tag(list[i].ability);
        abilities::skill_line(c, r, rh, list[i], Some(&hint));
    });
    abilities::rows_legend(c, x + 2.0, top + h + 7.0);
    top + h + 10.0 - y
}

fn passives(c: &mut Canvas, d: &SheetData, (x, y, w): (f32, f32, f32), title: Option<&str>) -> f32 {
    let top = heading(c, (x, y, w), title);
    let rh = c.s(LIST_ROW);
    let t = Txt::new(c.s(7.4), Style::Sans, c.pal.ink);
    let vt = Txt::new(c.s(7.4), Style::SansBold, c.pal.ink).align(Align::End);
    let mut row = top;
    for p in &d.passives {
        let base = row + rh * 0.7;
        c.put(x + 2.0, base, &t.within((w - 34.0).max(10.0)), &p.label);
        c.text_field(
            &id::passive(&p.key),
            &p.label,
            (x + w - 30.0, row, 28.0, rh),
            base,
            &p.value.to_string(),
            &vt,
        );
        row += rh;
        c.hline(x, x + w, row, c.pal.rule, 0.4);
    }
    row - y
}

/// The summary list fills the room below its head; `page` is where the full list is.
fn summary_equipment(
    c: &mut Canvas,
    d: &SheetData,
    (x, y, w): (f32, f32, f32),
    avail: f32,
    page: Option<u32>,
) -> f32 {
    use crate::layout::p1_band::{summary_equipment as draw, summary_rows};
    use crate::layout::page_features::features_flow::PITCH;
    let k = c.k;
    let pitch = PITCH * k;
    let rows = summary_rows(avail - SUMMARY_HEAD * k, k, pitch).max(1);
    let more = |hidden: usize| match page {
        Some(p) => format!("+{hidden} more on page {p}"),
        None => format!("+{hidden} more"),
    };
    draw(c, d, (x, y, w), (rows, pitch), &more);
    SUMMARY_HEAD * k + rows as f32 * pitch
}

/// The portrait box: contained in the block, never cropped (the picture goes in once the page
/// is finished).
fn portrait(c: &mut Canvas, (x, y, w, h): (f32, f32, f32, f32), companion: bool) -> f32 {
    c.artifact(|c| c.card((x, y, w, h), 3.0, None));
    let alt = if companion {
        "Companion portrait"
    } else {
        "Character portrait"
    };
    c.push(PageOp::Image {
        x,
        y,
        w,
        h,
        index: if companion {
            COMPANION_SLOT
        } else {
            PORTRAIT_SLOT
        },
        alt,
    });
    h
}

fn companion_scores(
    c: &mut Canvas,
    d: &SheetData,
    (x, y, w): (f32, f32, f32),
    look: (bool, bool),
) -> f32 {
    let Some(comp) = &d.extras.companion else {
        return 0.0;
    };
    let gap = 14.0;
    let cw = (w - gap) / 2.0;
    score_boxes_in(c, [(x, cw), (x + cw + gap, cw)], look, comp.abilities, y) - y
}
