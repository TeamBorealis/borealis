//! Which of an element's rules the description pane's Grants list shows (GitHub #115).
//!
//! The pane describes an element on its own, with no character, so a rule's `requirements` are
//! read the way they stand for a new character of the element's edition. A rule whose
//! requirements can never hold then is an alternative the character does not get, and is left
//! out:
//! - an `Option` element (a content option such as a customized-language rule) holds only when
//!   the content switches it on by default (its `default` setter);
//! - `ID_INTERNAL_GRANTS_BACKGROUND_ASI` holds for a 2024 element: every 2024 background gives
//!   the ability score increases, so a 2024 species' own increase choice never applies.
//!
//! Every other term is unknown, and a rule whose requirements are unknown stays listed.

use borealis_content::expr::{BoolExpr, RequirementLeaf};
use borealis_content::{ContentStore, Element, Rule, Ruleset};

/// The marker of a background that gives the ability score increases.
const BACKGROUND_ASI: &str = "ID_INTERNAL_GRANTS_BACKGROUND_ASI";

/// False when the requirements of `rule` (on `owner`) can never hold for a new character of
/// `owner`'s edition; true otherwise, an unreadable or unknown requirement included.
pub(crate) fn may_apply(store: &ContentStore, owner: &Element, rule: &Rule) -> bool {
    let Ok(Some(expr)) = rule.parse_requirements() else {
        return true;
    };
    eval(expr.root(), &|leaf| term(store, owner, leaf)) != Some(false)
}

/// The value of one term for a new character, `None` when it depends on the character.
fn term(store: &ContentStore, owner: &Element, leaf: &RequirementLeaf) -> Option<bool> {
    let RequirementLeaf::Id(id) = leaf else {
        return None;
    };
    if id == BACKGROUND_ASI {
        return (owner.ruleset == Some(Ruleset::Dnd2024)).then_some(true);
    }
    let el = store.element(id)?;
    (el.ty == "Option").then(|| {
        el.setter_value("default")
            .and_then(borealis_content::setter::parse_bool)
            .unwrap_or(false)
    })
}

/// Three-valued evaluation: `None` is unknown; `And` is false as soon as one operand is false,
/// `Or` true as soon as one is true.
fn eval(
    e: &BoolExpr<RequirementLeaf>,
    term: &dyn Fn(&RequirementLeaf) -> Option<bool>,
) -> Option<bool> {
    match e {
        BoolExpr::Leaf(l) => term(l),
        BoolExpr::Not(inner) => eval(inner, term).map(|v| !v),
        BoolExpr::And(items) => fold(items, term, false),
        BoolExpr::Or(items) => fold(items, term, true),
    }
}

/// `And` (`decisive` false) or `Or` (`decisive` true) over `items`.
fn fold(
    items: &[BoolExpr<RequirementLeaf>],
    term: &dyn Fn(&RequirementLeaf) -> Option<bool>,
    decisive: bool,
) -> Option<bool> {
    let mut unknown = false;
    for item in items {
        match eval(item, term) {
            Some(v) if v == decisive => return Some(decisive),
            Some(_) => {}
            None => unknown = true,
        }
    }
    (!unknown).then_some(!decisive)
}

#[cfg(test)]
mod tests {
    use super::*;
    use borealis_content::expr::RequirementsExpr;

    fn run(raw: &str, known: &[(&str, bool)]) -> Option<bool> {
        let expr = RequirementsExpr::parse(raw).expect("parse").expect("some");
        eval(expr.root(), &|leaf| match leaf {
            RequirementLeaf::Id(id) => known.iter().find(|(k, _)| k == id).map(|(_, v)| *v),
            RequirementLeaf::Test(_) => None,
        })
    }

    #[test]
    fn three_valued_logic() {
        assert_eq!(run("ID_AA", &[("ID_AA", false)]), Some(false));
        assert_eq!(run("!ID_AA", &[("ID_AA", true)]), Some(false));
        assert_eq!(run("!ID_AA", &[]), None);
        assert_eq!(run("ID_AA&&ID_BB", &[("ID_AA", false)]), Some(false));
        assert_eq!(run("ID_AA&&ID_BB", &[("ID_AA", true)]), None);
        assert_eq!(run("ID_AA||ID_BB", &[("ID_AA", false)]), None);
        assert_eq!(run("ID_AA||ID_BB", &[("ID_BB", true)]), Some(true));
        assert_eq!(
            run("ID_AA||ID_BB", &[("ID_AA", false), ("ID_BB", false)]),
            Some(false)
        );
        assert_eq!(run("[level:3]", &[]), None);
    }
}
