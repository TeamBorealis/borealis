//! What the character's features let it do on a turn: actions, bonus actions and reactions
//! (GitHub #123).
//!
//! The action type is the sheet's own (`<sheet action>`, "Bonus Action") when the content states
//! one. The SRD 5.2.1 and much homebrew say it only in the text ("As a Bonus Action, you can..."),
//! which is read here, deterministically: the fixed phrases by which the rules spend *your* action,
//! never an action a target takes. A limited-use feature without an action type (Action Surge) is
//! listed as [`ActionType::Other`].

use crate::derive::Evaluation;
use crate::graph::NodeId;
use crate::snapshot::{ActionSnapshot, ActionType};
use borealis_content::Rule;
use std::collections::{BTreeMap, BTreeSet};

/// An option a feature grants or lets the player choose (Turn Undead, Flurry of Blows).
const OPTION: &str = "Option";

/// Element types that describe what the character can do.
const ACTION_TYPES: [&str; 8] = [
    "Class Feature",
    "Archetype Feature",
    "Racial Trait",
    "Species Trait Option",
    "Background Feature",
    "Feat",
    "Feat Feature",
    OPTION,
];

/// Element types that are one part of the feature that grants them, whose text repeats theirs.
const PARTS: [&str; 2] = [OPTION, "Species Trait Option"];

/// Phrases that spend a Bonus Action, a Reaction and an action.
const BONUS_ACTION: [&str; 5] = [
    "as a bonus action",
    "use a bonus action",
    "take a bonus action to",
    "use your bonus action",
    "use the bonus action",
];
const REACTION: [&str; 4] = [
    "take a reaction",
    "use your reaction",
    "use a reaction",
    "as a reaction",
];
const ACTION: [&str; 6] = [
    "as an action",
    "as a magic action",
    "as a utilize action",
    "use your action",
    "use an action to",
    "take a magic action to",
];
/// A sentence with one of these only ends something the feature started.
const ENDS: [&str; 5] = [
    "revert to",
    "leave the form",
    "dismiss them",
    "end your rage",
    "without using an action",
];

/// The action types a text spends, in the order of [`ActionType`].
fn types_in_text(html: &str) -> BTreeSet<ActionType> {
    let text = crate::text_free_cast::normalize(html);
    let mut out = BTreeSet::new();
    for sentence in crate::text_free_cast::sentences(&text) {
        if ENDS.iter().any(|p| sentence.contains(p)) {
            continue;
        }
        for (ty, phrases) in [
            (ActionType::Action, &ACTION[..]),
            (ActionType::BonusAction, &BONUS_ACTION[..]),
            (ActionType::Reaction, &REACTION[..]),
        ] {
            if phrases.iter().any(|p| sentence.contains(p)) {
                out.insert(ty);
            }
        }
    }
    out
}

/// The type a sheet's action line names (`Bonus Action`, `1 Reaction`); none for a time such as
/// `1 minute`.
fn type_of_sheet(action: &str) -> Option<ActionType> {
    let a = action.to_lowercase();
    if a.contains("bonus") {
        Some(ActionType::BonusAction)
    } else if a.contains("reaction") {
        Some(ActionType::Reaction)
    } else if a.contains("action") && !a.contains("free") && !a.contains("no action") {
        Some(ActionType::Action)
    } else {
        None
    }
}

