//! A feature that widens Martial Arts (`martial_arts_extend`): more weapons count as Monk weapons, and
//! light armor (without a shield) no longer switches the Monk's features off. Both editions, with an
//! invented subclass; the same Monk before the subclass is the comparison.

use borealis_content::{ContentFile, ContentStoreBuilder, PackOrigin, Ruleset};
use borealis_engine::commands::{self, slot_key};
use borealis_engine::snapshot::{AttackSnapshot, CharacterSnapshot};
use borealis_engine::state::{CharacterState, Choice};
use borealis_engine::Engine;
use serde_json::json;
use std::path::Path;
use std::sync::OnceLock;

/// The ids one edition uses.
struct Edition {
    ruleset: Ruleset,
    human: &'static str,
    class: &'static str,
    subclass: &'static str,
    subclass_tag: &'static str,
    longsword: &'static str,
    longbow: &'static str,
    leather: &'static str,
    medium: &'static str,
    shield: &'static str,
}

const EDITIONS: [Edition; 2] = [
    Edition {
        ruleset: Ruleset::Dnd2024,
        human: "ID_2024_SPECIES_HUMAN",
        class: "ID_2024_CLASS_MONK",
        subclass: "ID_T_ARMORED_FIST_2024",
        subclass_tag: "Monk Subclass",
        longsword: "ID_2024_WEAPON_LONGSWORD",
        longbow: "ID_2024_WEAPON_LONGBOW",
        leather: "ID_2024_ARMOR_LEATHER_ARMOR",
        medium: "ID_2024_ARMOR_HIDE_ARMOR",
        shield: "ID_2024_ARMOR_SHIELD",
    },
    Edition {
        ruleset: Ruleset::Dnd2014,
        human: "ID_RACE_HUMAN",
        class: "ID_WOTC_PHB_CLASS_MONK",
        subclass: "ID_T_ARMORED_FIST_2014",
        subclass_tag: "Monastic Tradition",
        longsword: "ID_WOTC_PHB_WEAPON_LONGSWORD",
        longbow: "ID_WOTC_PHB_WEAPON_LONGBOW",
        leather: "ID_WOTC_ARMOR_LIGHT_LEATHER",
        medium: "ID_WOTC_ARMOR_MEDIUM_HIDE_ARMOR",
        shield: "ID_WOTC_GEAR_SHIELD",
    },
];

/// Martial melee weapons and the Longbow are Monk weapons, and light armor is fine.
fn pack(ed: &Edition) -> ContentFile {
    let ruleset = serde_json::to_value(ed.ruleset).expect("ruleset");
    serde_json::from_value(json!({
        "format": "borealis-content/1",
        "ruleset": ruleset,
        "info": {"name": "Armored Fist"},
        "elements": [{
            "id": ed.subclass, "name": "Armored Fist", "type": "Archetype", "source": "Test",
            "supports": [ed.subclass_tag],
            "rules": [{
                "kind": "martial_arts_extend",
                "weapon_kinds": ["Martial Melee"],
                "weapons": [ed.longbow],
                "light_armor": true
            }]
        }]
    }))
    .expect("content file")
}

fn engine() -> &'static Engine {
    static ENGINE: OnceLock<Engine> = OnceLock::new();
    ENGINE.get_or_init(|| {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
        let mut b = ContentStoreBuilder::new();
        for dir in ["core", "srd-5.1", "srd-5.2.1"] {
            b = b.add_pack_dir(&root.join(dir)).expect("bundled pack");
        }
        for (i, ed) in EDITIONS.iter().enumerate() {
            b = b.add_file(format!("fist-{i}.json"), PackOrigin::Custom, pack(ed));
        }
        Engine::new(&b.build())
    })
}

fn pick(s: &CharacterState, slot: &str, id: &str) -> CharacterState {
    let key = engine()
        .derive(s)
        .slots
        .iter()
        .find(|x| x.name == slot)
        .map(|x| x.key.clone())
        .or_else(|| slot_key(&engine().derive(s), "ID_LEVEL_1", slot, 1))
        .unwrap_or_else(|| panic!("no {slot} slot"));
    commands::select(engine(), s, &key, Choice::Element(id.into()))
        .unwrap_or_else(|e| panic!("select {id}: {e}"))
        .state
}

