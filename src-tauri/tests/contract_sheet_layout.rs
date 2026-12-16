//! #87 sheet layouts contract: the Rust wire types serialise to the shapes the UI declares in
//! `ui/src/api/types/sheetLayout.ts`.

mod contract_support;
use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use borealis_lib::dto::{AbilityMethodDto, NewCharacterRequest, OptionsPatch, Ruleset};
use borealis_lib::dto_ext::SheetShare;
use borealis_lib::settings::{SheetPaperSetting, SheetSettings};
use borealis_lib::sheet_compose::{PreviewView, SheetLookDto, SwapPair};
use borealis_lib::sheet_design_api::{design_info, LookOverrides};
use borealis_lib::sheet_layout_api::{
    catalogue, layout_list, prepare_import, summary, DefaultChoice, LayoutImportResult, Library,
};
use borealis_lib::state::{AppPaths, AppState};
use borealis_sheet::sheet_layout::{builtin_layouts, Layout};
use contract_support::Contract;
use serde::Serialize;

fn check<T: Serialize>(c: &Contract, def: &str, value: &T) {
    let v = serde_json::to_value(value).expect("serialises");
    let errs = c.def(def, &v);
    assert!(errs.is_empty(), "{def}:\n{}", errs.join("\n"));
}

fn lib() -> Library {
    Library {
        builtins: builtin_layouts(),
        users: Vec::new(),
    }
}

fn choice() -> DefaultChoice {
    DefaultChoice {
        layout: "missing".into(),
        classic_return: None,
    }
}

/// An app in a temp folder with one level-1 character of `ruleset` (the folder lives as long as
/// the returned guard).
fn app_with_character(ruleset: Ruleset) -> (tempfile::TempDir, AppState, String) {
    let dir = tempfile::tempdir().expect("temp dir");
    let app = AppState::new(AppPaths {
        content_root: std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../content"),
        data: dir.path().join("data"),
    })
    .expect("app");
    let request = NewCharacterRequest {
        name: "Contract".into(),
        ruleset,
        starting_level: 1,
        gender: String::new(),
        ability_method: AbilityMethodDto::Manual,
        options: OptionsPatch::default(),
        portrait: None,
        group: None,
    };
    let id = app.create_character(ruleset, &request).expect("create").id;
    (dir, app, id)
}

#[test]
fn layouts_and_the_catalogue_match_the_ui_types() {
    let c = Contract::load();
    check(&c, "LayoutCatalogue", &catalogue());
    let list = layout_list(&lib(), &choice());
    assert!(list.note.is_some());
    check(&c, "LayoutList", &list);
    for l in builtin_layouts() {
        check(&c, "SheetLayout", &l);
        check(&c, "LayoutSummary", &summary(&l, Some(1)));
    }
}

#[test]
fn an_import_result_matches_the_ui_type() {
    let c = Contract::load();
    let mut l = builtin_layouts()
        .into_iter()
        .find(|l| l.id == "builtin:compact")
        .expect("compact");
    l.id = "mine".into();
    let first = l.pages[0].blocks[0].clone();
    l.pages[0].blocks.push(borealis_sheet::sheet_layout::Block {
        id: "dup".into(),
        ..first
    });
    let plan =
        prepare_import(&lib(), &serde_json::to_vec(&l).expect("json"), None).expect("import");
    let result = LayoutImportResult {
        status: "imported",
        summary: summary(&plan.layout, None),
        layout: plan.layout,
        problems: plan.problems,
        unplaced: plan.unplaced,
        existing_name: None,
        list: layout_list(&lib(), &choice()),
    };
    assert!(!result.unplaced.is_empty());
    check(&c, "LayoutImportResult", &result);
}

#[test]
fn designs_and_the_editor_seams_match_the_ui_types() {
    let c = Contract::load();
    for d in borealis_sheet::design::list_designs() {
        check(&c, "DesignSummary", &d);
    }
    let info = design_info(
        None,
        None,
        &[],
        &SheetSettings::default(),
        LookOverrides::default(),
    );
    check(&c, "DesignInfo", &info);
}

