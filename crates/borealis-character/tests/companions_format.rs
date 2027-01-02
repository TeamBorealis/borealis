//! Several companions (GitHub #13, decision U16(c)) in Borealis's own file format: files written
//! before the feature load with no extra companions and save byte for byte as before, a
//! character with edits and added companions round-trips, and the Aurora import of a companion
//! is unchanged.

mod common;
use borealis_character::{
    import_dnd5e, AddedCompanion, Character, CompanionEdits, CompanionTrait, Companions,
};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::Path;

const EXAMPLE: &str = include_str!("data/example.dnd5e");

fn fixtures(dir: &str) -> Vec<(String, String)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/data")
        .join(dir);
    let mut out: Vec<_> = std::fs::read_dir(&dir)
        .expect("fixtures")
        .map(|e| {
            let path = e.expect("entry").path();
            let text = std::fs::read_to_string(&path).expect("read");
            (path.display().to_string(), text)
        })
        .collect();
    out.sort();
    out
}

/// Saves written by 1.2.2 (3ca2681): three with no companion name, and one with a named and
/// pictured companion. Loading and saving them now gives the same bytes.
#[test]
fn files_with_zero_or_one_companion_save_byte_for_byte_as_before() {
    let files: Vec<_> = fixtures("prefeature-1.2")
        .into_iter()
        .chain(fixtures("companion-1.2.2"))
        .collect();
    assert_eq!(files.len(), 4);
    for (path, before) in files {
        let c = Character::from_json_str(&before).expect("load");
        assert!(c.companions.is_empty(), "{path}");
        assert_eq!(c.to_json_string().expect("save"), before, "{path}");
    }
}

#[test]
fn an_old_file_keeps_its_one_companion_and_gains_no_key() {
    let (_, text) = fixtures("companion-1.2.2").remove(0);
    let c = Character::from_json_str(&text).expect("load");
    assert_eq!(c.details.companion_name, "Shadow");
    assert!(c.extra["ui"]["companionPortrait"].is_string());
    let saved: Value = serde_json::from_str(&c.to_json_string().expect("save")).expect("json");
    assert!(saved.get("companions").is_none());
}

fn full() -> Companions {
    let granted = CompanionEdits {
        notes: "Sleeps by the fire.".into(),
        traits: vec![CompanionTrait {
            name: "Trained Nose".into(),
            text: "Advantage on checks to track by scent.".into(),
        }],
        armor_class_bonus: 1,
        hit_points_bonus: 0,
        speed_bonus: 10,
        play: Default::default(),
    };
    let owl = AddedCompanion {
        id: "companion-1".into(),
        creature: "ID_SRD51_MONSTER_OWL".into(),
        name: "Pip".into(),
        portrait: Some("data:image/png;base64,iVBORw0KGgo=".into()),
        edits: CompanionEdits {
            hit_points_bonus: -1,
            ..CompanionEdits::default()
        },
        extra: BTreeMap::from([("from_a_later_version".to_string(), json!([1, 2]))]),
    };
    let bare = AddedCompanion {
        id: "companion-2".into(),
        ..AddedCompanion::default()
    };
    Companions {
        granted,
        added: vec![owl, bare],
        extra: BTreeMap::from([("later".to_string(), json!({"x": true}))]),
    }
}

#[test]
fn edits_and_added_companions_survive_save_and_load() {
    let (_, text) = fixtures("companion-1.2.2").remove(0);
    let mut c = Character::from_json_str(&text).expect("load");
    c.companions = full();
    let saved = c.to_json_string().expect("save");
    let back = Character::from_json_str(&saved).expect("reload");
    assert_eq!(back, c);
    assert_eq!(back.to_json_string().expect("save again"), saved);
}

