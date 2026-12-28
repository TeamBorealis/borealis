//! Features that widen the Monk's Martial Arts (`martial_arts_extend`): more weapons count as
//! Monk weapons (`weapon_kinds`, e.g. `Martial Melee`, and `weapons` by id), and with
//! `light_armor` the features that ask for no armor also work in light armor. A shield still
//! ends them. Several such rules add up.

use crate::eval::EquipState;
use crate::graph::Graph;
use crate::rule_view::{live_rules, Live};
use crate::universe::UElem;
use serde_json::Value;
use std::borrow::Cow;

/// Rule kind.
pub const KIND: &str = "martial_arts_extend";
/// The stacking label of the Monk's Unarmored Movement stats, in both editions and in
/// Aurora-format content.
const UNARMORED_MOVEMENT: &str = "unarmored movement";
const LIGHT: &str = "light";

/// What the character's live rules add to Martial Arts.
#[derive(Debug, Clone, Default)]
pub struct Extension {
    weapon_kinds: Vec<String>,
    weapons: Vec<String>,
}

impl Extension {
    /// The extension of the character, empty without a live rule.
    #[must_use]
    pub fn of(graph: &Graph<'_>) -> Self {
        let rules = live_rules(graph, &[KIND]);
        let all = |field: &str| rules.iter().flat_map(|r| r.list(field)).collect();
        Self {
            weapon_kinds: all("weapon_kinds"),
            weapons: all("weapons"),
        }
    }

    /// Does the weapon count as a Monk weapon through these rules?
    #[must_use]
    pub fn covers(&self, weapon: &UElem) -> bool {
        self.weapons.contains(&weapon.el.id)
            || (!self.weapon_kinds.is_empty()
                && crate::pact_weapon::covers(&self.weapon_kinds, weapon))
    }
}

/// Does a live rule let the Monk's features work in light armor?
#[must_use]
pub fn allows_light_armor(graph: &Graph<'_>) -> bool {
    let allows = |r: &Live<'_>| r.c.fields.get("light_armor") == Some(&Value::Bool(true));
    live_rules(graph, &[KIND]).iter().any(allows)
}

/// The equipment as the stats labelled `bonus` see it: for Unarmored Movement, light armor that a
/// live rule allows counts as none.
#[must_use]
pub fn equip_for<'e>(
    graph: &Graph<'_>,
    bonus: Option<&str>,
    eq: &'e EquipState,
) -> Cow<'e, EquipState> {
    let light = eq.armor.as_ref().is_some_and(|a| a.armor_kind == LIGHT);
    let movement = bonus.is_some_and(|b| b.eq_ignore_ascii_case(UNARMORED_MOVEMENT));
    if !(light && movement && allows_light_armor(graph)) {
        return Cow::Borrowed(eq);
    }
    Cow::Owned(EquipState {
        armor: None,
        ..eq.clone()
    })
}
