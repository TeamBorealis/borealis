//! Manage > Backstory's Personality fields work as Aurora's fillable fields: a field the user has
//! not typed into shows what the background's list selects picked (and the sheet prints it);
//! typed text is kept and wins; text that is the pick itself, or a cleared field, stores nothing,
//! so the field follows the picks. Responses are checked against the TS contract.

mod contract_support;
use borealis_lib::dto::{
    AbilityMethodDto, CharacterSnapshot, NewCharacterRequest, OptionsPatch, Ruleset,
};
use borealis_lib::dto_ext::SheetOptionsDto;
use borealis_lib::state::{AppPaths, AppState};
use contract_support::Contract;
use serde_json::{json, Value};
use std::path::PathBuf;

const ACOLYTE: &str = "ID_BACKGROUND_ACOLYTE";
const TRAIT_4: &str = "Nothing can shake my optimistic attitude.";
const TRAIT_5: &str = "I quote (or misquote) sacred texts and proverbs in almost every situation.";
const BOND_1: &str = "I would die to recover an ancient relic of my faith that was lost long ago.";

struct App {
    state: AppState,
    contract: Contract,
    _dir: tempfile::TempDir,
}

impl App {
    fn new() -> Self {
        borealis_engine::invariants::enable_for_thread();
        let dir = tempfile::tempdir().expect("temp dir");
        let paths = AppPaths {
            content_root: PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../content"),
            data: dir.path().to_path_buf(),
        };
        Self {
            state: AppState::new(paths).expect("state"),
            contract: Contract::load(),
            _dir: dir,
        }
    }

    fn checked(&self, command: &str, snap: CharacterSnapshot) -> CharacterSnapshot {
        let v = serde_json::to_value(&snap).expect("json");
        let errors = self.contract.response(command, &v);
        assert!(errors.is_empty(), "{command}: {errors:?}");
        snap
    }

    fn acolyte(&self) -> CharacterSnapshot {
        let request = NewCharacterRequest {
            name: "Brother Aldo".into(),
            ruleset: Ruleset::Dnd2014,
            starting_level: 1,
            gender: String::new(),
            ability_method: AbilityMethodDto::Manual,
            options: OptionsPatch::default(),
            portrait: None,
            group: None,
        };
        let s = self
            .state
            .create_character(Ruleset::Dnd2014, &request)
            .expect("create");
        let s = self.checked("create_character", s);
        self.pick(&s, "Background", 1, ACOLYTE)
    }

    /// Fill slot `ordinal` of the slot titled `title` with `choice`.
    fn pick(
        &self,
        s: &CharacterSnapshot,
        title: &str,
        ordinal: u32,
        choice: &str,
    ) -> CharacterSnapshot {
        let slot = s
            .slots
            .iter()
            .find(|x| x.title == title && x.ordinal == ordinal)
            .unwrap_or_else(|| panic!("no {title} slot {ordinal}"));
        let s = self
            .state
            .apply_selection(&s.id, &slot.id, choice)
            .expect("select");
        self.checked("apply_selection", s)
    }

    fn details(&self, id: &str, patch: Value) -> CharacterSnapshot {
        let s = self.state.update_details(id, &patch).expect("details");
        self.checked("update_details", s)
    }

    fn sheet(&self, id: &str) -> String {
        self.state
            .render_sheet(id, &SheetOptionsDto::default())
            .expect("sheet")
            .html
    }

    fn file(&self, id: &str) -> Value {
        self.state.save_character(id).expect("save");
        let path = self.state.character_path(id).expect("path");
        serde_json::from_str(&std::fs::read_to_string(path).expect("read")).expect("json")
    }
}

fn stored(file: &Value, key: &str) -> String {
    file["details"]["personality"][key]
        .as_str()
        .unwrap_or_default()
        .to_string()
}

#[test]
fn blank_fields_show_the_picks_and_the_sheet_prints_them() {
    let app = App::new();
    let s = app.acolyte();
    assert_eq!(s.details.personality_traits, "");
    let s = app.pick(&s, "Personality Trait", 2, "4");
    let s = app.pick(&s, "Bond", 1, "1");
    assert_eq!(s.details.personality_traits, TRAIT_4);
    assert_eq!(s.details.bond, BOND_1);
    assert_eq!(s.details.ideal, "");
    assert!(app.sheet(&s.id).contains(TRAIT_4));
    assert_eq!(
        stored(&app.file(&s.id), "traits"),
        "",
        "picks are not stored as text"
    );
}

#[test]
fn typed_text_is_kept_and_wins_and_a_cleared_field_shows_the_picks_again() {
    let app = App::new();
    let s = app.acolyte();
    let s = app.pick(&s, "Bond", 1, "1");
    let id = s.id.clone();

    let s = app.details(&id, json!({"bond": "My sister, lost at sea."}));
    assert_eq!(s.details.bond, "My sister, lost at sea.");
    assert!(app.sheet(&id).contains("My sister, lost at sea."));
    assert!(!app.sheet(&id).contains(BOND_1));
    assert_eq!(stored(&app.file(&id), "bonds"), "My sister, lost at sea.");

    let s = app.details(&id, json!({"bond": ""}));
    assert_eq!(s.details.bond, BOND_1);
    assert!(app.sheet(&id).contains(BOND_1));
}

#[test]
fn the_pick_saved_back_as_is_follows_a_new_pick() {
    let app = App::new();
    let s = app.acolyte();
    let s = app.pick(&s, "Personality Trait", 1, "4");
    let id = s.id.clone();
    // Manage commits the field as shown (the pick): it is not the user's text
    let s = app.details(&id, json!({"personalityTraits": TRAIT_4}));
    assert_eq!(s.details.personality_traits, TRAIT_4);
    assert_eq!(stored(&app.file(&id), "traits"), "");
    let s = app.pick(&s, "Personality Trait", 1, "5");
    assert_eq!(s.details.personality_traits, TRAIT_5);
}
