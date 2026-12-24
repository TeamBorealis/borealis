//! A background's characteristics as its `List` selects pick them: the personality traits, ideal,
//! bond and flaw text Aurora puts in the character's fillable Personality fields
//! (`CharacterManager.SetCharacterDetails`, `specs/engine.md` 6.7).
//!
//! Aurora reads the list picks of the first background with list selects, by rule name and slot
//! position: `Personality Trait:1` and `:2` (one per line), `Ideal:1`, `Bond:1`, `Flaw:1`. Other
//! list selects and further slots are not characteristics.

use crate::snapshot::{CharacterSnapshot, SlotSnapshot};

/// Element type whose list selects hold the characteristics.
const BACKGROUND: &str = "Background";
/// Slot type of a text list select.
const LIST: &str = "List";
/// Rule names and the slot positions Aurora reads from each.
const TRAITS: (&str, u32) = ("Personality Trait", 2);
const IDEAL: (&str, u32) = ("Ideal", 1);
const BOND: (&str, u32) = ("Bond", 1);
const FLAW: (&str, u32) = ("Flaw", 1);

/// The four characteristic texts; an empty string where nothing is picked.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Characteristics {
    /// Personality traits, one per line.
    pub traits: String,
    /// Ideal.
    pub ideals: String,
    /// Bond.
    pub bonds: String,
    /// Flaw.
    pub flaws: String,
}

/// The characteristics the character's background list selects pick (empty without picks).
#[must_use]
pub fn background_characteristics(snap: &CharacterSnapshot) -> Characteristics {
    let is_list = |s: &&SlotSnapshot| s.ty == LIST && s.owner.ty == BACKGROUND;
    let Some(owner) = snap.slots.iter().find(is_list).map(|s| s.owner.id.as_str()) else {
        return Characteristics::default();
    };
    let slots: Vec<&SlotSnapshot> = snap
        .slots
        .iter()
        .filter(is_list)
        .filter(|s| s.owner.id == owner)
        .collect();
    let picked = |(name, positions): (&str, u32)| -> String {
        (1..=positions)
            .filter_map(|ordinal| {
                slots
                    .iter()
                    .find(|s| s.name == name && s.key.ordinal == ordinal)
                    .and_then(|s| picked_text(s))
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    Characteristics {
        traits: picked(TRAITS),
        ideals: picked(IDEAL),
        bonds: picked(BOND),
        flaws: picked(FLAW),
    }
}

/// The trimmed text of a list slot's pick, `None` when nothing (or nothing readable) is picked.
fn picked_text(slot: &SlotSnapshot) -> Option<&str> {
    let choice = slot.list_choice?;
    slot.list_items
        .iter()
        .find(|(id, _)| *id == choice)
        .map(|(_, text)| text.trim())
        .filter(|t| !t.is_empty())
}
