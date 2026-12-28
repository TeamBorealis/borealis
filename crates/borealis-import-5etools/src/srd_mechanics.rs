//! The play mechanics of an SRD feature the importer cannot take whole (GitHub #133).
//!
//! [`crate::srd_features::portable`] takes a feature's rules when every one of them is safe to
//! copy. Many SRD features mix those with things the import already states from the 5etools data
//! (the subclass choice, class spells, invocations), and most 2024 class features carry play
//! rules: Rage's uses, its on/off state, its resistances. [`mechanics`] picks the play rules out
//! of such a feature and leaves the rest, so the imported Barbarian plays like the bundled one
//! and nothing is granted twice. Every engine rule kind the bundled classes use is on one of the
//! two lists here (`tests/srd_class_mechanics.rs` checks it), never copied or dropped silently.

use crate::srd_features::srd_option_select;
use borealis_content::{Rule, Sheet, SheetEntry};
use serde_json::Value;

/// Engine rule kinds that are play mechanics: copied.
pub const MECHANIC_KINDS: [&str; 36] = [
    "at_will_spells",
    "aura",
    "aura_immunity",
    "beast_forms",
    "channel_divinity_option",
    "check_floor",
    "condition_immunity",
    "condition_immunity_while",
    "convert",
    "critical_range",
    "cunning_strike",
    "damage_bonus_spell",
    "damage_reduction",
    "damage_reduction_all_types",
    "death_save_rules",
    "evasion",
    "expertise",
    "extra_damage",
    "free_cast_choice",
    "healing",
    "heroic_inspiration",
    "martial_arts",
    "movement_mode",
    "regeneration",
    "replace_on_level",
    "resource",
    "resource_regain",
    "roll_advantage",
    "save_advantage",
    "save_dc",
    "select_param",
    "skill_bonus_unproficient",
    "slot_recovery",
    "spell_cast_alt_cost",
    "spell_list_extend",
    "toggle",
];

/// Engine rule kinds the import states itself from the 5etools data: never copied. The spells a
/// class or subclass gives are its `additionalSpells`; [`free_casts`] adds their free casts.
pub const IMPORTED_KINDS: [&str; 8] = [
    "grant_spell",
    "mystic_arcanum",
    "pact_magic",
    "prepared_spell_change",
    "ritual_casting",
    "select_feat",
    "spellbook",
    "weapon_mastery",
];

/// Engine rule kinds of the SRD species traits and feats that are play mechanics: copied.
pub const TRAIT_KINDS: [&str; 12] = [
    "attack_bonus",
    "carry_capacity_size_bonus",
    "damage_die_floor",
    "damage_scaling",
    "extra_attack_damage_modifier",
    "heroic_inspiration",
    "initiative_swap",
    "movement_mode",
    "resource",
    "save_advantage",
    "save_advantage_check",
    "spell_replace_on_level",
];

/// Engine rule kinds of the SRD species and feats the import states from its own fields.
pub const TRAIT_IMPORTED_KINDS: [&str; 7] = [
    "ability_increase",
    "cantrip_swap",
    "grant_spell",
    "select_feat",
    "select_param",
    "select_size",
    "spell_free_cast",
];

/// Grant types copied: elements of the core rules, with no 5etools twin the import grants.
const GRANT_TYPES: [&str; 4] = ["Proficiency", "Language", "Condition", "Vision"];
/// Internal grants that are a mechanic (SRD 5.1 Feral Instinct).
const MECHANIC_GRANTS: [&str; 1] = ["ID_INTERNAL_GRANTS_INITIATIVE_ADVANTAGE"];
/// Select types copied.
const SELECT_TYPES: [&str; 3] = ["Proficiency", "Language", "Condition"];

/// True for the SRD's spellcasting features (Spellcasting, Pact Magic): the import builds a
/// class's casting from its own table.
fn is_casting(rules: &[Rule]) -> bool {
    rules
        .iter()
        .any(|r| matches!(r, Rule::Stat(s) if s.name.to_lowercase().contains(":spellcasting:")))
}

