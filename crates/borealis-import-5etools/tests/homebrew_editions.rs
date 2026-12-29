//! #139: the edition of a homebrew source comes from what its own name states (IM17), per source:
//! one 5etools-format file can hold a 2014 and a 2024 book. Invented content.

use borealis_content::{Element, Ruleset};
use borealis_import_5etools::{import_folder, scan_folder, ImportOptions, ImportResult};
use serde_json::{json, Value};

/// A data folder holding one homebrew file with these sources (`json` id, full name) and arrays.
fn staged(sources: &[(&str, &str)], arrays: Value) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let brew = dir.path().join("homebrew");
    std::fs::create_dir_all(&brew).unwrap();
    let mut file = arrays;
    file["_meta"] = json!({"sources": sources
        .iter()
        .map(|(id, full)| json!({"json": id, "full": full}))
        .collect::<Vec<_>>()});
    std::fs::write(brew.join("brew.json"), file.to_string()).unwrap();
    dir
}

fn import(dir: &tempfile::TempDir) -> ImportResult {
    import_folder(dir.path(), &ImportOptions::default()).unwrap()
}

/// The edition an element loads with: its own tag, else its file's.
fn edition(result: &ImportResult, find: impl Fn(&Element) -> bool) -> Ruleset {
    result
        .packs
        .iter()
        .flat_map(|p| &p.files)
        .find_map(|f| {
            let el = f.file.elements.iter().find(|e| find(e))?;
            el.ruleset.or(f.file.ruleset)
        })
        .expect("the element is imported, with an edition")
}

fn named(result: &ImportResult, name: &str) -> Ruleset {
    edition(result, |e| e.name == name && e.ty != "Source")
}

fn feat(name: &str, source: &str) -> Value {
    json!({"name": name, "source": source, "entries": ["Text."]})
}

fn spell(name: &str, source: &str) -> Value {
    json!({"name": name, "source": source, "level": 1, "school": "V",
           "time": [{"number": 1, "unit": "action"}], "range": {"type": "point",
           "distance": {"type": "feet", "amount": 60}}, "components": {"v": true},
           "duration": [{"type": "instant"}], "entries": ["Text."]})
}

fn item(name: &str, source: &str) -> Value {
    json!({"name": name, "source": source, "rarity": "rare", "wondrous": true, "entries": ["Text."]})
}

fn monster(name: &str, source: &str) -> Value {
    json!({"name": name, "source": source, "size": ["M"], "type": "beast", "alignment": ["U"],
           "ac": [12], "hp": {"average": 9, "formula": "2d8"}, "speed": {"walk": 30},
           "str": 10, "dex": 14, "con": 10, "int": 2, "wis": 10, "cha": 5, "passive": 10, "cr": "1/4"})
}

#[test]
fn each_source_of_one_file_takes_the_edition_its_name_states() {
    let kinds = |s: &str| {
        (
            feat(&format!("Feat {s}"), s),
            spell(&format!("Spell {s}"), s),
            item(&format!("Item {s}"), s),
            monster(&format!("Monster {s}"), s),
        )
    };
    let (old, new) = (kinds("Ink14"), kinds("Ink24"));
    let dir = staged(
        &[
            ("Ink14", "Ink Almanac (2014)"),
            ("Ink24", "Ink Almanac (2024)"),
        ],
        json!({"feat": [old.0, new.0], "spell": [old.1, new.1], "item": [old.2, new.2],
               "monster": [old.3, new.3]}),
    );
    let result = import(&dir);
    for kind in ["Feat", "Spell", "Item", "Monster"] {
        assert_eq!(
            named(&result, &format!("{kind} Ink14")),
            Ruleset::Dnd2014,
            "{kind}"
        );
        assert_eq!(
            named(&result, &format!("{kind} Ink24")),
            Ruleset::Dnd2024,
            "{kind}"
        );
    }
    let books: Vec<(String, String)> = scan_folder(dir.path())
        .unwrap()
        .into_iter()
        .map(|s| (s.abbr, s.ruleset))
        .collect();
    let row = |a: &str, r: &str| (a.to_string(), r.to_string());
    assert_eq!(books, [row("Ink14", "dnd2014"), row("Ink24", "dnd2024")]);
}

#[test]
fn an_entrys_own_edition_wins_and_a_plain_name_or_year_guesses_nothing() {
    let mut classic = feat("Old Quill", "Ink24");
    classic["edition"] = json!("classic");
    let mut one = feat("New Quill", "Plain");
    one["edition"] = json!("one");
    let dir = staged(
        &[
            ("Ink24", "Ink Almanac (2024)"),
            ("Plain", "Ink Almanac"),
            ("Late", "Ink Almanac 2025"),
        ],
        json!({"feat": [classic, feat("Quill", "Ink24"), one, feat("Plain Quill", "Plain"),
                        feat("Late Quill", "Late")]}),
    );
    let result = import(&dir);
    assert_eq!(named(&result, "Old Quill"), Ruleset::Dnd2014);
    assert_eq!(named(&result, "Quill"), Ruleset::Dnd2024);
    assert_eq!(named(&result, "New Quill"), Ruleset::Dnd2024);
    assert_eq!(named(&result, "Plain Quill"), Ruleset::Dnd2014);
    assert_eq!(named(&result, "Late Quill"), Ruleset::Dnd2014);
    // a book with entries of both editions is itself of the edition its name states
    let book = edition(&result, |e| e.ty == "Source" && e.name.contains("2024"));
    assert_eq!(book, Ruleset::Dnd2024);
}

