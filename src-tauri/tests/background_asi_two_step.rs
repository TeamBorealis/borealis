//! GitHub #69 in the app: a built-in 2024 background's ability scores are two steps ("+2, +1" or
//! "+1, +1, +1", then the abilities), and a character saved with the former single list opens
//! with the same scores.

use borealis_lib::dto::{
    AbilityMethodDto, CharacterSnapshot, NewCharacterRequest, OptionsPatch, Ruleset,
};
use borealis_lib::state::{AppPaths, AppState};
use serde_json::{json, Value};
use std::path::PathBuf;

const SAGE: &str = "ID_2024_BACKGROUND_SAGE";
const SCORES: &str = "Ability Scores (Sage)";
const COMBINATION: &str = "ID_INTERNAL_ABILITY_SCORE_IMPROVEMENT_COMBINATION_CON_INT_WIS";

fn app() -> (tempfile::TempDir, AppState) {
    borealis_engine::invariants::enable_for_thread();
    let dir = tempfile::tempdir().expect("temp dir");
    let paths = AppPaths {
        content_root: PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../content"),
        data: dir.path().to_path_buf(),
    };
    (dir, AppState::new(paths).expect("state"))
}

fn slot_id(snap: &CharacterSnapshot, title: &str) -> String {
    snap.slots
        .iter()
        .find(|s| s.title == title)
        .unwrap_or_else(|| panic!("no slot {title}"))
        .id
        .clone()
}

/// A 2024 Elf Wizard 1 with the Sage background (Constitution, Intelligence, Wisdom).
fn sage_wizard(app: &AppState) -> CharacterSnapshot {
    let request = NewCharacterRequest {
        name: "Seraphine".into(),
        ruleset: Ruleset::Dnd2024,
        starting_level: 1,
        gender: "f".into(),
        ability_method: AbilityMethodDto::PointBuy,
        options: OptionsPatch::default(),
        portrait: None,
        group: None,
    };
    let s = app
        .create_character(Ruleset::Dnd2024, &request)
        .expect("create");
    let id = s.id.clone();
    let s = app
        .apply_selection(&id, &slot_id(&s, "Race"), "ID_2024_SPECIES_ELF")
        .expect("species");
    let s = app
        .apply_selection(&id, &slot_id(&s, "Class"), "ID_2024_CLASS_WIZARD")
        .expect("class");
    app.apply_selection(&id, &slot_id(&s, "Background"), SAGE)
        .expect("background")
}

fn scores(snap: &CharacterSnapshot) -> Vec<i32> {
    let f = &snap.abilities.final_score;
    vec![f.str, f.dex, f.con, f.int, f.wis, f.cha]
}

#[test]
fn sage_ability_scores_are_two_element_steps() {
    let (_dir, app) = app();
    let snap = sage_wizard(&app);
    let id = snap.id.clone();
    let slot = snap
        .slots
        .iter()
        .find(|s| s.title == SCORES)
        .expect("sage ability slot");
    assert_ne!(slot.element_type, "list");
    let options = app
        .get_slot_options(&id, &slot.id, None, None, None)
        .expect("options");
    let mut ids: Vec<String> = options
        .items
        .iter()
        .map(|o| o.base.summary.id.clone())
        .collect();
    ids.sort();
    assert_eq!(
        ids,
        [format!("{COMBINATION}_1"), format!("{COMBINATION}_2")]
    );
    let base = scores(&snap);
    let snap = app
        .apply_selection(&id, &slot.id, &format!("{COMBINATION}_1"))
        .expect("+2, +1");
    let snap = app
        .apply_selection(
            &id,
            &slot_id(&snap, "Background Ability Score +2"),
            "ID_WOTC_TCOE_OPTION_CUSTOMIZED_ASI_INTELLIGENCE_INCREASE_2",
        )
        .expect("+2");
    let snap = app
        .apply_selection(
            &id,
            &slot_id(&snap, "Background Ability Score +1"),
            "ID_WOTC_TCOE_OPTION_CUSTOMIZED_ASI_CONSTITUTION_INCREASE_1",
        )
        .expect("+1");
    let after = scores(&snap);
    assert_eq!(after[2], base[2] + 1, "Constitution +1");
    assert_eq!(after[3], base[3] + 2, "Intelligence +2");
    assert_eq!(after[4], base[4], "Wisdom unchanged");
}

/// A file saved before the change stores the index of the single list's entry: 4 was
/// "Intelligence +2, Wisdom +1" (the +2/+1 assignments over Constitution, Intelligence, Wisdom
/// in that order, then the triple).
#[test]
fn a_character_saved_with_the_single_list_opens_with_the_same_scores() {
    let (_dir, app) = app();
    let snap = sage_wizard(&app);
    let id = snap.id.clone();
    let base = scores(&snap);
    let rule: u32 = slot_id(&snap, SCORES)
        .split(':')
        .nth(1)
        .and_then(|r| r.parse().ok())
        .expect("owner:rule:ordinal slot id");
    app.save_character(&id).expect("save");
    app.close_character(&id, false).expect("close");

    let path = app.character_path(&id).expect("path");
    let mut file: Value =
        serde_json::from_str(&std::fs::read_to_string(&path).expect("read")).expect("json");
    file["build"]["selections"]
        .as_array_mut()
        .expect("selections")
        .push(json!({"slot": {"owner": SAGE, "rule": rule, "ordinal": 1}, "choice": {"list_item": 4}}));
    std::fs::write(&path, file.to_string()).expect("write");

    let snap = app.load_character(&id).expect("load");
    let after = scores(&snap);
    assert_eq!(after[2], base[2], "Constitution unchanged");
    assert_eq!(after[3], base[3] + 2, "Intelligence +2");
    assert_eq!(after[4], base[4] + 1, "Wisdom +1");
    let open: Vec<&str> = snap
        .slots
        .iter()
        .filter(|s| s.title == SCORES || s.title.starts_with("Background Ability Score"))
        .filter(|s| s.chosen.is_none())
        .map(|s| s.title.as_str())
        .collect();
    assert!(open.is_empty(), "every step is filled: {open:?}");
}