/// The play rules of an SRD feature. `has_own` tells whether the class prints a feature of its
/// own with the name of a granted SRD option element (Flurry of Blows, Turn Undead), given its
/// id: the import grants that one, so only the options the book states in prose are taken (the
/// Cunning Strike effects).
#[must_use]
pub fn mechanics(rules: &[Rule], has_own: &dyn Fn(&str) -> bool) -> Vec<Rule> {
    if is_casting(rules) {
        return Vec::new();
    }
    // a choice that only gates the class's own spells (Circle of the Land Spells): the import
    // states it with those spells
    let gates_spells = |name: &str| {
        rules.iter().any(|r| {
            matches!(r, Rule::Custom(c) if c.kind == "grant_spell"
            && c.fields.get("requirements_param").is_some_and(|p| p.get(name).is_some()))
        })
    };
    rules
        .iter()
        .filter(|r| match r {
            Rule::Stat(_) => true,
            Rule::Grant(g) => match g.ty.as_deref() {
                Some("Option") => !has_own(&g.id),
                Some("Grants") => MECHANIC_GRANTS.contains(&g.id.as_str()),
                Some(t) => GRANT_TYPES.contains(&t),
                None => false,
            },
            Rule::Select(s) => {
                SELECT_TYPES.contains(&s.ty.as_str())
                    || (s.ty == "Option" && srd_option_select(s.supports.as_deref()))
            }
            Rule::Custom(c) if c.kind == "select_param" => !c
                .fields
                .get("name")
                .and_then(Value::as_str)
                .is_some_and(gates_spells),
            Rule::Custom(c) => MECHANIC_KINDS.contains(&c.kind.as_str()),
            Rule::Unknown(_) => false,
        })
        .cloned()
        .collect()
}

/// The play rules of an SRD species trait, trait option or feat: its engine rules of
/// [`TRAIT_KINDS`] and the texts they read (`draconic ancestry damage type`). Numbers, grants
/// and choices come from the entry's own fields.
#[must_use]
pub fn trait_mechanics(rules: &[Rule]) -> Vec<Rule> {
    rules
        .iter()
        .filter(|r| match r {
            Rule::Custom(c) => TRAIT_KINDS.contains(&c.kind.as_str()),
            Rule::Stat(s) => s.inline == Some(true),
            _ => false,
        })
        .cloned()
        .collect()
}

/// The imported sheet entry with the usage and action the SRD's sheet states (`{{barbarian
/// rage:count}}/Long Rest`, `Bonus Action`): the engine tracks a 2014 feature's uses from them.
#[must_use]
pub fn with_usage(sheet: Sheet, srd: &Sheet) -> Sheet {
    let text = sheet
        .descriptions
        .first()
        .map(|d| d.text.clone())
        .unwrap_or_default();
    let by_level = srd
        .descriptions
        .iter()
        .filter(|d| d.usage.is_some() || d.action.is_some())
        .map(|d| SheetEntry {
            text: text.clone(),
            level: d.level,
            usage: d.usage.clone(),
            action: d.action.clone(),
            ..SheetEntry::default()
        });
    Sheet {
        usage: srd.usage.clone(),
        action: srd.action.clone(),
        descriptions: sheet.descriptions.iter().cloned().chain(by_level).collect(),
        ..sheet
    }
}

/// A spell the SRD feature lets the character cast without a slot (`Paladin's Smite`).
#[derive(Debug, Clone, PartialEq)]
pub struct FreeCast {
    /// Spell id in the SRD pack.
    pub spell: String,
    /// The `grant_spell` fields besides the spell, its level and its list.
    pub fields: serde_json::Map<String, Value>,
}