#[test]
fn a_book_that_names_both_editions_is_offered_to_both() {
    let mut classic = feat("Only Old", "InkBoth");
    classic["edition"] = json!("classic");
    let dir = staged(
        &[("InkBoth", "Ink Almanac (2014/2024)")],
        json!({"feat": [feat("Shared", "InkBoth"), classic], "spell": [spell("Blot", "InkBoth")]}),
    );
    let result = import(&dir);
    assert_eq!(named(&result, "Shared"), Ruleset::Any);
    assert_eq!(named(&result, "Blot"), Ruleset::Any);
    assert_eq!(named(&result, "Only Old"), Ruleset::Dnd2014);
    assert_eq!(edition(&result, |e| e.ty == "Source"), Ruleset::Any);
    // either edition filter keeps them
    for ruleset in [Ruleset::Dnd2014, Ruleset::Dnd2024] {
        let options = ImportOptions {
            ruleset: Some(ruleset),
            ..ImportOptions::default()
        };
        let kept = import_folder(dir.path(), &options).unwrap();
        assert_eq!(named(&kept, "Shared"), Ruleset::Any);
    }
}

#[test]
fn a_book_whose_every_entry_is_for_both_editions_scans_as_both() {
    let dir = staged(
        &[("InkBoth", "Ink Almanac 5e/5.5e")],
        json!({"feat": [feat("Shared", "InkBoth")]}),
    );
    assert_eq!(scan_folder(dir.path()).unwrap()[0].ruleset, "any");
}

#[test]
fn features_follow_the_edition_of_their_own_class_or_subclass() {
    let subclass = |name: &str, source: &str, edition: &str| {
        json!({"name": name, "shortName": name, "source": source, "className": "Wizard",
               "classSource": "PHB", "edition": edition,
               "subclassFeatures": [format!("{name} Drip|Wizard|PHB|{name}|{source}|3")]})
    };
    let feature = |name: &str, source: &str| {
        json!({"name": format!("{name} Drip"), "source": source, "className": "Wizard",
               "classSource": "PHB", "subclassShortName": name, "subclassSource": source, "level": 3,
               "entries": ["Text."]})
    };
    // a 2024 subclass of a book without an edition in its name, and a 2014 one of a 2024 book
    let dir = staged(
        &[("Plain", "Ink Almanac"), ("Ink24", "Ink Almanac (2024)")],
        json!({"subclass": [subclass("Inker", "Plain", "one"), subclass("Blotter", "Ink24", "classic")],
               "subclassFeature": [feature("Inker", "Plain"), feature("Blotter", "Ink24")]}),
    );
    let result = import(&dir);
    let of = |name: &str| {
        edition(&result, |e| {
            e.ty == "Archetype Feature" && e.name.starts_with(name)
        })
    };
    assert_eq!(of("Inker"), Ruleset::Dnd2024);
    assert_eq!(of("Blotter"), Ruleset::Dnd2014);
}

#[test]
fn a_species_that_was_a_race_keeps_its_former_id_for_saved_characters() {
    let race = json!({"name": "Inkfolk", "source": "Ink24", "size": ["M"], "speed": 30,
                      "entries": [{"type": "entries", "name": "Damp", "entries": ["Text."]}]});
    let dir = staged(&[("Ink24", "Ink Almanac (2024)")], json!({"race": [race]}));
    let result = import(&dir);
    let el = result
        .packs
        .iter()
        .flat_map(|p| p.elements())
        .find(|e| e.name == "Inkfolk")
        .unwrap();
    assert_eq!(el.ty, "Species");
    assert_eq!(el.id, "ID_5ET_INK24_SPECIES_INKFOLK");
    assert_eq!(
        el.renamed_from.as_deref(),
        Some("ID_5ET_INK24_RACE_INKFOLK")
    );
}

#[test]
fn a_magic_variant_of_a_named_2024_book_makes_2024_items() {
    let sword = |name: &str, source: &str| {
        json!({"name": name, "source": source, "type": "M", "rarity": "none", "weapon": true,
               "weaponCategory": "martial", "sword": true, "dmg1": "1d8", "dmgType": "S"})
    };
    let variant = |suffix: &str, source: &str| {
        json!({"name": format!("Sword {suffix}"), "type": "GV", "requires": [{"sword": true}],
               "inherits": {"nameSuffix": format!(" {suffix}"), "source": source,
                            "rarity": "rare", "entries": ["Text."]}})
    };
    let mut new_base = sword("New Blade", "Plain");
    new_base["edition"] = json!("one");
    let dir = staged(
        &[
            ("Plain", "Ink Almanac"),
            ("Ink24", "Ink Almanac (2024)"),
            ("InkBoth", "Ink Almanac (2014 and 2024)"),
        ],
        json!({"baseitem": [sword("Old Blade", "Plain"), new_base],
               "magicvariant": [variant("of Ink", "Ink24"), variant("of Blots", "InkBoth")]}),
    );
    let result = import(&dir);
    assert_eq!(named(&result, "New Blade of Ink"), Ruleset::Dnd2024);
    assert_eq!(named(&result, "Old Blade of Ink"), Ruleset::Dnd2024);
    assert_eq!(named(&result, "New Blade of Blots"), Ruleset::Any);
    assert_eq!(named(&result, "Old Blade of Blots"), Ruleset::Any);
}
