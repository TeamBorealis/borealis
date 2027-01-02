//! Rules engine: element graph, grants/selects/stats, requirement evaluators, levelling,
//! multiclass and spellcasting, with ruleset profile hooks.

mod action_list;
pub mod adapter;
pub mod added_picks;
pub mod ammo;
mod appended_supports;
pub mod attack_rules;
pub mod attunement;
pub mod breath;
pub mod cantrip_count;
pub mod cantrips;
pub mod characteristics;
pub mod combat;
pub mod commands;
pub mod compat;
pub mod conditions;
pub mod content_skills;
pub mod custom_rules;
pub mod diag;
pub mod distribution_picks;
pub mod engine;
pub mod eval;
pub mod feature_weapon;
pub mod gear;
pub mod granted_casting;
pub mod graph;
pub mod hit_points;
pub mod ids;
pub mod inject;
pub mod invariants;
pub mod inventory;
pub mod item_base;
pub mod item_conds;
pub mod item_name;
pub mod item_prof;
pub mod item_spells;
pub mod legacy_subclass;
pub mod levels;
pub mod martial_arts_extend;
pub mod mastery;
pub mod money;
pub mod notes_d;
pub mod options;
pub mod other_spells;
pub mod packages;
pub mod pact_weapon;
pub mod play_load;
pub mod play_rules;
pub mod profile;
pub mod provenance;
pub mod proxy;
pub mod rolled;
pub mod rule_terms;
pub mod rule_view;
pub mod runtime;
pub mod settings;
pub mod selection_budgets;
pub mod snapshot;
pub mod speed_toggles;
pub mod spell_attacks;
pub mod spell_damage_bonus;
pub mod spell_rules;
pub mod spell_tracker;
pub mod spells;
pub mod state;
pub mod stats;
pub mod tables;
pub mod universe;
pub mod usage;
pub mod versions;
pub mod wild_shape;

mod derive;
mod features;
mod retrain;
pub mod text;
pub mod text_free_cast;

#[cfg(test)]
mod engine_reuse_tests;

pub use adapter::{
    Adaptation, EditionAdapter, PassThroughAdapter, StandardAdapter, FLEXIBLE_INCREASE_NAME,
    INCREASE_NOT_APPLIED,
};
pub use compat::{CompatEntry, CompatibilityReport, EditionBadge};
pub use diag::{Diagnostic, Severity};
pub use engine::Engine;
pub use profile::{
    profile_for, AbilityGeneration, AbilityScoreSource, CasterRounding, Dnd2014, Dnd2024,
    ExhaustionModel, InspirationModel, ProficiencySource, RulesetProfile, SpellPreparation,
    SpellSwapQuery,
};
pub use provenance::{EvaluateOptions, StatName, StatTrace, StepKind, TraceStep};
pub use settings::{EngineSettings, HouseRules};
pub use snapshot::CharacterSnapshot;
pub use state::{CharacterState, Choice, ClassSlot, SlotKey};
pub use tables::ProfileTables;
pub use universe::EditionStatus;