/// The free casts among the `grant_spell` rules of an SRD feature.
#[must_use]
pub fn free_casts(rules: &[Rule]) -> Vec<FreeCast> {
    const OWN_FIELDS: [&str; 3] = ["spell", "level", "spell_list"];
    rules
        .iter()
        .filter_map(|r| match r {
            Rule::Custom(c) if c.kind == "grant_spell" && c.fields.contains_key("free_cast") => {
                Some(FreeCast {
                    spell: c.fields.get("spell")?.as_str()?.to_string(),
                    fields: c
                        .fields
                        .iter()
                        .filter(|(k, _)| !OWN_FIELDS.contains(&k.as_str()))
                        .map(|(k, v)| (k.clone(), v.clone()))
                        .collect(),
                })
            }
            _ => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules(json: &str) -> Vec<Rule> {
        serde_json::from_str(json).expect("rules")
    }

    fn kinds(rules: &[Rule]) -> Vec<String> {
        rules
            .iter()
            .map(|r| match r {
                Rule::Stat(s) => format!("stat {}", s.name),
                Rule::Grant(g) => format!("grant {}", g.id),
                Rule::Select(s) => format!("select {}", s.name),
                Rule::Custom(c) => c.kind.clone(),
                Rule::Unknown(_) => "unknown".into(),
            })
            .collect()
    }

    #[test]
    fn play_rules_are_taken_and_the_imports_own_are_left() {
        let r = rules(
            r#"[{"kind":"resource","id":"rage","name":"Rage"},
                {"kind":"stat","name":"rage damage","value":"2"},
                {"kind":"weapon_mastery","count":2},
                {"kind":"select","type":"Archetype","name":"Primal Path","supports":"Primal Path"},
                {"kind":"select","type":"Option","name":"Metamagic","supports":"Metamagic"},
                {"kind":"select","type":"Option","name":"Order","supports":"Primal Order"},
                {"kind":"grant","id":"ID_FLURRY","type":"Option"},
                {"kind":"grant","id":"ID_POISON","type":"Option"},
                {"kind":"grant","id":"ID_SPELL","type":"Spell"},
                {"kind":"grant","id":"ID_INTERNAL_GRANTS_INITIATIVE_ADVANTAGE","type":"Grants"}]"#,
        );
        assert_eq!(
            kinds(&mechanics(&r, &|id| id == "ID_FLURRY")),
            [
                "resource",
                "stat rage damage",
                "select Order",
                "grant ID_POISON",
                "grant ID_INTERNAL_GRANTS_INITIATIVE_ADVANTAGE"
            ]
        );
    }

    #[test]
    fn a_spellcasting_feature_gives_nothing() {
        let r = rules(
            r#"[{"kind":"stat","name":"bard:spellcasting:slots:1","value":"2"},
                {"kind":"resource","id":"x","name":"X"}]"#,
        );
        assert!(mechanics(&r, &|_| false).is_empty());
    }

    #[test]
    fn a_choice_that_gates_the_class_spells_is_left_to_the_import() {
        let r = rules(
            r#"[{"kind":"select_param","name":"Land Type","options":["Arid"]},
                {"kind":"select_param","name":"Resistance","options":["Cold"]},
                {"kind":"grant_spell","spell":"X","requirements_param":{"Land Type":"Arid"}}]"#,
        );
        let taken = mechanics(&r, &|_| false);
        assert_eq!(taken.len(), 1);
        assert!(matches!(&taken[0], Rule::Custom(c) if c.fields["name"] == "Resistance"));
    }

    #[test]
    fn usage_and_action_join_the_imported_text() {
        let own: Sheet =
            serde_json::from_str(r#"{"display":true,"descriptions":[{"text":"Short."}]}"#)
                .expect("sheet");
        let srd: Sheet = serde_json::from_str(
            r#"{"usage":"1/Short Rest","action":"Action",
                "descriptions":[{"text":"SRD"},{"text":"SRD 17","level":17,"usage":"2/Short Rest"}]}"#,
        )
        .expect("sheet");
        let out = with_usage(own, &srd);
        assert_eq!(out.usage.as_deref(), Some("1/Short Rest"));
        assert_eq!(out.action.as_deref(), Some("Action"));
        assert_eq!(out.descriptions.len(), 2);
        assert_eq!(out.descriptions[1].text, "Short.");
        assert_eq!(out.descriptions[1].level, Some(17));
        assert_eq!(out.descriptions[1].usage.as_deref(), Some("2/Short Rest"));
    }

    #[test]
    fn only_grants_with_a_free_cast_are_free_casts() {
        let r = rules(
            r#"[{"kind":"grant_spell","spell":"ID_A","mode":"always_prepared"},
                {"kind":"grant_spell","spell":"ID_B","level":5,"mode":"always_prepared",
                 "free_cast":{"uses":1,"recharge":"long_rest"}}]"#,
        );
        let f = free_casts(&r);
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].spell, "ID_B");
        assert!(f[0].fields.contains_key("mode") && !f[0].fields.contains_key("level"));
    }
}
