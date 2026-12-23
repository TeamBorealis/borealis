//! Design selection (spec §9.2, §20 "Designs"): Auto by highest level, the tie-break, expansion
//! over class, only the primary class's subclass, name matching for both SRD versions, homebrew,
//! override and missing-design fallback, the stored strings.

use borealis_engine::snapshot::{ClassSnapshot, ElementRef};
use borealis_engine::ClassSlot;

use super::catalogue::designs;
use super::manifest::DesignKind;
use super::{resolve_design, DesignChoice};
use crate::model_fixtures::{cleric_2014, fighter_wizard_2014, wizard_2014, wizard_2024};

fn element(name: &str, ty: &str) -> ElementRef {
    ElementRef {
        id: format!("ID_TEST_{}", name.to_uppercase().replace(' ', "_")),
        name: name.into(),
        ty: ty.into(),
        source: "Test".into(),
    }
}

fn class(name: &str, level: u32, slot: ClassSlot, sub: Option<&str>) -> ClassSnapshot {
    ClassSnapshot {
        slot,
        class: Some(element(name, "Class")),
        level,
        hit_die: Some(8),
        hit_points: 0,
        archetypes: sub.map(|s| element(s, "Archetype")).into_iter().collect(),
    }
}

fn main(name: &str, level: u32, sub: Option<&str>) -> ClassSnapshot {
    class(name, level, ClassSlot::Main, sub)
}

fn multi(name: &str, level: u32, starting_level: u32, sub: Option<&str>) -> ClassSnapshot {
    class(name, level, ClassSlot::Multi { starting_level }, sub)
}

fn auto(classes: &[ClassSnapshot]) -> (String, String) {
    let r = resolve_design(&DesignChoice::Auto, classes);
    assert!(!r.fell_back);
    (r.design.id, r.reason)
}

#[test]
fn auto_picks_the_highest_level_class() {
    let (id, why) = auto(&[main("Fighter", 2, None), multi("Wizard", 7, 3, None)]);
    assert_eq!(id, "class.wizard");
    assert_eq!(
        why,
        "Wizard design: Wizard 7 is the highest class (Fighter 2)"
    );
}

#[test]
fn a_tie_goes_to_the_starting_class_then_the_earlier_multiclass() {
    let (id, why) = auto(&[multi("Wizard", 4, 5, None), main("Fighter", 4, None)]);
    assert_eq!(id, "class.fighter");
    assert!(why.contains("starting class"), "{why}");
    let (id, _) = auto(&[
        main("Rogue", 3, None),
        multi("Monk", 5, 9, None),
        multi("Bard", 5, 4, None),
    ]);
    assert_eq!(id, "class.bard");
}

#[test]
fn the_expansion_wins_over_the_class_and_the_reason_says_why() {
    let (id, why) = auto(&[
        main("Fighter", 2, Some("Champion")),
        multi("Wizard", 7, 3, Some("Evoker")),
    ]);
    assert_eq!(id, "expansion.wizard.evoker");
    assert_eq!(
        why,
        "Wizard \u{b7} Evoker expansion: Wizard 7 is the highest class (Fighter 2), and its subclass Evoker has an expansion"
    );
}

#[test]
fn only_the_primary_classs_subclass_counts() {
    let (id, _) = auto(&[
        main("Fighter", 2, Some("Champion")),
        multi("Wizard", 7, 3, None),
    ]);
    assert_eq!(id, "class.wizard");
}

#[test]
fn names_match_case_insensitively_for_both_srd_versions() {
    for d in designs().iter().filter(|d| d.kind == DesignKind::Expansion) {
        let class_name = d.class_name.clone().expect("class");
        assert!(!d.subclass_names.is_empty());
        for sub in &d.subclass_names {
            for variant in [
                sub.clone(),
                sub.to_uppercase(),
                format!("  {}", sub.to_lowercase()),
            ] {
                let (id, _) = auto(&[main(&class_name.to_lowercase(), 3, Some(&variant))]);
                assert_eq!(id, d.id, "{class_name} / {variant}");
            }
        }
    }
    // Both versions' names where they differ (art README, "Matching").
    for (class, sub, want) in [
        ("Wizard", "School of Evocation", "expansion.wizard.evoker"),
        ("Monk", "Way of the Open Hand", "expansion.monk.openhand"),
        (
            "Monk",
            "Warrior of the Open Hand",
            "expansion.monk.openhand",
        ),
        (
            "Sorcerer",
            "Draconic Bloodline",
            "expansion.sorcerer.draconic",
        ),
        ("Warlock", "The Fiend", "expansion.warlock.fiend"),
        ("Warlock", "Fiend Patron", "expansion.warlock.fiend"),
    ] {
        assert_eq!(auto(&[main(class, 5, Some(sub))]).0, want, "{sub}");
    }
}

