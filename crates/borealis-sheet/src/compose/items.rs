//! Flow items: the pieces a block's content is made of. A whole block is one item; a list is a
//! head plus rows; features, gear and story reuse the pieces of today's page flow
//! ([`Piece`]). Items know their height, whether they fit a width, how to draw, and how a queue
//! resumes in a new block or column (a repeated table head, "Feats (continued)").

use super::geom;
use super::units::{self, Unit};
use super::Env;
use crate::layout::grid::{Canvas, Palette};
use crate::layout::page_features::features_flow::{self as flow, continued, Cx, DetailRef, Piece};
use crate::layout::page_features::features_text::Ids;
use std::collections::VecDeque;

/// Write-in filler that takes the room left in a block; it never continues elsewhere.
#[derive(Debug, Clone)]
pub(crate) enum Filler {
    /// Blank attack rows up to the table's minimum.
    AttackRows(usize),
    /// Blank equipment rows down to the block bottom.
    EquipRows,
    /// Ruled notes lines (with an optional heading) down to the block bottom.
    /// Ruled notes lines under an optional title; `true`: no line below the room (a Classic
    /// caption sits under it).
    Notes(Option<String>, bool),
    /// Vertical space.
    Gap(f32),
}

/// One flow item.
#[derive(Debug, Clone)]
pub(crate) enum Item {
    /// A piece of the features, gear and story flow.
    P(Piece),
    /// A unit drawn as one, never split.
    U(Unit),
    /// Filler.
    F(Filler),
}

/// The structure group a table row belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Table {
    None,
    Attacks,
    Uses,
    Spells,
    Equipment,
}

impl Item {
    /// The table this item is a row of (`None` for anything else).
    pub fn row_of(&self) -> Table {
        match self {
            Item::U(Unit::AtkRow(..)) => Table::Attacks,
            Item::U(Unit::UseRow(..)) => Table::Uses,
            Item::U(
                Unit::SpellRow { .. }
                | Unit::SpellLevel { .. }
                | Unit::ClassicLevel { .. }
                | Unit::ClassicSpell { .. },
            ) => Table::Spells,
            Item::P(Piece::EquipRow(_)) => Table::Equipment,
            _ => Table::None,
        }
    }

    /// The table this item opens (a head).
    pub fn opens(&self) -> Table {
        match self {
            Item::U(Unit::AtkHead(..)) => Table::Attacks,
            Item::U(Unit::UseHead(..)) => Table::Uses,
            Item::U(Unit::SpellHead(..) | Unit::SpellContHead(_)) => Table::Spells,
            Item::P(Piece::EquipHead { .. }) => Table::Equipment,
            _ => Table::None,
        }
    }

    /// Headings and table heads stay with the item after them.
    pub fn keeps_next(&self) -> bool {
        match self {
            Item::P(p) => matches!(p, Piece::Heading { .. } | Piece::EquipHead { .. }),
            Item::U(u) => u.keeps_next(),
            Item::F(_) => false,
        }
    }

    /// How many content entries this item shows (rows, features, sections), for the reports.
    pub fn entries(&self) -> usize {
        match self {
            Item::P(Piece::Feature(f)) => usize::from(!f.cont && !f.after_table),
            Item::P(Piece::Region(_) | Piece::EquipRow(_) | Piece::Appearance(_)) => 1,
            Item::P(_) | Item::F(_) => 0,
            Item::U(u) => u.entries(),
        }
    }
}

/// Everything drawing an item needs: today's flow context plus the composition environment.
pub(crate) struct Dx<'a, 'e> {
    pub cx: Cx<'a>,
    pub env: &'e Env<'e>,
    /// Room held back at this column's foot (for a "continued on page N" mark) that the next
    /// column has: a kept-together group taller than this column's room, but not by more than
    /// this, moves on instead of splitting here (#109).
    pub held_back: f32,
}

