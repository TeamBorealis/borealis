//! #87: the sheet design and art amount live in `details` as `sheetDesign` / `sheetArt`. A file from
//! before 1.6 has neither and saves without them; damaged values never stop the file from loading.

use borealis_character::Character;
use serde_json::Value;

/// A 1.5-era character file: no sheet design, no art amount.
const OLD_FILE: &str = r#"{"format":"borealis-character","format_version":2,"ruleset":"dnd2024",
  "meta":{"name":"Mira","group":"Characters"},"details":{"backstory":"Born in a storm."},
  "build":{"ruleset":"dnd2024","levels":[{"kind":"main"}]}}"#;

fn json(text: &str) -> Value {
    serde_json::from_str(text).expect("json")
}

#[test]
fn a_file_from_before_the_update_has_no_design_and_saves_without_the_keys() {
    let c = Character::from_json_str(OLD_FILE).expect("old file loads");
    assert_eq!(c.details.sheet_design, None);
    assert_eq!(c.details.sheet_art, None);
    let text = c.to_json_string().expect("save");
    let details = &json(&text)["details"];
    assert!(details.get("sheetDesign").is_none(), "{text}");
    assert!(details.get("sheetArt").is_none(), "{text}");
    assert_eq!(details["backstory"], "Born in a storm.");
    assert!(c.extra.is_empty());
}

#[test]
fn design_and_art_survive_save_and_load() {
    let mut c = Character::from_json_str(OLD_FILE).expect("old file loads");
    c.details.sheet_design = Some("auto".into());
    c.details.sheet_art = Some(72);
    let text = c.to_json_string().expect("save");
    let details = &json(&text)["details"];
    assert_eq!(details["sheetDesign"], "auto");
    assert_eq!(details["sheetArt"], 72);
    assert_eq!(Character::from_json_str(&text).expect("reload"), c);
}

#[test]
fn damaged_values_read_as_absent_or_clamped() {
    let file = |details: &str| {
        format!(
            r#"{{"format":"borealis-character","format_version":2,"ruleset":"dnd2024","meta":{{"name":"X"}},
            "details":{details},"build":{{"ruleset":"dnd2024","levels":[]}}}}"#
        )
    };
    let c = Character::from_json_str(&file(r#"{"sheetDesign":42,"sheetArt":250}"#))
        .expect("damaged values never fail the load");
    assert_eq!(c.details.sheet_design, None);
    assert_eq!(c.details.sheet_art, Some(100));
    let c = Character::from_json_str(&file(r#"{"sheetDesign":"class.wizard","sheetArt":"lots"}"#))
        .expect("loads");
    assert_eq!(c.details.sheet_design.as_deref(), Some("class.wizard"));
    assert_eq!(c.details.sheet_art, None);
    let c =
        Character::from_json_str(&file(r#"{"sheetDesign":null,"sheetArt":-3}"#)).expect("loads");
    assert_eq!(c.details.sheet_design, None);
    assert_eq!(c.details.sheet_art, Some(0));
}
