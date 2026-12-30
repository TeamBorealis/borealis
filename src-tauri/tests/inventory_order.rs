//! GitHub #143: sorting the inventory sets the order of its lines in one go (`reorder_items`), the
//! order is saved with the character and the character sheet prints it; and catalogue rows carry
//! an item's rarity.

mod contract_support;
use borealis_engine::added_picks::AddedKind;
use borealis_lib::dto::{
    AbilityMethodDto, CharacterSnapshot, NewCharacterRequest, OptionsPatch, Ruleset,
};
use borealis_lib::dto_ext::{ItemFilter, SheetOptionsDto};
use borealis_lib::error::ErrorCode;
use borealis_lib::state::{AppPaths, AppState};
use contract_support::Contract;
use std::path::PathBuf;

const ROPE: &str = "ID_2024_ITEM_ROPE";
const TORCH: &str = "ID_2024_ITEM_TORCH";
const DAGGER: &str = "ID_2024_WEAPON_DAGGER";
const FEAT: &str = "ID_2024_FEAT_ALERT";

fn app() -> (tempfile::TempDir, AppState) {
    borealis_engine::invariants::enable_for_thread();
    let dir = tempfile::tempdir().expect("temp dir");
    let paths = AppPaths {
        content_root: PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../content"),
        data: dir.path().to_path_buf(),
    };
    (dir, AppState::new(paths).expect("state"))
}

/// A character carrying a rope, a torch and a dagger, in that order.
fn packed(app: &AppState) -> (String, CharacterSnapshot) {
    let request = NewCharacterRequest {
        name: "Sorter".into(),
        ruleset: Ruleset::Dnd2024,
        starting_level: 1,
        gender: String::new(),
        ability_method: AbilityMethodDto::Manual,
        options: OptionsPatch::default(),
        portrait: None,
        group: None,
    };
    let id = app
        .create_character(Ruleset::Dnd2024, &request)
        .expect("character")
        .id;
    let mut snap = None;
    for item in [ROPE, TORCH, DAGGER] {
        snap = Some(app.add_item(&id, item, 1, false, None).expect("item"));
    }
    (id, snap.expect("snapshot"))
}

fn names(s: &CharacterSnapshot) -> Vec<String> {
    s.inventory
        .items
        .iter()
        .map(|i| i.display_name.clone())
        .collect()
}

fn reversed(s: &CharacterSnapshot) -> Vec<String> {
    s.inventory
        .items
        .iter()
        .rev()
        .map(|i| i.id.clone())
        .collect()
}

#[test]
fn a_new_order_is_saved_and_printed_on_the_sheet() {
    // Arrange
    let (_dir, app) = app();
    let (id, before) = packed(&app);
    assert_eq!(names(&before), ["Rope", "Torch", "Dagger"]);

    // Act
    let after = app.reorder_items(&id, &reversed(&before)).expect("reorder");

    // Assert: the snapshot, the saved file and the sheet's gear list all follow
    assert_eq!(names(&after), ["Dagger", "Torch", "Rope"]);
    app.save_character(&id).expect("save");
    app.close_character(&id, false).expect("close");
    let reopened = app.load_character(&id).expect("load");
    assert_eq!(names(&reopened), ["Dagger", "Torch", "Rope"]);
    let html = app
        .render_sheet(&id, &SheetOptionsDto::default())
        .expect("sheet")
        .html;
    let (torch, rope) = (html.find("Torch"), html.find("Rope"));
    assert!(torch.is_some() && rope.is_some(), "both items print");
    assert!(torch < rope, "in the inventory's order");
    let wire = serde_json::to_value(&after).expect("json");
    let errs = Contract::load().response("reorder_items", &wire);
    assert!(errs.is_empty(), "{errs:?}");
}

#[test]
fn an_order_that_is_not_the_inventory_is_refused() {
    let (_dir, app) = app();
    let (id, before) = packed(&app);
    let order = reversed(&before);
    let mut twice = order.clone();
    twice[0] = twice[1].clone();
    let mut unknown = order.clone();
    unknown[0] = "item-999".into();
    for bad in [&order[1..], &twice[..], &unknown[..], &[]] {
        let err = app.reorder_items(&id, bad).expect_err("refused");
        assert_eq!(err.code, ErrorCode::InvalidArgument, "{bad:?}");
    }
    assert_eq!(
        names(&app.get_snapshot(&id).expect("snapshot")),
        names(&before)
    );
}

#[test]
fn an_added_picks_hidden_line_keeps_its_place() {
    // B3: added picks' lines are not listed, so a new order does not name them
    let (_dir, app) = app();
    let (id, _) = packed(&app);
    app.add_pick(&id, AddedKind::Feat, FEAT, None)
        .expect("feat");
    let before = app
        .add_item(&id, "ID_2024_ITEM_LAMP", 1, false, None)
        .expect("lamp");
    assert_eq!(names(&before), ["Rope", "Torch", "Dagger", "Lamp"]);

    let after = app.reorder_items(&id, &reversed(&before)).expect("reorder");

    assert_eq!(names(&after), ["Lamp", "Dagger", "Torch", "Rope"]);
}

#[test]
fn catalogue_rows_carry_the_rarity_of_magic_items_only() {
    let (_dir, app) = app();
    let (id, _) = packed(&app);
    let row = |query: &str| {
        app.search_items(&ItemFilter {
            query: Some(query.into()),
            character_id: Some(id.clone()),
            ..ItemFilter::default()
        })
        .expect("search")
        .items
        .into_iter()
        .find(|i| i.summary.name.eq_ignore_ascii_case(query))
        .expect("row")
    };
    assert_eq!(row("Ring of Protection").rarity.as_deref(), Some("Rare"));
    assert_eq!(row("Rope").rarity, None);
}