/// A level 5 Monk with Dexterity above Strength, with or without the subclass.
fn monk(ed: &Edition, extended: bool) -> CharacterState {
    monk_at(ed, extended, 5)
}

fn monk_at(ed: &Edition, extended: bool, level: u32) -> CharacterState {
    let e = engine();
    let mut s = commands::new_character(e, ed.ruleset);
    s = pick(&s, "Race", ed.human);
    s = pick(&s, "Class", ed.class);
    s.abilities.base = [10, 16, 14, 10, 14, 8];
    while s.level() < level {
        s = commands::level_up_main(e, &s, None)
            .expect("level up")
            .state;
    }
    if extended {
        s = pick(&s, "Monastic Tradition", ed.subclass);
    }
    s
}

fn with(s: &CharacterState, items: &[&str]) -> CharacterSnapshot {
    let e = engine();
    let mut s = s.clone();
    for item in items {
        s = commands::add_item(e, &s, item, 1).expect(item).state;
        let uid = s.inventory.items.last().expect("added").uid.clone();
        s = commands::equip(e, &s, &uid, None).expect("equip").state;
    }
    e.derive(&s)
}

fn attack<'a>(snap: &'a CharacterSnapshot, name: &str) -> &'a AttackSnapshot {
    snap.attacks
        .iter()
        .find(|a| a.name == name)
        .unwrap_or_else(|| panic!("{name} row: {:?}", snap.attacks))
}

fn active(snap: &CharacterSnapshot) -> bool {
    snap.martial_arts.as_ref().expect("Martial Arts").active
}

#[test]
fn added_weapons_use_dexterity_and_the_martial_arts_die() {
    for ed in &EDITIONS {
        let plain = with(&monk(ed, false), &[ed.longsword]);
        assert_eq!(attack(&plain, "Longsword").ability, "strength");
        let wide = with(&monk(ed, true), &[ed.longsword]);
        let sword = attack(&wide, "Longsword");
        assert_eq!(sword.ability, "dexterity", "{sword:?}");
        // the d6 or d8 of this level never shrinks the weapon's own d8
        assert!(sword.damage.starts_with("1d8+"), "{sword:?}");
    }
}

#[test]
fn a_named_ranged_weapon_takes_the_martial_arts_die() {
    for (ed, die) in EDITIONS.iter().zip(["1d12+", "1d10+"]) {
        let plain = with(&monk_at(ed, false, 17), &[ed.longbow]);
        assert!(attack(&plain, "Longbow").damage.starts_with("1d8+"));
        let wide = with(&monk_at(ed, true, 17), &[ed.longbow]);
        let bow = attack(&wide, "Longbow");
        assert!(bow.damage.starts_with(die), "{bow:?}");
    }
}

#[test]
fn light_armor_keeps_martial_arts_and_unarmored_movement() {
    for ed in &EDITIONS {
        let bare = with(&monk(ed, true), &[]);
        let leather = with(&monk(ed, true), &[ed.leather]);
        assert!(active(&leather));
        assert_eq!(attack(&leather, "Unarmed Strike").ability, "dexterity");
        assert_eq!(leather.speed.walk, bare.speed.walk);

        let plain = with(&monk(ed, false), &[ed.leather]);
        assert!(!active(&plain), "without the feature armor still ends it");
        assert_eq!(plain.speed.walk, bare.speed.walk - 10);
    }
}

#[test]
fn heavier_armor_or_a_shield_still_ends_it() {
    for ed in &EDITIONS {
        let bare = with(&monk(ed, true), &[]);
        for gear in [
            vec![ed.medium],
            vec![ed.shield],
            vec![ed.leather, ed.shield],
        ] {
            let snap = with(&monk(ed, true), &gear);
            assert!(!active(&snap), "{gear:?}");
            assert_eq!(snap.speed.walk, bare.speed.walk - 10, "{gear:?}");
        }
    }
}
