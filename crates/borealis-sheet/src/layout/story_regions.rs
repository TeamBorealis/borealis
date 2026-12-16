//! Story write-in regions: which story field becomes which ruled region, per page.

use crate::layout::page_features::features_flow::{Piece, Region};
use crate::model_types::SheetData;

/// Text of a story id.
fn text_of(d: &SheetData, id: &str) -> String {
    let s = &d.story;
    match id {
        "story.traits" => &s.traits,
        "story.ideals" => &s.ideals,
        "story.bonds" => &s.bonds,
        "story.flaws" => &s.flaws,
        "story.trinket" => &s.trinket,
        "story.backstory" => &s.backstory,
        "story.organization" => &s.organization,
        "story.allies" => &s.allies,
        "story.treasure" => &s.treasure,
        "story.quest" => &s.quest,
        "story.additional_features" => &s.additional_features,
        "story.notes" => &s.notes,
        "xtra.companion" => &d.extras.companion_name,
        _ => return String::new(),
    }
    .clone()
}

/// A ruled region for story field `id`.
pub(crate) fn region(d: &SheetData, id: &str, title: &str, min_lines: usize, fill: bool) -> Piece {
    Piece::Region(Region {
        id: id.to_string(),
        tip: title.to_string(),
        title: title.to_string(),
        text: text_of(d, id),
        min_lines,
        fill,
    })
}
