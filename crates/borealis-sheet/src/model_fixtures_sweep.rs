//! A sweep of generated characters for the one-page and layout property tests: every SRD class
//! at levels 1, 3, 5, 10 and 20 in both editions, plus multiclass characters. Each takes the first
//! offered option of every open choice (subclass, skills, feats, spells…), its starting
//! equipment (2024 packages, option A; a class kit in 2014) with everything equipped that can be.

use crate::model_fixtures_demo::{app_store, sheet_of};
use crate::model_types::SheetData;
use borealis_character::Character;
use borealis_content::{ContentStore, Ruleset};
use borealis_engine::commands::{self, slot_key};
use borealis_engine::state::CharacterState;
use borealis_engine::{Choice, Engine};
use std::collections::HashSet;
use std::sync::OnceLock;

/// The SRD classes (id suffix).
pub(crate) const CLASSES: [&str; 12] = [
    "BARBARIAN",
    "BARD",
    "CLERIC",
    "DRUID",
    "FIGHTER",
    "MONK",
    "PALADIN",
    "RANGER",
    "ROGUE",
    "SORCERER",
    "WARLOCK",
    "WIZARD",
];

/// The levels the sweep prints.
pub(crate) const LEVELS: [u32; 5] = [1, 3, 5, 10, 20];

/// Multiclass characters of the sweep: (first class, its levels, second class, its levels).
pub(crate) const MULTICLASS: [(&str, u32, &str, u32); 4] = [
    ("FIGHTER", 5, "WIZARD", 5),
    ("PALADIN", 6, "WARLOCK", 3),
    ("CLERIC", 10, "WIZARD", 10),
    ("ROGUE", 4, "RANGER", 4),
];

/// Ability scores of the multiclass characters.
const MULTICLASS_SCORES: [i32; 6] = [14, 14, 13, 14, 14, 14];

/// Upper bound on the choices one character makes (level 20 casters make about 120).
const MAX_CHOICES: usize = 400;

const RACES_2014: [&str; 9] = [
    "ID_RACE_HUMAN",
    "ID_SRD_RACE_DWARF",
    "ID_RACE_ELF",
    "ID_RACE_HALFLING",
    "ID_RACE_DRAGONBORN",
    "ID_RACE_GNOME",
    "ID_RACE_HALFELF",
    "ID_RACE_HALFORC",
    "ID_RACE_TIEFLING",
];

const SPECIES_2024: [&str; 9] = [
    "ID_2024_SPECIES_HUMAN",
    "ID_2024_SPECIES_DWARF",
    "ID_2024_SPECIES_ELF",
    "ID_2024_SPECIES_HALFLING",
    "ID_2024_SPECIES_DRAGONBORN",
    "ID_2024_SPECIES_GNOME",
    "ID_2024_SPECIES_GOLIATH",
    "ID_2024_SPECIES_ORC",
    "ID_2024_SPECIES_TIEFLING",
];

const BACKGROUNDS_2024: [&str; 4] = [
    "ID_2024_BACKGROUND_ACOLYTE",
    "ID_2024_BACKGROUND_CRIMINAL",
    "ID_2024_BACKGROUND_SAGE",
    "ID_2024_BACKGROUND_SOLDIER",
];

/// One store for every sweep character (loading the packs is the slow part).
fn shared_store() -> &'static ContentStore {
    static STORE: OnceLock<ContentStore> = OnceLock::new();
    STORE.get_or_init(app_store)
}

/// Standard array with 15 in the class's main ability (STR DEX CON INT WIS CHA).
fn scores(class: &str) -> [i32; 6] {
    match class {
        "BARBARIAN" | "FIGHTER" | "PALADIN" => [15, 12, 14, 8, 10, 13],
        "MONK" | "RANGER" | "ROGUE" => [10, 15, 14, 12, 13, 8],
        "CLERIC" | "DRUID" => [12, 10, 14, 8, 15, 13],
        "WIZARD" => [8, 13, 14, 15, 12, 10],
        _ => [8, 13, 14, 10, 12, 15],
    }
}

