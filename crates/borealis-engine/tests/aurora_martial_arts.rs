//! GitHub #125: Martial Arts for monks built from Aurora-format content. Aurora's Martial Arts
//! feature carries no `martial_arts` rule, only the `martial arts:dice` stat (the die's sides),
//! so the engine falls back to that stat: the die and Dexterity apply to the Unarmed Strike and
//! to monk weapons while the monk wears no armour and holds no shield. Covered: a 2024 monk
//! class with its own ids beside the bundled SRD 5.2.1 Monk, and a 2014 monk whose class and
//! Martial Arts replace the bundled SRD 5.1 ones (same ids). The XML is a synthetic fixture
//! (invented text), converted as an import is.

use borealis_content::{ContentFile, ContentStoreBuilder, PackOrigin, Ruleset};
use borealis_engine::commands::{self, slot_key};
use borealis_engine::snapshot::{AttackSnapshot, CharacterSnapshot};
use borealis_engine::state::{CharacterState, Choice};
use borealis_engine::Engine;
use borealis_migrate::{convert_xml, Document};
use std::path::Path;
use std::sync::OnceLock;

const MONK_2014: &str = "ID_WOTC_PHB_CLASS_MONK";
const MONK_2024_SRD: &str = "ID_2024_CLASS_MONK";
const MONK_2024_AURORA: &str = "ID_T_125_AURORA_CLASS_MONK";
const HUMAN_2014: &str = "ID_RACE_HUMAN";
const HUMAN_2024: &str = "ID_2024_SPECIES_HUMAN";

/// The attack and damage stats Aurora's Martial Arts feature also carries.
const ATTACK_STATS: &str = r#"
      <stat name="martial arts:attack" value="strength:modifier" bonus="martial arts" />
      <stat name="martial arts:attack" value="dexterity:modifier" bonus="martial arts" />
      <stat name="martial arts:damage" value="strength:modifier" bonus="martial arts" />
      <stat name="martial arts:damage" value="dexterity:modifier" bonus="martial arts" />"#;

fn converted(xml: &str, name: &str, ruleset: Ruleset) -> ContentFile {
    let conv = convert_xml(xml, name);
    let Some(Document::Content(mut file)) = conv.document else {
        panic!("converted: {:?}", conv.issues)
    };
    file.ruleset = Some(ruleset);
    file
}

/// A 2024 monk class of its own (Aurora's 2024 ids), d6 from level 1 and d8 from level 5.
fn aurora_2024() -> ContentFile {
    let xml = format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<elements>
  <element name="Monk" type="Class" source="Test Handbook 2024" id="{MONK_2024_AURORA}">
    <description><p>Synthetic.</p></description>
    <setters><set name="hd">d8</set></setters>
    <rules>
      <grant type="Class Feature" id="ID_WOTC_PHB24_CLASS_FEATURE_MONK_MARTIAL_ARTS" level="1" />
    </rules>
  </element>
  <element name="Martial Arts" type="Class Feature" source="Test Handbook 2024" id="ID_WOTC_PHB24_CLASS_FEATURE_MONK_MARTIAL_ARTS">
    <description><p>Synthetic fighting style.</p></description>
    <rules>{ATTACK_STATS}
      <stat name="martial arts:dice" value="6" bonus="martial arts" />
      <stat name="martial arts:dice" value="8" bonus="martial arts" level="5" />
    </rules>
  </element>
</elements>"#
    );
    converted(&xml, "aurora-2024.xml", Ruleset::Dnd2024)
}

/// A 2014 monk class and Martial Arts under the ids the bundled SRD 5.1 Monk uses, d4 from
/// level 1 and d6 from level 5.
fn aurora_2014() -> ContentFile {
    let xml = format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<elements>
  <element name="Monk" type="Class" source="Test Handbook" id="{MONK_2014}">
    <description><p>Synthetic.</p></description>
    <setters><set name="hd">d8</set></setters>
    <rules>
      <grant type="Class Feature" id="ID_WOTC_PHB_CLASS_FEATURE_MONK_MARTIAL_ARTS" level="1" />
    </rules>
  </element>
  <element name="Martial Arts" type="Class Feature" source="Test Handbook" id="ID_WOTC_PHB_CLASS_FEATURE_MONK_MARTIAL_ARTS">
    <description><p>Synthetic fighting style.</p></description>
    <rules>{ATTACK_STATS}
      <stat name="martial arts:dice" value="4" bonus="martial arts" />
      <stat name="martial arts:dice" value="6" bonus="martial arts" level="5" />
    </rules>
  </element>
</elements>"#
    );
    converted(&xml, "aurora-2014.xml", Ruleset::Dnd2014)
}

fn engine() -> &'static Engine {
    static E: OnceLock<Engine> = OnceLock::new();
    E.get_or_init(|| {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
        let mut b = ContentStoreBuilder::new();
        for pack in ["core", "srd-5.1", "srd-5.2.1"] {
            b = b.add_pack_dir(&root.join(pack)).expect("bundled pack");
        }
        b = b.add_file("aurora-2014.json", PackOrigin::Custom, aurora_2014());
        b = b.add_file("aurora-2024.json", PackOrigin::Custom, aurora_2024());
        Engine::new(&b.build())
    })
}

fn select(e: &Engine, s: &CharacterState, name: &str, id: &str) -> CharacterState {
    let key = slot_key(&e.derive(s), "ID_LEVEL_1", name, 1).expect(name);
    commands::select(e, s, &key, Choice::Element(id.into()))
        .unwrap_or_else(|err| panic!("{id}: {err}"))
        .state
}

