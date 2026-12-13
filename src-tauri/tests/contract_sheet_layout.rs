//! #87 sheet layouts contract: the Rust wire types serialise to the shapes the UI declares in
//! `ui/src/api/types/sheetLayout.ts`.

mod contract_support;
use borealis_lib::dto::{AbilityMethodDto, NewCharacterRequest, OptionsPatch, Ruleset};
use borealis_lib::settings::{SheetPaperSetting, SheetSettings};
use borealis_lib::sheet_compose::{PreviewView, SheetLookDto, SwapPair};
use borealis_lib::sheet_design_api::{design_info, LookOverrides};
use borealis_lib::sheet_layout_api::{
    catalogue, layout_list, prepare_import, summary, DefaultChoice, LayoutImportResult, Library,
};
use borealis_lib::state::{AppPaths, AppState};
use borealis_sheet::sheet_layout::builtin_layouts;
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
    let dir = tempfile::tempdir().expect("temp dir");
    let app = AppState::new(AppPaths {
        content_root: std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../content"),
        data: dir.path().join("data"),
    })
    .expect("app");
    let request = NewCharacterRequest {
        name: "Contract".into(),
        ruleset: Ruleset::Dnd2014,
        starting_level: 1,
        gender: String::new(),
        ability_method: AbilityMethodDto::Manual,
        options: OptionsPatch::default(),
        portrait: None,
        group: None,
    };
    let id = app
        .create_character(Ruleset::Dnd2014, &request)
        .expect("create")
        .id;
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
}