/// A 2014 class kit (the SRD 5.1 pack has no starting-equipment packages).
fn kit_2014(class: &str) -> &'static [&'static str] {
    match class {
        "BARBARIAN" => &[
            "ID_WOTC_PHB_WEAPON_GREATAXE",
            "ID_WOTC_PHB_WEAPON_HANDAXE",
            "ID_WOTC_PHB_WEAPON_JAVELIN",
        ],
        "BARD" => &[
            "ID_WOTC_PHB_WEAPON_RAPIER",
            "ID_WOTC_PHB_WEAPON_DAGGER",
            "ID_WOTC_ARMOR_LIGHT_LEATHER",
        ],
        "CLERIC" => &[
            "ID_WOTC_PHB_WEAPON_MACE",
            "ID_WOTC_ARMOR_MEDIUM_SCALE_MAIL",
            "ID_WOTC_GEAR_SHIELD",
            "ID_WOTC_PHB_WEAPON_CROSSBOW_LIGHT",
        ],
        "DRUID" => &[
            "ID_WOTC_PHB_WEAPON_SCIMITAR",
            "ID_WOTC_ARMOR_LIGHT_LEATHER",
            "ID_WOTC_GEAR_SHIELD",
        ],
        "FIGHTER" => &[
            "ID_WOTC_PHB_WEAPON_LONGSWORD",
            "ID_WOTC_ARMOR_HEAVY_CHAIN_MAIL",
            "ID_WOTC_GEAR_SHIELD",
            "ID_WOTC_PHB_WEAPON_CROSSBOW_LIGHT",
            "ID_WOTC_PHB_WEAPON_HANDAXE",
        ],
        "MONK" => &["ID_WOTC_PHB_WEAPON_SHORTSWORD", "ID_WOTC_PHB_WEAPON_DART"],
        "PALADIN" => &[
            "ID_WOTC_PHB_WEAPON_LONGSWORD",
            "ID_WOTC_ARMOR_HEAVY_CHAIN_MAIL",
            "ID_WOTC_GEAR_SHIELD",
            "ID_WOTC_PHB_WEAPON_JAVELIN",
        ],
        "RANGER" => &[
            "ID_WOTC_PHB_WEAPON_SHORTSWORD",
            "ID_WOTC_PHB_WEAPON_LONGBOW",
            "ID_WOTC_ARMOR_MEDIUM_SCALE_MAIL",
        ],
        "ROGUE" => &[
            "ID_WOTC_PHB_WEAPON_RAPIER",
            "ID_WOTC_PHB_WEAPON_SHORTBOW",
            "ID_WOTC_PHB_WEAPON_DAGGER",
            "ID_WOTC_ARMOR_LIGHT_LEATHER",
        ],
        "SORCERER" | "WIZARD" => &[
            "ID_WOTC_PHB_WEAPON_QUARTERSTAFF",
            "ID_WOTC_PHB_WEAPON_DAGGER",
        ],
        _ => &[
            "ID_WOTC_PHB_WEAPON_CROSSBOW_LIGHT",
            "ID_WOTC_PHB_WEAPON_DAGGER",
            "ID_WOTC_ARMOR_LIGHT_LEATHER",
        ],
    }
}

fn select_in(e: &Engine, s: &CharacterState, owner: &str, name: &str, id: &str) -> CharacterState {
    let snap = e.derive(s);
    let key = slot_key(&snap, owner, name, 1).unwrap_or_else(|| panic!("no {name} slot"));
    commands::select(e, s, &key, Choice::Element(id.into()))
        .unwrap_or_else(|err| panic!("{name} {id}: {err}"))
        .state
}

fn pick_type(e: &Engine, s: &CharacterState, ty: &str, id: &str) -> CharacterState {
    let snap = e.derive(s);
    let key = snap
        .slots
        .iter()
        .find(|x| x.ty == ty && x.chosen.is_none() && x.options.iter().any(|o| o.id == id))
        .map(|x| x.key.clone())
        .unwrap_or_else(|| panic!("no open {ty} slot offering {id}"));
    commands::select(e, s, &key, Choice::Element(id.into()))
        .unwrap_or_else(|err| panic!("{ty} {id}: {err}"))
        .state
}

/// Take the first option that works of every open choice, until none is left.
fn fill_choices(e: &Engine, mut s: CharacterState) -> CharacterState {
    let mut stuck = HashSet::new();
    for _ in 0..MAX_CHOICES {
        let snap = e.derive(&s);
        let Some(slot) = snap
            .slots
            .iter()
            .find(|x| x.chosen.is_none() && !x.options.is_empty() && !stuck.contains(&x.key))
        else {
            break;
        };
        let next = slot.options.iter().find_map(|o| {
            commands::select(e, &s, &slot.key, Choice::Element(o.id.clone()))
                .ok()
                .map(|r| r.state)
        });
        match next {
            Some(n) => s = n,
            None => {
                stuck.insert(slot.key.clone());
            }
        }
    }
    s
}

/// Starting equipment: every offered package's option A (2024), else the class kit; then
/// equip whatever can be.
fn gear(e: &Engine, mut s: CharacterState, class: &str) -> CharacterState {
    let packages = e.derive(&s).equipment_packages;
    if packages.is_empty() {
        for id in kit_2014(class) {
            s = commands::add_item(e, &s, id, 1).expect("kit item").state;
        }
    }
    for p in packages.iter().filter(|p| p.chosen.is_none()) {
        if let Some(o) = p.options.first() {
            if let Ok(r) = commands::choose_equipment_package(e, &s, &p.package, &o.id) {
                s = r.state;
            }
        }
    }
    let uids: Vec<String> = s.inventory.items.iter().map(|i| i.uid.clone()).collect();
    for uid in uids {
        if let Ok(r) = commands::equip(e, &s, &uid, None) {
            s = r.state;
        }
    }
    s
}

