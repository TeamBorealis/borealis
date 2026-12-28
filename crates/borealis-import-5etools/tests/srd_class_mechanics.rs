//! GitHub #133: every engine rule kind the bundled SRD class and subclass features use is either
//! a play mechanic an imported SRD feature takes, or something the import states itself. A new
//! kind in the bundled classes must be put on one of the two lists. The Barbarian the issue
//! reports is built and played with the bundled SRD packs switched off.

use borealis_content::{ContentFile, ContentStoreBuilder, Rule, Ruleset};
use borealis_engine::commands::{self, slot_key};
use borealis_engine::{CharacterSnapshot, Choice, Engine};
use borealis_import_5etools::srd_mechanics::{
    IMPORTED_KINDS, MECHANIC_KINDS, TRAIT_IMPORTED_KINDS, TRAIT_KINDS,
};
use borealis_import_5etools::{import_folder, ImportOptions};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

fn json_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).expect("content dir").flatten() {
        let path = entry.path();
        if path.is_dir() {
            json_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "json") {
            out.push(path);
        }
    }
}

fn bundled_kinds(types: &[&str]) -> BTreeSet<String> {
    let content = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let mut files = Vec::new();
    json_files(&content.join("srd-5.1"), &mut files);
    json_files(&content.join("srd-5.2.1"), &mut files);
    files
        .iter()
        .filter_map(|p| std::fs::read_to_string(p).ok())
        .filter_map(|t| ContentFile::from_json_str(&t).ok())
        .flat_map(|f| f.elements)
        .filter(|e| types.contains(&e.ty.as_str()))
        .flat_map(|e| e.rules)
        .filter_map(|r| match r {
            Rule::Custom(c) => Some(c.kind),
            _ => None,
        })
        .collect()
}

#[test]
fn every_rule_kind_of_the_bundled_classes_is_taken_or_stated_by_the_import() {
    assert_listed(
        &["Class Feature", "Archetype Feature"],
        &MECHANIC_KINDS,
        &IMPORTED_KINDS,
    );
}

#[test]
fn every_rule_kind_of_the_bundled_species_and_feats_is_taken_or_stated_by_the_import() {
    assert_listed(
        &["Species", "Racial Trait", "Species Trait Option", "Feat"],
        &TRAIT_KINDS,
        &TRAIT_IMPORTED_KINDS,
    );
}

fn assert_listed(types: &[&str], taken: &[&str], stated: &[&str]) {
    let kinds = bundled_kinds(types);
    assert!(kinds.contains("resource"), "no bundled rules read");
    let listed: BTreeSet<String> = taken
        .iter()
        .chain(stated)
        .map(ToString::to_string)
        .collect();
    assert_eq!(
        kinds.difference(&listed).collect::<Vec<_>>(),
        Vec::<&String>::new(),
        "kinds on neither list"
    );
    assert_eq!(
        listed.difference(&kinds).collect::<Vec<_>>(),
        Vec::<&String>::new(),
        "listed kinds no bundled element uses"
    );
}

// ---- an imported SRD Barbarian plays like the bundled one, with the SRD packs switched off ----

const SCORES: [i32; 6] = [16, 14, 14, 10, 12, 8];

fn write(dir: &Path, rel: &str, v: &Value) {
    let p = dir.join(rel);
    std::fs::create_dir_all(p.parent().expect("parent")).expect("folder");
    std::fs::write(p, v.to_string()).expect("file");
}

/// A 5etools-format 2024 Barbarian with two features, flagged as SRD or not.
fn barbarian(dir: &Path, srd: bool) {
    let feature = |name: &str, level: u32| {
        json!({"name": name, "source": "XPHB", "srd52": srd, "className": "Barbarian",
               "classSource": "XPHB", "level": level, "entries": ["A feature."]})
    };
    let bonus = |v: i64| json!({"type": "bonus", "value": v});
    let rows: Vec<Value> = (1..=20)
        .map(|l| {
            let rages = [(17, 6), (12, 5), (6, 4), (3, 3)]
                .iter()
                .find(|(at, _)| l >= *at)
                .map_or(2, |(_, n)| *n);
            let damage = [(16, 4), (9, 3)]
                .iter()
                .find(|(at, _)| l >= *at)
                .map_or(2, |(_, n)| *n);
            json!([rages.to_string(), bonus(damage)])
        })
        .collect();
    write(
        dir,
        "class/index.json",
        &json!({"barbarian": "class-barbarian.json"}),
    );
    write(
        dir,
        "class/class-barbarian.json",
        &json!({
            "class": [{"name": "Barbarian", "source": "XPHB", "srd52": srd, "edition": "one",
                "hd": {"number": 1, "faces": 12}, "proficiency": ["str", "con"],
                "classTableGroups": [{"colLabels": ["Rages", "Rage Damage"], "rows": rows}],
                "classFeatures": ["Rage|Barbarian|XPHB|1", "Danger Sense|Barbarian|XPHB|2"]}],
            "classFeature": [feature("Rage", 1), feature("Danger Sense", 2)]
        }),
    );
}

fn built(srd: bool, level: u32) -> CharacterSnapshot {
    let tmp = tempfile::tempdir().expect("tmp");
    let content = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let data = tmp.path().join("data");
    barbarian(&data, srd);
    let options = ImportOptions {
        srd_dirs: vec![content.join("srd-5.1"), content.join("srd-5.2.1")],
        ..ImportOptions::default()
    };
    let result = import_folder(&data, &options).expect("import");
    let mut builder = ContentStoreBuilder::new()
        .add_pack_dir(&content.join("core"))
        .expect("core");
    for pack in &result.packs {
        let dir = pack.write_to(&tmp.path().join("packs")).expect("write");
        builder = builder.add_pack_dir(&dir).expect("imported pack");
    }
    let store = builder.build();
    let e = Engine::new(&store);
    let s = commands::new_character(&e, Ruleset::Dnd2024);
    let s = commands::set_base_scores(&e, &s, SCORES)
        .expect("scores")
        .state;
    let key = slot_key(&e.derive(&s), "ID_LEVEL_1", "Class", 1).expect("class slot");
    let class = Choice::Element("ID_5ET_XPHB_CLASS_BARBARIAN".into());
    let mut s = commands::select(&e, &s, &key, class).expect("class").state;
    for _ in 1..level {
        s = commands::level_up_main(&e, &s, None).expect("level").state;
    }
    e.derive(&s)
}

#[test]
fn an_imported_2024_rage_has_its_uses_state_and_advantages() {
    for (level, uses) in [(1, 2), (3, 3), (6, 4), (17, 6)] {
        let snap = built(true, level);
        let rage = snap
            .resources
            .iter()
            .find(|r| r.name == "Rage")
            .unwrap_or_else(|| panic!("no Rage uses at {level}: {:?}", snap.resources));
        assert_eq!(rage.max, uses, "level {level}");
        assert_eq!(rage.short_rest_regain, Some(1));
        assert!(snap.toggles.iter().any(|t| t.name == "Rage"));
        assert!(snap
            .defenses
            .resistances
            .iter()
            .any(|d| d.name == "slashing" && !d.active && d.while_toggle.is_some()));
    }
    assert!(built(true, 2)
        .advantages
        .iter()
        .any(|a| a.source == "Danger Sense" && a.roll == "saving_throw"));
}

#[test]
fn a_class_that_only_shares_the_name_keeps_its_own_rules() {
    let snap = built(false, 3);
    assert!(snap.resources.is_empty(), "{:?}", snap.resources);
    assert!(snap.toggles.is_empty());
    assert!(snap.advantages.is_empty());
}