#[test]
fn homebrew_class_gets_general_and_homebrew_subclass_gets_the_class() {
    let (id, why) = auto(&[main("Artificer", 5, Some("Alchemist"))]);
    assert_eq!(id, "general");
    assert!(why.contains("Artificer has no class design"), "{why}");
    let (id, _) = auto(&[main("Wizard", 5, Some("School of Clockwork"))]);
    assert_eq!(id, "class.wizard");
    // A subclass name of another class's expansion does not cross over.
    let (id, _) = auto(&[main("Fighter", 5, Some("Evoker"))]);
    assert_eq!(id, "class.fighter");
}

#[test]
fn a_gunslinger_gets_its_own_design_by_name_in_any_case() {
    for name in ["Gunslinger", "gunslinger", "GUNSLINGER", "  gunSlinger "] {
        let (id, why) = auto(&[main(name, 6, None)]);
        assert_eq!(id, "class.gunslinger", "{name}");
        assert!(why.starts_with("Gunslinger design: "), "{why}");
    }
    // Highest class decides: a Gunslinger multiclass below a Fighter keeps the Fighter design,
    // and a Gunslinger above another class wears the Gunslinger design.
    let (id, why) = auto(&[main("Fighter", 5, None), multi("Gunslinger", 2, 5, None)]);
    assert_eq!(id, "class.fighter");
    assert_eq!(
        why,
        "Fighter design: Fighter 5 is the highest class (Gunslinger 2)"
    );
    let (id, _) = auto(&[main("Rogue", 3, None), multi("gunslinger", 7, 3, None)]);
    assert_eq!(id, "class.gunslinger");
    // Homebrew subclasses have no expansion: the class design stays.
    let (id, _) = auto(&[main("Gunslinger", 9, Some("Homebrew Path"))]);
    assert_eq!(id, "class.gunslinger");
    // Other classes are unaffected.
    for (class, want) in [
        ("Wizard", "class.wizard"),
        ("Ranger", "class.ranger"),
        ("Rogue", "class.rogue"),
        ("Fighter", "class.fighter"),
        ("Gun Mage", "general"),
        ("Slinger", "general"),
    ] {
        assert_eq!(auto(&[main(class, 4, None)]).0, want, "{class}");
    }
}

#[test]
fn no_class_yet_gets_the_general_design() {
    let (id, why) = auto(&[]);
    assert_eq!(id, "general");
    assert!(why.contains("no class"));
    let mut unchosen = main("Wizard", 1, None);
    unchosen.class = None;
    assert_eq!(auto(&[unchosen]).0, "general");
}

#[test]
fn any_character_may_wear_any_design() {
    let r = resolve_design(
        &DesignChoice::Id("class.wizard".into()),
        &[main("Fighter", 9, None)],
    );
    assert_eq!(r.design.id, "class.wizard");
    assert!(!r.fell_back);
    let r = resolve_design(&DesignChoice::General, &[main("Wizard", 9, Some("Evoker"))]);
    assert_eq!(r.design.id, "general");
}

#[test]
fn a_missing_design_falls_back_to_auto_with_a_note() {
    let r = resolve_design(
        &DesignChoice::Id("class.artificer".into()),
        &[main("Cleric", 3, Some("Life Domain"))],
    );
    assert!(r.fell_back);
    assert_eq!(r.design.id, "expansion.cleric.life");
    assert!(
        r.reason.contains("not available on this device"),
        "{}",
        r.reason
    );
}

#[test]
fn stored_strings_round_trip_and_pre_update_files_keep_borealis() {
    assert_eq!(DesignChoice::from_stored(None), DesignChoice::General);
    assert_eq!(DesignChoice::from_stored(Some("")), DesignChoice::General);
    assert_eq!(
        DesignChoice::from_stored(Some("borealis")),
        DesignChoice::General
    );
    assert_eq!(DesignChoice::from_stored(Some("auto")), DesignChoice::Auto);
    assert_eq!(DesignChoice::from_stored(Some("Auto")), DesignChoice::Auto);
    assert_eq!(
        DesignChoice::from_stored(Some("class.wizard")),
        DesignChoice::Id("class.wizard".into())
    );
    for c in [
        DesignChoice::Auto,
        DesignChoice::General,
        DesignChoice::Id("class.monk".into()),
    ] {
        assert_eq!(DesignChoice::from_stored(Some(&c.to_stored())), c);
    }
}

#[test]
fn real_snapshots_resolve_by_name() {
    for (pair, class) in [
        (wizard_2014(), "class.wizard"),
        (wizard_2024(), "class.wizard"),
        (cleric_2014(), "class.cleric"),
    ] {
        let r = resolve_design(&DesignChoice::Auto, &pair.1.classes);
        assert!(
            r.design.id == class || r.design.class_id.as_deref() == Some(class),
            "{} {}",
            r.design.id,
            r.reason
        );
    }
    let r = resolve_design(&DesignChoice::Auto, &fighter_wizard_2014().1.classes);
    assert_ne!(r.design.id, "general", "{}", r.reason);
}