fn class_id(ruleset: Ruleset, class: &str) -> String {
    match ruleset {
        Ruleset::Dnd2014 => format!("ID_WOTC_PHB_CLASS_{class}"),
        _ => format!("ID_2024_CLASS_{class}"),
    }
}

fn multiclass_id(ruleset: Ruleset, class: &str) -> String {
    match ruleset {
        Ruleset::Dnd2014 => format!("ID_WOTC_PHB_MULTICLASS_{class}"),
        _ => format!("ID_2024_MULTICLASS_{class}"),
    }
}

/// A new character of `class` at level 1, `variant` picking the species and background.
fn start(e: &Engine, ruleset: Ruleset, class: &str, variant: usize) -> CharacterState {
    let mut s = commands::new_character(e, ruleset);
    s.options.push("ID_INTERNAL_OPTION_ALLOW_AVERAGE_HP".into());
    s.options
        .push("ID_INTERNAL_OPTION_ALLOW_MULTICLASSING".into());
    s.options.push("ID_INTERNAL_OPTION_ALLOW_FEATS".into());
    s.abilities.base = scores(class);
    let (race, bg) = match ruleset {
        Ruleset::Dnd2014 => (
            RACES_2014[variant % RACES_2014.len()].to_string(),
            "ID_BACKGROUND_ACOLYTE".to_string(),
        ),
        _ => (
            SPECIES_2024[variant % SPECIES_2024.len()].to_string(),
            BACKGROUNDS_2024[variant % BACKGROUNDS_2024.len()].to_string(),
        ),
    };
    for (name, id) in [
        ("Race", race),
        ("Class", class_id(ruleset, class)),
        ("Background", bg),
    ] {
        s = select_in(e, &s, "ID_LEVEL_1", name, &id);
    }
    s
}

fn finish(e: &Engine, s: CharacterState, class: &str, name: String) -> SheetData {
    let s = gear(e, fill_choices(e, s), class);
    let mut c = Character::new(name);
    c.build = s;
    sheet_of(&c, shared_store())
}

/// `class` at `level` in `ruleset`.
pub(crate) fn single(ruleset: Ruleset, class: &str, level: u32) -> SheetData {
    let e = Engine::new(shared_store());
    let variant = CLASSES.iter().position(|c| *c == class).unwrap_or(0) + level as usize;
    let mut s = start(&e, ruleset, class, variant);
    for _ in 1..level {
        s = fill_choices(&e, s);
        s = commands::level_up_main(&e, &s, None)
            .expect("level up")
            .state;
    }
    finish(&e, s, class, format!("{class} {level}"))
}

/// `first` at `a` levels, then `second` at `b` levels, in `ruleset`.
pub(crate) fn multi(ruleset: Ruleset, (first, a, second, b): (&str, u32, &str, u32)) -> SheetData {
    let e = Engine::new(shared_store());
    let mut s = start(&e, ruleset, first, a as usize);
    // 13 or more everywhere, so both classes' multiclass prerequisites are met.
    s.abilities.base = MULTICLASS_SCORES;
    for _ in 1..a {
        s = fill_choices(&e, s);
        s = commands::level_up_main(&e, &s, None)
            .expect("level up")
            .state;
    }
    s = fill_choices(&e, s);
    s = commands::level_up_new_multiclass(&e, &s, None)
        .expect("multiclass")
        .state;
    let at = s.level();
    s = pick_type(&e, &s, "Multiclass", &multiclass_id(ruleset, second));
    for _ in 1..b {
        s = fill_choices(&e, s);
        s = commands::level_up_multiclass(&e, &s, at, None)
            .expect("multiclass level")
            .state;
    }
    finish(&e, s, first, format!("{first} {a} / {second} {b}"))
}

/// Every sweep character of `ruleset` (name, sheet model).
pub(crate) fn sweep(ruleset: Ruleset) -> Vec<(String, SheetData)> {
    let ed = if ruleset == Ruleset::Dnd2014 {
        "2014"
    } else {
        "2024"
    };
    let mut out = Vec::new();
    for class in CLASSES {
        for level in LEVELS {
            out.push((
                format!("{class} {level} ({ed})"),
                single(ruleset, class, level),
            ));
        }
    }
    for m in MULTICLASS {
        out.push((
            format!("{} {} / {} {} ({ed})", m.0, m.1, m.2, m.3),
            multi(ruleset, m),
        ));
    }
    out
}