/// Measured size of an item at a width.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Measure {
    /// How far the cursor moves (trailing gaps included).
    pub h: f32,
    /// How far below the top the drawing reaches (what must fit the room).
    pub ink: f32,
    /// Everything drawn stays inside the width.
    pub fits_w: bool,
}

/// Scratch state for a dry run.
pub(crate) struct Scratch {
    pub c: Canvas,
    pub ids: Ids,
    pub refs: Vec<DetailRef>,
    pub landed: Vec<(usize, usize)>,
}

impl Scratch {
    pub fn new(env: &Env, k: f32) -> Scratch {
        let mut c = Canvas::new(Palette::new(env.o.lopts.ink), f32::MAX);
        c.k = k;
        Scratch {
            c,
            ids: Ids::default(),
            refs: Vec::new(),
            landed: Vec::new(),
        }
    }

    pub fn dx<'a, 'e: 'a>(&'a mut self, env: &'e Env<'e>) -> Dx<'a, 'e> {
        Dx {
            cx: Cx {
                c: &mut self.c,
                ids: &mut self.ids,
                d: env.d,
                ordinal: 1,
                page_idx: 0,
                refs: &mut self.refs,
                landed: &mut self.landed,
            },
            env,
            held_back: 0.0,
        }
    }
}

/// Height of `item` at scale `k` and width `w`, `avail` points of room below it, and whether it
/// fits that width.
pub(crate) fn measure(env: &Env, item: &Item, k: f32, w: f32, avail: f32) -> Measure {
    match item {
        Item::P(p @ (Piece::Feature(_) | Piece::Region(_))) => {
            let h = flow::height(p, k, w);
            Measure {
                h,
                ink: h,
                fits_w: w >= MIN_TEXT_W,
            }
        }
        Item::F(f) => Measure {
            h: filler_min(f, k),
            ink: 0.0,
            fits_w: true,
        },
        _ => {
            let mut s = Scratch::new(env, k);
            let h = {
                let mut dx = s.dx(env);
                draw(&mut dx, item, (0.0, 0.0, w), avail, false)
            };
            match geom::bounds(&s.c.ops) {
                Ok(Some(b)) => Measure {
                    h,
                    ink: b.y1.max(0.0),
                    fits_w: b.within(&geom::Bounds::rect(0.0, f32::MIN / 4.0, w, f32::MAX)),
                },
                Ok(None) => Measure {
                    h,
                    ink: 0.0,
                    fits_w: true,
                },
                Err(()) => Measure {
                    h,
                    ink: h,
                    fits_w: false,
                },
            }
        }
    }
}

/// Narrowest column wrapped text is set in.
const MIN_TEXT_W: f32 = 40.0;

fn filler_min(f: &Filler, k: f32) -> f32 {
    match f {
        Filler::Gap(g) => *g,
        Filler::AttackRows(_) | Filler::EquipRows | Filler::Notes(..) => 0.0 * k,
    }
}

/// Pitch of ruled notes lines (as `layout::notes_to` draws them).
const NOTES_PITCH: f32 = 11.0;

/// Draw `item` at `(x, y)` in width `w` with `avail` points below; `last` marks the last item
/// of its queue (a growing region fills the room). Returns the height used.
pub(crate) fn draw(
    dx: &mut Dx,
    item: &Item,
    (x, y, w): (f32, f32, f32),
    avail: f32,
    last: bool,
) -> f32 {
    let k = dx.cx.c.k;
    match item {
        Item::P(p) => {
            let h = flow::height(p, k, w);
            let grow = matches!(p, Piece::Region(r) if r.fill) && last;
            // An empty write-in area squeezes into the room left (the pour checked a line fits).
            let empty = matches!(p, Piece::Region(r) if r.text.trim().is_empty());
            let h = match (grow, empty) {
                (true, true) => avail.max(0.0),
                (true, false) => avail.max(h),
                _ => h,
            };
            flow::draw(&mut dx.cx, p, (x, y, w), h);
            h
        }
        Item::U(u) => units::draw(dx, u, (x, y, w), avail),
        Item::F(f) => draw_filler(dx, f, (x, y, w), avail),
    }
}

