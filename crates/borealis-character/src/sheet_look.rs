//! #87: how a character's sheet looks (`details.sheetDesign`, `details.sheetArt`).
//!
//! Both fields are optional and read leniently: a hand-edited or damaged value never stops the
//! character from loading, it just reads as absent (the general design, the app's art default).

use serde::{Deserialize, Deserializer};
use serde_json::Value;

/// Stored value of the general Borealis design (what an absent field means).
pub const DESIGN_BOREALIS: &str = "borealis";
/// Stored value of Auto (highest class).
pub const DESIGN_AUTO: &str = "auto";
/// Highest art amount.
pub const MAX_SHEET_ART: u8 = 100;
/// Longest design id kept; a longer string reads as absent.
pub const MAX_DESIGN_CHARS: usize = 128;

/// The design value of `details.sheetDesign`: a non-empty string of at most
/// [`MAX_DESIGN_CHARS`] characters, trimmed; anything else is `None`.
pub(crate) fn lenient_design<'de, D: Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    let v = Value::deserialize(d)?;
    Ok(design_from_value(&v))
}

/// The art amount of `details.sheetArt`: a number, clamped to 0-100 (and rounded); anything else
/// is `None`.
pub(crate) fn lenient_art<'de, D: Deserializer<'de>>(d: D) -> Result<Option<u8>, D::Error> {
    let v = Value::deserialize(d)?;
    Ok(art_from_value(&v))
}

fn design_from_value(v: &Value) -> Option<String> {
    let s = v.as_str()?.trim();
    (!s.is_empty() && s.chars().count() <= MAX_DESIGN_CHARS && !s.chars().any(char::is_control))
        .then(|| s.to_string())
}

fn art_from_value(v: &Value) -> Option<u8> {
    let n = v.as_f64().filter(|n| n.is_finite())?;
    let clamped = n.round().clamp(0.0, f64::from(MAX_SHEET_ART));
    // In range by the clamp above.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    Some(clamped as u8)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn art_values_are_clamped_or_dropped() {
        assert_eq!(art_from_value(&json!(45)), Some(45));
        assert_eq!(art_from_value(&json!(300)), Some(100));
        assert_eq!(art_from_value(&json!(-4)), Some(0));
        assert_eq!(art_from_value(&json!(44.6)), Some(45));
        assert_eq!(art_from_value(&json!("45")), None);
        assert_eq!(art_from_value(&json!(null)), None);
        assert_eq!(art_from_value(&json!([1])), None);
    }

    #[test]
    fn design_values_are_trimmed_or_dropped() {
        assert_eq!(design_from_value(&json!(" auto ")), Some("auto".into()));
        assert_eq!(
            design_from_value(&json!("class.wizard")),
            Some("class.wizard".into())
        );
        assert_eq!(design_from_value(&json!("")), None);
        assert_eq!(design_from_value(&json!(7)), None);
        assert_eq!(design_from_value(&json!("a\u{0}b")), None);
        assert_eq!(design_from_value(&json!("x".repeat(129))), None);
    }
}