impl Evaluation<'_> {
    /// The features that take an action, a Bonus Action or a Reaction, and the limited-use ones
    /// that take none, in registration order, each element once.
    pub(crate) fn action_list(&self) -> Vec<ActionSnapshot> {
        let nodes: Vec<NodeId> = self.graph.preorder();
        let found: BTreeMap<NodeId, BTreeSet<ActionType>> = nodes
            .iter()
            .filter(|id| self.can_act(**id))
            .map(|id| (*id, self.action_types(*id)))
            .collect();
        let mut seen = BTreeSet::new();
        nodes
            .iter()
            .filter_map(|id| {
                let own = found.get(id)?;
                let types = self.without_parts(*id, own, &found);
                let node = &self.graph.nodes[*id];
                (!types.is_empty() && seen.insert(node.e.el.id.as_str())).then(|| ActionSnapshot {
                    id: node.e.el.id.clone(),
                    name: node.e.el.name.clone(),
                    types: types.into_iter().collect(),
                    granted_by: node
                        .parent
                        .map(|p| self.graph.nodes[p].e.el.name.clone())
                        .unwrap_or_default(),
                })
            })
            .collect()
    }

    /// The element is a feature, or a part of one (a top-level Option is a character setting).
    fn can_act(&self, id: NodeId) -> bool {
        let node = &self.graph.nodes[id];
        let feature = |n: NodeId| ACTION_TYPES.contains(&self.graph.nodes[n].e.el.ty.as_str());
        feature(id) && (node.e.el.ty != OPTION || node.parent.is_some_and(feature))
    }

    fn action_types(&self, id: NodeId) -> BTreeSet<ActionType> {
        let el = &self.graph.nodes[id].e.el;
        let (usage, action) = self.sheet_usage_action(id);
        let types = match action.as_deref().map(type_of_sheet) {
            Some(Some(ty)) => BTreeSet::from([ty]),
            Some(None) => BTreeSet::new(),
            None => types_in_text(&el.description),
        };
        let limited = || {
            usage.is_some()
                || el
                    .rules
                    .iter()
                    .any(|r| matches!(r, Rule::Custom(c) if c.kind == "resource"))
        };
        if types.is_empty() && limited() {
            BTreeSet::from([ActionType::Other])
        } else {
            types
        }
    }

    /// `own` without the types the feature's listed parts have: Monk's Focus describes Flurry of
    /// Blows, Patient Defense and Step of the Wind, which are listed themselves, and a Giant
    /// Ancestry every ancestry's boon, of which the character has one.
    fn without_parts(
        &self,
        id: NodeId,
        own: &BTreeSet<ActionType>,
        found: &BTreeMap<NodeId, BTreeSet<ActionType>>,
    ) -> BTreeSet<ActionType> {
        let children = || self.graph.nodes[id].children.iter();
        // the pool behind listed features (Ki) is spent by them, not used itself
        let spent_by_parts = own.contains(&ActionType::Other)
            && children()
                .filter_map(|c| found.get(c))
                .any(|types| types.iter().any(|ty| *ty != ActionType::Other));
        if spent_by_parts {
            return BTreeSet::new();
        }
        let parts: Vec<&BTreeSet<ActionType>> = children()
            .filter(|c| PARTS.contains(&self.graph.nodes[**c].e.el.ty.as_str()))
            .filter_map(|c| found.get(c))
            .filter(|types| !types.is_empty())
            .collect();
        if parts.is_empty() {
            return own.clone();
        }
        let is_choice = children().any(|c| self.graph.nodes[*c].e.el.ty == "Species Trait Option");
        own.iter()
            .filter(|ty| !is_choice && !parts.iter().any(|p| p.contains(ty)))
            .copied()
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ActionType::{Action, BonusAction, Reaction};

    fn types(text: &str) -> Vec<ActionType> {
        types_in_text(text).into_iter().collect()
    }

    #[test]
    fn reads_what_the_rules_spend() {
        assert_eq!(
            types("<p>As a <b>Bonus Action</b>, you can use it.</p>"),
            [BonusAction]
        );
        assert_eq!(
            types("When you are hit, you can take a Reaction to halve the damage."),
            [Reaction]
        );
        assert_eq!(types("As a Magic action, choose a spell."), [Action]);
        assert_eq!(
            types("You can use your action to pin it. You can use your reaction to let go."),
            [Action, Reaction]
        );
    }

    #[test]
    fn leaves_out_what_others_do_and_what_only_mentions_an_action() {
        for text in [
            "On its next turn it can only move, take an action or take a Bonus Action.",
            "The condition ends after you take an action, a Bonus Action, or a Reaction.",
            "Choose a spell with a casting time of an action.",
            "As part of the Bonus Action you take to enter your Rage, you can move.",
            "Choose a spell that doesn't require a Reaction to cast.",
            "The target can use its reaction to move.",
            "You can revert to your normal form earlier by using a bonus action on your turn.",
        ] {
            assert!(types(text).is_empty(), "{text}");
        }
    }

    #[test]
    fn a_sheet_time_is_no_action() {
        assert_eq!(type_of_sheet("1 Bonus Action"), Some(BonusAction));
        assert_eq!(type_of_sheet("Reaction"), Some(Reaction));
        assert_eq!(type_of_sheet("Action"), Some(Action));
        assert_eq!(type_of_sheet("1 minute"), None);
        assert_eq!(type_of_sheet("Free Action"), None);
    }
}