fn draw_filler(dx: &mut Dx, f: &Filler, (x, y, w): (f32, f32, f32), avail: f32) -> f32 {
    let c = &mut *dx.cx.c;
    match f {
        Filler::Gap(g) => g.min(avail.max(0.0)),
        Filler::AttackRows(n) => {
            let row = crate::layout::ATTACK_ROW;
            let fit = ((avail / row).floor().max(0.0) as usize).min(*n);
            for i in 1..=fit {
                c.hline(x, x + w, y + row * i as f32, c.pal.rule, 0.5);
            }
            row * fit as f32
        }
        Filler::EquipRows => {
            flow::blank_rows(c, (x, y, w), y + avail);
            avail.max(0.0)
        }
        // The lines stop inside the block (a Classic frame keeps half a line clear at its foot).
        Filler::Notes(title, true) => {
            let bottom = y + avail - c.s(NOTES_PITCH) * 0.5;
            crate::layout::notes_to(c, (x, y, w), bottom, title.as_deref());
            avail.max(0.0)
        }
        Filler::Notes(title, false) => {
            crate::layout::notes_within(c, (x, y, w), y + avail, title.as_deref());
            avail.max(0.0)
        }
    }
}

/// Prepare a queue to resume at the top of a new block or column: a table continues under its
/// column labels, a feature group under "Group (continued)", a caster's spells under its
/// continued head and the level's "(cont.)" band, a Classic spell list under its level box
/// marked "continued".
pub(crate) fn restart(q: &mut VecDeque<Item>) {
    let front = match q.front() {
        Some(f) => f.clone(),
        None => return,
    };
    match front {
        Item::P(Piece::EquipRow(_)) => q.push_front(Item::P(Piece::EquipHead {
            title: "Equipment (continued)".to_string(),
            hint: None,
        })),
        Item::P(Piece::Feature(f)) if !f.group.is_empty() => {
            q.push_front(Item::P(Piece::Heading {
                title: continued(&f.group),
                hint: None,
            }));
        }
        Item::P(Piece::Table(t)) if !t.group.is_empty() => {
            q.push_front(Item::P(Piece::Heading {
                title: continued(&t.group),
                hint: None,
            }));
        }
        Item::U(Unit::AtkRow(_, style)) => q.push_front(Item::U(Unit::AtkHead(None, style))),
        Item::U(Unit::UseRow(list, _)) => q.push_front(Item::U(Unit::UseHead(list, None))),
        Item::U(Unit::SpellRow { caster, level, .. }) => {
            q.push_front(Item::U(Unit::SpellLevel {
                caster,
                level,
                cont: true,
            }));
            q.push_front(Item::U(Unit::SpellContHead(caster)));
        }
        Item::U(Unit::ClassicSpell { caster, level, .. }) => {
            q.push_front(Item::U(Unit::ClassicLevel {
                caster,
                level,
                cont: true,
            }));
        }
        Item::U(Unit::SpellLevel { caster, .. } | Unit::SpellEmpty(caster)) => {
            q.push_front(Item::U(Unit::SpellContHead(caster)));
        }
        _ => {}
    }
}

/// Content entries left in a queue (fillers and heads do not count).
pub(crate) fn entries(q: &VecDeque<Item>) -> usize {
    q.iter().map(Item::entries).sum()
}

/// Whether a queue holds nothing that must print (only fillers and heads are left).
pub(crate) fn is_spent(q: &VecDeque<Item>) -> bool {
    q.iter().all(|i| match i {
        Item::F(_) => true,
        Item::P(Piece::Heading { .. } | Piece::EquipHead { .. }) => true,
        Item::P(Piece::Region(r)) => r.text.trim().is_empty(),
        Item::U(u) => u.is_head(),
        Item::P(_) => false,
    })
}
