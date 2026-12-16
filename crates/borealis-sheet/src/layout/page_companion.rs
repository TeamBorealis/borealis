//! Companion block (S6): the companion creature's stat block, poured into ruled columns, and its
//! score boxes. Printed when the app supplied a stat block (`SheetData::extras.companion`) or a
//! portrait (`has_companion_portrait`).

use crate::layout::abilities::{header_with_ids, CardIds, HEADER_CARD_H};
use crate::layout::grid::Canvas;
use crate::layout::page_features::features_flow::{Piece, Region};
use crate::model_types::{AbilityData, SheetData};
use crate::CompanionSheet;
use std::collections::VecDeque;

/// Smallest ruled area of a section, in lines.
const MIN_LINES: usize = 2;

/// The statistics, saving throws and skills go in the left column, the creature's traits, actions and
/// reactions in the right one.
pub(crate) fn queues(data: &SheetData) -> (VecDeque<Piece>, VecDeque<Piece>) {
    let mut left = VecDeque::new();
    let mut right = VecDeque::new();
    let Some(companion) = &data.extras.companion else {
        return (left, right);
    };
    for (id, title, text) in companion.regions_for(false) {
        let piece = Piece::Region(Region {
            id: id.to_string(),
            tip: title.to_string(),
            title: title.to_string(),
            text,
            min_lines: MIN_LINES,
            fill: false,
        });
        if CompanionSheet::in_left_column(id) {
            left.push_back(piece);
        } else {
            right.push_back(piece);
        }
    }
    (left, right)
}

/// Gap between the score boxes, in points.
const BOX_GAP: f32 = 5.0;
/// Space between the score boxes and the text columns below them.
const BOXES_BELOW: f32 = 6.0;
/// Key and name of the six abilities in card order.
pub(crate) const ABILITIES: [(&str, &str); 6] = [
    ("str", "Strength"),
    ("dex", "Dexterity"),
    ("con", "Constitution"),
    ("int", "Intelligence"),
    ("wis", "Wisdom"),
    ("cha", "Charisma"),
];

/// [`score_boxes`] in the two columns `cols`; `look` is (swap ability positions, ink).
pub(crate) fn score_boxes_in(
    c: &mut Canvas,
    cols: [(f32, f32); 2],
    look: (bool, bool),
    scores: [i32; 6],
    top: f32,
) -> f32 {
    let mut y = top;
    for row in 0..3 {
        for (col, &(x, w)) in cols.iter().enumerate() {
            let i = row * 2 + col;
            let (key, name) = ABILITIES[i];
            let score = scores[i];
            let a = AbilityData {
                key,
                name: name.to_string(),
                score,
                modifier: (score - 10).div_euclid(2),
                save: 0,
                save_proficient: false,
            };
            c.card((x, y, w, HEADER_CARD_H), 5.0, Some(c.pal.paper));
            let ids = CardIds {
                score: format!("companion.{key}.score"),
                modifier: format!("companion.{key}.mod"),
            };
            header_with_ids(c, (x, y, w), &a, look, &ids);
        }
        y += HEADER_CARD_H + BOX_GAP;
    }
    y - BOX_GAP + BOXES_BELOW
}