/// A monk with Strength 10 and Dexterity 16 (before racial bonuses) at `level`.
fn monk(ruleset: Ruleset, class: &str, level: u32) -> CharacterState {
    let e = engine();
    let human = if ruleset == Ruleset::Dnd2024 {
        HUMAN_2024
    } else {
        HUMAN_2014
    };
    let mut s = commands::new_character(e, ruleset);
    s = select(e, &s, "Race", human);
    s = select(e, &s, "Class", class);
    s.abilities.base = [10, 16, 14, 10, 14, 8];
    while s.level() < level {
        s = commands::level_up_main(e, &s, None)
            .expect("level up")
            .state;
    }
    commands::apply_defaults(e, &s)
}

/// `s` with `item` added and equipped.
fn equipped(s: &CharacterState, item: &str) -> CharacterState {
    let e = engine();
    let s = commands::add_item(e, s, item, 1).expect(item).state;
    let uid = s.inventory.items.last().expect("added").uid.clone();
    commands::equip(e, &s, &uid, None).expect("equip").state
}

fn attack<'a>(snap: &'a CharacterSnapshot, name: &str) -> &'a AttackSnapshot {
    snap.attacks
        .iter()
        .find(|a| a.name == name)
        .unwrap_or_else(|| panic!("{name} row: {:?}", snap.attacks))
}

fn mod_of(snap: &CharacterSnapshot, ability: usize) -> i32 {
    (snap.abilities[ability].score - 10).div_euclid(2)
}

/// The die, Dexterity on the Unarmed Strike and on a Club (a simple melee weapon, not finesse).
fn assert_martial_arts(ruleset: Ruleset, class: &str, level: u32, die: &str) {
    let club = if ruleset == Ruleset::Dnd2024 {
        "ID_2024_WEAPON_CLUB"
    } else {
        "ID_WOTC_PHB_WEAPON_CLUB"
    };
    let s = equipped(&monk(ruleset, class, level), club);
    let snap = engine().derive(&s);
    let arts = snap
        .martial_arts
        .as_ref()
        .unwrap_or_else(|| panic!("{class} level {level} has Martial Arts"));
    assert_eq!(arts.die, die, "{class} level {level}");
    assert!(arts.active, "no armour, no shield");
    assert!(arts.bonus_unarmed_strike);
    let dex = mod_of(&snap, 1);
    assert!(dex > mod_of(&snap, 0), "Dexterity is the better ability");

    let unarmed = attack(&snap, "Unarmed Strike");
    assert_eq!(unarmed.ability, "dexterity", "{class}: {unarmed:?}");
    assert_eq!(unarmed.damage, format!("{die}+{dex} bludgeoning"));

    let club = attack(&snap, "Club");
    assert_eq!(club.ability, "dexterity", "{class}: {club:?}");
    assert!(
        club.damage.starts_with(&format!("{die}+{dex} ")),
        "{class}: the Martial Arts die replaces the Club's d4: {club:?}"
    );
}

#[test]
fn an_aurora_format_2024_monk_gets_martial_arts_from_its_dice_stat() {
    assert_martial_arts(Ruleset::Dnd2024, MONK_2024_AURORA, 1, "1d6");
    assert_martial_arts(Ruleset::Dnd2024, MONK_2024_AURORA, 5, "1d8");
}

#[test]
fn an_aurora_format_2014_monk_replacing_the_srd_one_gets_martial_arts_and_an_unarmed_strike() {
    assert_martial_arts(Ruleset::Dnd2014, MONK_2014, 1, "1d4");
    assert_martial_arts(Ruleset::Dnd2014, MONK_2014, 5, "1d6");
}

#[test]
fn the_srd_monk_keeps_its_own_martial_arts_rule() {
    assert_martial_arts(Ruleset::Dnd2024, MONK_2024_SRD, 1, "1d6");
    assert_martial_arts(Ruleset::Dnd2024, MONK_2024_SRD, 5, "1d8");
}

#[test]
fn armour_or_a_shield_switches_the_stat_based_martial_arts_off() {
    for (ruleset, class, gear) in [
        (
            Ruleset::Dnd2024,
            MONK_2024_AURORA,
            "ID_2024_ARMOR_LEATHER_ARMOR",
        ),
        (Ruleset::Dnd2024, MONK_2024_AURORA, "ID_2024_ARMOR_SHIELD"),
        (Ruleset::Dnd2014, MONK_2014, "ID_WOTC_ARMOR_LIGHT_LEATHER"),
        (Ruleset::Dnd2014, MONK_2014, "ID_WOTC_GEAR_SHIELD"),
    ] {
        let snap = engine().derive(&equipped(&monk(ruleset, class, 1), gear));
        let arts = snap.martial_arts.as_ref().expect("Martial Arts");
        assert!(!arts.active, "{class} with {gear}");
        let unarmed = attack(&snap, "Unarmed Strike");
        assert_eq!(
            unarmed.ability, "strength",
            "{class} with {gear}: {unarmed:?}"
        );
        let amount = unarmed.damage.split_whitespace().next().unwrap_or("");
        assert!(
            !amount.contains('d'),
            "{class} with {gear}: flat damage, no die: {unarmed:?}"
        );
    }
}

#[test]
fn a_character_without_martial_arts_gets_none() {
    let snap = engine().derive(&monk(Ruleset::Dnd2024, "ID_2024_CLASS_FIGHTER", 1));
    assert!(snap.martial_arts.is_none());
}