#[test]
fn the_engines_preview_and_swap_match_the_ui_types() {
    let c = Contract::load();
    let (_dir, app, id) = app_with_character(Ruleset::Dnd2014);
    let look = SheetLookDto {
        design: "auto".into(),
        art_amount: 45,
    };
    let view = PreviewView {
        paper: SheetPaperSetting::A4,
        ink: false,
    };
    for l in builtin_layouts() {
        let preview = app.compose_preview(&id, &l, &look, view).expect("preview");
        check(&c, "ComposedPreview", &preview);
    }
    let l = builtin_layouts()
        .into_iter()
        .find(|l| l.id == "builtin:borealis-2014")
        .expect("borealis");
    let pair = SwapPair {
        page: 0,
        a: "p1-attacks",
        b: "p1-skills",
    };
    let swap = app.adapt_swap(&id, &l, &look, view, pair).expect("swap");
    check(&c, "SwapOutcome", &swap);
    // The arrangement menu's "fits better" (§11.2.8) uses the swap's measure: after a swap both
    // blocks are on their best arrangement, so nothing is marked.
    for block in ["p1-attacks", "p1-skills"] {
        let better = app
            .better_arrangement(&id, &swap.layout, &look, view, (0, block))
            .expect("better");
        assert_eq!(better, None, "{block}");
    }
    assert!(app
        .better_arrangement(&id, &l, &look, view, (0, "nope"))
        .is_err());
}

/// The web mock's block catalogue (`ui/src/api/generated/sheet-catalogue.json`, read by
/// `ui/src/api/mock/sheet-catalogue.ts`) is this catalogue, so the mock's comfortable sizes cannot
/// drift from the engine's. `npm run gen:sheet-catalogue` (in `ui/`) rewrites it.
#[test]
fn the_mock_catalogue_is_the_rust_catalogue() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../ui/src/api/generated/sheet-catalogue.json");
    let want = format!(
        "{}\n",
        serde_json::to_string_pretty(&catalogue()).expect("json")
    );
    if std::env::var_os("BOREALIS_UPDATE_SNAPSHOTS").is_some() {
        std::fs::write(&path, &want).expect("write the mock catalogue");
        return;
    }
    let have = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(
        have == want,
        "{} is out of date: run `npm run gen:sheet-catalogue` in ui/",
        path.display()
    );
}

/// Phones (§10, §12; user, 2026-12-13): Share layout sends what the Layout & design screen shows,
/// the character's edition of Borealis included, named as desktop Export names it; its answer is
/// the UI's `SheetShare`, with the bytes only when the backend did not open the share sheet.
#[test]
fn a_shared_layout_is_the_layout_the_phone_shows() {
    let c = Contract::load();
    let (_dir, app, id) = app_with_character(Ruleset::Dnd2014);

    let (name, bytes) = app
        .layout_share_file("builtin:borealis", Some(&id))
        .expect("share the built-in");
    assert_eq!(name, "Borealis.sheet-layout.json");
    let shared: Layout = serde_json::from_slice(&bytes).expect("a layout file");
    assert_eq!(
        shared.id, "builtin:borealis-2014",
        "the 2014 character's Borealis"
    );
    assert_eq!(
        shared.name, "Borealis",
        "an unchanged built-in keeps its name"
    );

    let compact = builtin_layouts()
        .into_iter()
        .find(|l| l.id == "builtin:compact")
        .expect("compact");
    let mine = app
        .save_layout(
            &Layout {
                name: "Table Night".into(),
                ..compact
            },
            true,
        )
        .expect("save as")
        .layout;
    let (name, bytes) = app
        .layout_share_file(&mine.id, Some(&id))
        .expect("share mine");
    assert_eq!(name, "Table Night.sheet-layout.json");
    let shared: Layout = serde_json::from_slice(&bytes).expect("a layout file");
    assert_eq!(shared.id, mine.id);
    assert_eq!(shared.pages, mine.pages);

    assert!(app.layout_share_file("nope", Some(&id)).is_err());

    let here = SheetShare::of(name.clone(), "application/json", &bytes, false);
    check(&c, "SheetShare", &here);
    let back = STANDARD
        .decode(here.data_base64.as_deref().expect("bytes for the web view"))
        .expect("base64");
    assert_eq!(back, bytes);
    assert_eq!(here.file_name, name);
    let android = SheetShare::of(name, "application/json", &bytes, true);
    check(&c, "SheetShare", &android);
    assert!(android.shared && android.data_base64.is_none());
}
