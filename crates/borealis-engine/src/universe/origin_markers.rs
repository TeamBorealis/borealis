//! Origin markers that let an Aurora-format species read in a Borealis character the way its
//! content means it (GitHub #115).
//!
//! Newer Aurora-format content writes a 2024 species with what Aurora's own rules leave to the
//! species:
//! - a racial `Ability Score Improvement` choice gated on `!ID_INTERNAL_GRANTS_BACKGROUND_ASI`,
//!   the marker that content's backgrounds grant because the background gives the increase. A
//!   background whose own rules raise a score (the built-in 2024 backgrounds) is given that
//!   marker too ([`BACKGROUND_ASI`]), so the species' choice gives way to it as it does to the
//!   pack's own backgrounds.
//! - the character's languages: Common and a choice of Standard languages. The 2024 creation
//!   step ([`crate::ids::CREATION_LANGUAGES`]) gives the same, so both applied and the Languages
//!   tab asked for four. A species of the character's edition that grants Common states the
//!   languages itself: it is given [`SPECIES_LANGUAGES`], and the creation step's rules require
//!   that marker's absence. Other-edition species keep the creation step as before.
//!
//! The markers are appended to the element's rules, so earlier rule indices and slot keys stay.

use super::{EditionStatus, UElem, Universe};
use borealis_content::{Element, GrantRule, Rule};

/// The Aurora marker of a background that gives the ability score increases.
pub const BACKGROUND_ASI: &str = "ID_INTERNAL_GRANTS_BACKGROUND_ASI";

/// Engine marker of a species that states the character's languages (it grants Common).
pub const SPECIES_LANGUAGES: &str = "ID_INTERNAL_GRANTS_SPECIES_LANGUAGES";

/// Element types of a species itself (not its traits).
const SPECIES_TYPES: [&str; 4] = ["Species", "Race", "Sub Race", "Race Variant"];

/// The requirement the creation step's language rules carry.
#[must_use]
pub fn without_species_languages() -> String {
    format!("!{SPECIES_LANGUAGES}")
}

fn marker_grant(id: &str) -> Rule {
    Rule::Grant(GrantRule {
        id: id.to_string(),
        ty: Some("Grants".into()),
        ..GrantRule::default()
    })
}

impl Universe {
    /// Grant `BACKGROUND_ASI` from every background whose own rules raise an ability score,
    /// when the marker is installed (the core pack defines it).
    pub(super) fn mark_background_increases(&mut self) {
        if !self.by_id.contains_key(BACKGROUND_ASI) {
            return;
        }
        let marked: Vec<usize> = self
            .by_type
            .get("Background")
            .map_or(&[][..], Vec::as_slice)
            .iter()
            .copied()
            .filter(|&i| {
                let el = &self.elems[i].el;
                el.rules.iter().any(crate::adapter::raises_ability) && !grants(el, BACKGROUND_ASI)
            })
            .collect();
        for i in marked {
            self.append_rule(i, marker_grant(BACKGROUND_ASI));
        }
    }

    /// Add the `SPECIES_LANGUAGES` marker element and grant it from every species of this
    /// edition (or of both) that grants the Common language. Only for a profile with a creation
    /// languages step.
    pub(super) fn mark_species_languages(&mut self, creation_languages: u32) {
        if creation_languages == 0 {
            return;
        }
        let marker = Element {
            id: SPECIES_LANGUAGES.to_string(),
            name: "Species Languages".into(),
            ty: "Grants".into(),
            source: "Internal".into(),
            ..Element::default()
        };
        self.push(UElem::build(
            marker,
            0,
            true,
            EditionStatus::Native,
            Vec::new(),
        ));
        let marked: Vec<usize> = SPECIES_TYPES
            .iter()
            .filter_map(|t| self.by_type.get(*t))
            .flatten()
            .copied()
            .filter(|&i| {
                let u = &self.elems[i];
                !u.edition.is_foreign()
                    && !grants(&u.el, SPECIES_LANGUAGES)
                    && u.el.rules.iter().any(|r| self.grants_common(r))
            })
            .collect();
        for i in marked {
            self.append_rule(i, marker_grant(SPECIES_LANGUAGES));
        }
    }

    /// Is `rule` a grant of the Common language?
    fn grants_common(&self, rule: &Rule) -> bool {
        let Rule::Grant(g) = rule else { return false };
        self.by_id.get(&g.id).is_some_and(|&j| {
            let el = &self.elems[j].el;
            el.ty == "Language" && el.name.trim().eq_ignore_ascii_case("Common")
        })
    }

    /// Rebuild element `i` in place with `rule` appended (same id, type and index).
    fn append_rule(&mut self, i: usize, rule: Rule) {
        let u = &self.elems[i];
        let mut el = u.el.as_ref().clone();
        el.rules.push(rule);
        let mut rebuilt = UElem::build(
            el,
            u.copied_rules,
            u.derived,
            u.edition.clone(),
            u.supports.to_vec(),
        );
        rebuilt.legacy_accepted = u.legacy_accepted;
        rebuilt.user_edition_book.clone_from(&u.user_edition_book);
        // `u.el` is already normalised, so the build finds no list choice to expand (GitHub #135);
        // the rule is appended last, so the rule indices the effects are keyed by stay
        rebuilt.list_effects.clone_from(&u.list_effects);
        rebuilt.touched = true;
        self.elems[i] = rebuilt;
    }
}

/// Does `el` grant `id` directly?
fn grants(el: &Element, id: &str) -> bool {
    el.rules
        .iter()
        .any(|r| matches!(r, Rule::Grant(g) if g.id == id))
}