#[test]
fn the_saved_block_is_small_and_readable() {
    let mut c = Character::new("Wren");
    c.companions = full();
    let v: Value = serde_json::from_str(&c.to_json_string().expect("save")).expect("json");
    assert_eq!(
        v["companions"],
        json!({
            "granted": {"notes": "Sleeps by the fire.", "traits": [{"name": "Trained Nose",
                "text": "Advantage on checks to track by scent."}], "armor_class_bonus": 1, "speed_bonus": 10},
            "added": [
                {"id": "companion-1", "creature": "ID_SRD51_MONSTER_OWL", "name": "Pip",
                 "portrait": "data:image/png;base64,iVBORw0KGgo=", "hit_points_bonus": -1,
                 "from_a_later_version": [1, 2]},
                {"id": "companion-2"}
            ],
            "later": {"x": true}
        })
    );
}

#[test]
fn a_broken_companions_block_never_stops_the_character_loading() {
    for bad in [
        json!(7),
        json!("x"),
        json!({"added": 3}),
        json!({"added": [null, 1, {"id": 5}]}),
    ] {
        let text =
            json!({"format": "borealis-character", "format_version": 2, "ruleset": "dnd2014",
            "build": {"ruleset": "dnd2014", "levels": [{"kind": "main"}]}, "companions": bad})
            .to_string();
        let c = Character::from_json_str(&text).expect("loads");
        assert!(c.companions.added.len() <= 1, "{bad}");
    }
}

#[test]
fn the_aurora_import_of_a_companion_is_unchanged() {
    let Some(engine) = common::engine() else {
        eprintln!("SKIPPED: fixtures/aurora-xml not found");
        return;
    };
    let xml = EXAMPLE.replace("<companion name=\"\">", "<companion name=\"Shadow\">");
    let out = import_dnd5e(engine, &xml).expect("import");
    let c = out.character;
    assert_eq!(c.details.companion_name, "Shadow");
    assert!(c.companions.is_empty());
    let saved = c.to_json_string().expect("save");
    assert!(!saved.contains("\"companions\""));
    assert_eq!(Character::from_json_str(&saved).expect("reload"), c);
}

#[test]
fn companion_play_is_independent_persistent_and_old_saves_keep_defaults() {
    use borealis_character::companions::{CompanionPlay, CompanionRecovery, CompanionResource};
    let mut companions = full();
    companions.added[0].edits.play = CompanionPlay {
        damage_taken: 3,
        temporary_hp: 2,
        conditions: vec!["Prone".into()],
        resources: vec![CompanionResource {
            id: "focus".into(),
            name: "Focus".into(),
            maximum: 4,
            used: 2,
            recovery: CompanionRecovery::ShortRest,
            ..Default::default()
        }],
        ..Default::default()
    };
    let json = serde_json::to_value(&companions).unwrap();
    let loaded = Companions::from_value(json);
    assert_eq!(loaded, companions);
    assert!(loaded.granted.play.is_empty());
    assert!(loaded.added[1].edits.play.is_empty());
    let mut bad = loaded.added[0].edits.play.clone();
    bad.resources[0].used = 5;
    assert!(bad.validated().is_err());
}

#[test]
fn companion_casting_and_trait_spends_share_only_the_companions_balance() {
    use borealis_character::companions::{
        CompanionCast, CompanionPlay, CompanionResource, CompanionSpell, CompanionSpellPayment,
    };
    let mut p = CompanionPlay {
        resources: vec![
            CompanionResource {
                id: "focus".into(),
                name: "Focus".into(),
                maximum: 4,
                ..Default::default()
            },
            CompanionResource {
                id: "slot".into(),
                name: "Level 2".into(),
                maximum: 1,
                slot_level: Some(2),
                ..Default::default()
            },
        ],
        spells: vec![
            CompanionSpell {
                id: "spell".into(),
                name: "Spell".into(),
                level: 1,
                uses_slots: true,
                concentration: true,
                payments: vec![CompanionSpellPayment {
                    resource_id: "focus".into(),
                    cost: 2,
                    cast_level: 1,
                }],
                ..Default::default()
            },
            CompanionSpell {
                id: "free".into(),
                name: "Cantrip".into(),
                at_will: true,
                ..Default::default()
            },
        ],
        ..Default::default()
    }
    .validated()
    .unwrap();
    let other = p.clone();
    p.spend_resource("focus", 2).unwrap();
    let cast = CompanionCast {
        spell_id: "spell".into(),
        resource_id: Some("focus".into()),
        cast_level: 1,
    };
    p.cast_spell(&cast).unwrap();
    assert_eq!(p.resources[0].used, 4);
    assert_eq!(p.concentration.as_deref(), Some("spell"));
    let before = p.clone();
    assert!(p.cast_spell(&cast).is_err());
    assert!(p.spend_resource("focus", 1).is_err());
    assert_eq!(p, before);
    p.cast_spell(&CompanionCast {
        resource_id: Some("slot".into()),
        cast_level: 2,
        ..cast.clone()
    })
    .unwrap();
    assert_eq!(p.resources[1].used, 1);
    p.cast_spell(&CompanionCast {
        spell_id: "free".into(),
        resource_id: None,
        cast_level: 0,
    })
    .unwrap();
    assert_eq!(p.resources[0].used, 4);
    assert_eq!(other.resources[0].used, 0);
    assert_eq!(
        serde_json::from_value::<CompanionPlay>(serde_json::to_value(&p).unwrap()).unwrap(),
        p
    );
}

