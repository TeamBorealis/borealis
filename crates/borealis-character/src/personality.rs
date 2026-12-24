//! The Personality fields as Aurora fills them (its `FillableField`): each field shows the text
//! the user typed, and while that is blank, what the background's list selects picked
//! ([`borealis_engine::characteristics`]). Typed text that equals the picks is not the user's
//! own: it is not kept, so the field follows the picks when they change.

use crate::model::Personality;
use borealis_engine::characteristics::Characteristics;

impl Personality {
    /// The four characteristics as the sheet and the Manage fields show them: each typed text
    /// (as typed), else its pick.
    #[must_use]
    pub fn shown(&self, picks: &Characteristics) -> Characteristics {
        Characteristics {
            traits: shown_text(&self.traits, &picks.traits),
            ideals: shown_text(&self.ideals, &picks.ideals),
            bonds: shown_text(&self.bonds, &picks.bonds),
            flaws: shown_text(&self.flaws, &picks.flaws),
        }
    }

    /// This personality without the typed characteristics that only repeat their picks (an
    /// Aurora file stores the shown text, picks included; Aurora drops it again on load).
    #[must_use]
    pub fn without_picks(&self, picks: &Characteristics) -> Self {
        Self {
            traits: typed_text(&self.traits, &picks.traits),
            ideals: typed_text(&self.ideals, &picks.ideals),
            bonds: typed_text(&self.bonds, &picks.bonds),
            flaws: typed_text(&self.flaws, &picks.flaws),
            ..self.clone()
        }
    }
}

/// `typed` when it holds text, else `pick`.
fn shown_text(typed: &str, pick: &str) -> String {
    if typed.trim().is_empty() {
        pick.to_string()
    } else {
        typed.to_string()
    }
}

/// The text to keep for a field the user set to `text`: empty when it is the pick itself (blank,
/// or the same lines), else `text` as typed.
#[must_use]
pub fn typed_text(text: &str, pick: &str) -> String {
    if text.trim().is_empty() || same_lines(text, pick) {
        String::new()
    } else {
        text.to_string()
    }
}

/// The same text line for line, ignoring line endings and the spaces around each line.
fn same_lines(a: &str, b: &str) -> bool {
    let lines = |s: &str| -> Vec<String> {
        s.trim()
            .lines()
            .map(|l| l.trim().to_string())
            .collect::<Vec<_>>()
    };
    !b.trim().is_empty() && lines(a) == lines(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picks() -> Characteristics {
        Characteristics {
            traits: "Calm.\nCurious.".into(),
            ideals: "Faith.".into(),
            bonds: "My temple.".into(),
            flaws: "Stubborn.".into(),
        }
    }

    #[test]
    fn blank_fields_show_the_picks() {
        let p = Personality {
            ideals: "  \n".into(),
            ..Personality::default()
        };
        assert_eq!(p.shown(&picks()), picks());
    }

    #[test]
    fn typed_text_wins_over_its_pick() {
        let p = Personality {
            traits: "Loud, and proud of it.".into(),
            flaws: "Greedy.".into(),
            ..Personality::default()
        };
        let shown = p.shown(&picks());
        assert_eq!(shown.traits, "Loud, and proud of it.");
        assert_eq!(shown.flaws, "Greedy.");
        assert_eq!(shown.ideals, "Faith.");
        assert_eq!(shown.bonds, "My temple.");
    }

    #[test]
    fn text_that_repeats_the_picks_is_not_kept() {
        let p = Personality {
            trinket: "A bell.".into(),
            traits: "Calm.\r\nCurious.\r\n".into(),
            ideals: " Faith. ".into(),
            bonds: "My temple, and my sister.".into(),
            flaws: String::new(),
        };
        let kept = p.without_picks(&picks());
        assert_eq!(kept.traits, "");
        assert_eq!(kept.ideals, "");
        assert_eq!(kept.bonds, "My temple, and my sister.");
        assert_eq!(kept.trinket, "A bell.");
    }

    #[test]
    fn typed_text_without_picks_is_kept_as_typed() {
        assert_eq!(typed_text("Calm.", ""), "Calm.");
        assert_eq!(typed_text("   ", "Calm."), "");
        assert_eq!(typed_text("Calm.\n", "Calm."), "");
        assert_eq!(typed_text("Calm. ", "Curious."), "Calm. ");
    }
}
