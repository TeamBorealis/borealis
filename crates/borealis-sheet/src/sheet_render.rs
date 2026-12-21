//! What every composed sheet starts from: the layout options of the sheet options, the
//! character's portrait bytes and the sheet model with the app's companion.

use crate::layout::LayoutOptions;
use crate::model_types::SheetData;
use crate::{base64, sheet_data_for, SheetContent, SheetOptions, SheetTheme};
use borealis_character::{Character, Portrait};
use borealis_engine::CharacterSnapshot;

/// Document language until the UI locale reaches the renderer.
const DEFAULT_LANG: &str = "en";

pub(crate) fn layout_options(options: &SheetOptions) -> LayoutOptions {
    LayoutOptions {
        paper: options.paper,
        ink: options.theme == SheetTheme::Ink,
        fillable: options.form_fillable,
        swap_ability_positions: options.swap_ability_positions,
        lang: DEFAULT_LANG.to_string(),
    }
}

/// The allow-listed image MIME type matching the magic bytes, if any.
fn sniff_mime(bytes: &[u8]) -> Option<&'static str> {
    match bytes {
        [0xFF, 0xD8, 0xFF, ..] => Some("image/jpeg"),
        [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, ..] => Some("image/png"),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => Some("image/webp"),
        [b'G', b'I', b'F', b'8', b'7' | b'9', b'a', ..] => Some("image/gif"),
        _ => None,
    }
}

/// Decoded portrait bytes with their sniffed MIME type (`None` when absent or unsupported).
pub(crate) fn portrait_bytes(portrait: Option<&Portrait>) -> Option<(&'static str, Vec<u8>)> {
    let p = portrait?;
    let bytes = base64::decode(&p.data_base64)?;
    let mime = sniff_mime(&bytes)?;
    Some((mime, bytes))
}

/// The sheet model with the companion stat block the app supplied.
pub(crate) fn data_with_companion(
    character: &Character,
    snapshot: &CharacterSnapshot,
    options: &SheetOptions,
    content: &SheetContent,
) -> SheetData {
    let mut data = sheet_data_for(character, snapshot, &content.spell_facts, options.edition);
    if options.fold_feature_upgrades {
        let features = std::mem::take(&mut data.features);
        data.features = crate::feature_fold::fold_feature_upgrades(features, snapshot);
    }
    data.extras.companions = content
        .companions
        .iter()
        .map(|c| crate::model_types::CompanionData {
            sheet: c.sheet.clone(),
            has_portrait: c.portrait.is_some(),
        })
        .collect();
    data
}