#[test]
fn additional_feature_granted_slots_keep_independent_edits_after_reloading() {
    use borealis_character::companions::{CompanionPlay, CompanionResource, CompanionRecovery};
    let mut character = Character::new("Wren");
    let first = "ID_TEST_CLASS:2:1";
    let second = "ID_TEST_CLASS:2:2";
    let third = "ID_TEST_CLASS:2:3";
    character.companions.bind_primary_granted_slot(first);
    // Another earlier/later selection must never replace the legacy slot binding.
    character.companions.bind_primary_granted_slot(second);
    character.companions.granted.notes = "First companion".into();
    for (slot, name, amount) in [(second, "Ash", 2), (third, "Pip", 1)] {
        character.companions.set_feature_granted(slot, AddedCompanion {
            id: format!("granted:{slot}"),
            creature: "ID_SRD51_MONSTER_WOLF".into(),
            name: name.into(),
            edits: CompanionEdits {
                notes: name.into(),
                play: CompanionPlay {
                    damage_taken: amount,
                    resources: vec![CompanionResource {
                        id: "focus".into(), name: "Focus".into(), maximum: 3,
                        used: amount, recovery: CompanionRecovery::ShortRest,
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                ..Default::default()
            },
            ..Default::default()
        }).expect("save companion slot");
    }
    let back = Character::from_json_str(&character.to_json_string().expect("save")).expect("reload");
    assert_eq!(back.companions.primary_granted_slot(), Some(first));
    assert_eq!(back.companions.granted.notes, "First companion");
    assert_eq!(back.companions.feature_granted(second).unwrap().edits.play.damage_taken, 2);
    assert_eq!(back.companions.feature_granted(third).unwrap().edits.play.resources[0].used, 1);
    assert_eq!(back.companions.feature_granted(second).unwrap().name, "Ash");
    assert_eq!(back.companions.feature_granted(third).unwrap().name, "Pip");
    assert!(back.companions.added.is_empty());
}

#[test]
fn companion_improvements_and_recharge_use_independent_balances() {
    use borealis_character::companions::{CompanionPlay,CompanionResource,CompanionRecovery,CompanionImprovementGroup,CompanionImprovementOption};
    let mut p = CompanionPlay {
        resources: vec![CompanionResource { id:"burst".into(),name:"Burst".into(),maximum:1,used:1,recovery:CompanionRecovery::Recharge,recharge_min:Some(5),..Default::default() }],
        improvement_groups: vec![CompanionImprovementGroup {id:"group".into(),name:"Training".into(),maximum:2,spent:0,options:vec![CompanionImprovementOption {id:"option".into(),name:"Guard".into(),cost:2,selected:false,eligible:true}]}],
        ..Default::default()
    };
    let other = p.clone();
    p.select_improvement("group","option",true).unwrap();
    assert_eq!(p.improvement_choices["group"],vec!["option".to_string()]);
    assert!(other.improvement_choices.is_empty());
    p.recharge("burst",4).unwrap();
    assert_eq!(p.resources[0].used,1);
    p.recharge("burst",5).unwrap();
    assert_eq!(p.resources[0].used,0);
    assert_eq!(other.resources[0].used,1);
}
