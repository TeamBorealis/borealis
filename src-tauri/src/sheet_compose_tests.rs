//! #87 the editor's seams through the app: the engine's compose preview, swap and neighbour, on
//! an open character, in the shapes the UI contract names.

use super::*;
use crate::dto::{AbilityMethodDto, NewCharacterRequest, OptionsPatch, Ruleset};
use crate::state::AppPaths;
use borealis_sheet::sheet_layout::builtin_layouts;
use std::path::Path;

fn app() -> (tempfile::TempDir, AppState, String) {
    let dir = tempfile::tempdir().expect("temp dir");
    let app = AppState::new(AppPaths {
        content_root: Path::new(env!("CARGO_MANIFEST_DIR")).join("../content"),
        data: dir.path().join("data"),
    })
    .expect("app");
    let request = NewCharacterRequest {
        name: "Composer".into(),
        ruleset: Ruleset::Dnd2014,
        starting_level: 2,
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
    (dir, app, id)
}

fn borealis_2014() -> Layout {
    builtin_layouts()
        .into_iter()
        .find(|l| l.id == "builtin:borealis-2014")
        .expect("built-in")
}

fn look() -> SheetLookDto {
    SheetLookDto {
        design: "borealis".into(),
        art_amount: 45,
    }
}

const LETTER: PreviewView = PreviewView {
    paper: SheetPaperSetting::Letter,
    ink: false,
};

#[test]
fn the_preview_is_the_engines_composition_with_real_pages_and_reports() {
    let (_dir, app, id) = app();
    let layout = borealis_2014();
    let p = app
        .compose_preview(&id, &layout, &look(), LETTER)
        .expect("preview");
    assert_eq!(p.pages.len(), p.page_count);
    assert!(
        p.pages.iter().all(|pg| pg.html.contains("<svg")),
        "real page HTML"
    );
    let ids: Vec<&str> = layout.pages.iter().map(|pg| pg.id.as_str()).collect();
    assert!(p.blocks.iter().all(|r| ids.contains(&r.page_id.as_str())));
    assert!(p
        .blocks
        .iter()
        .any(|r| r.block_id == "p1-skills" && r.page == 1));
    let wire = serde_json::to_value(&p).expect("json");
    assert_eq!(wire["pages"][0]["kind"]["type"], "designed");
    assert_eq!(wire["pages"][0]["number"], 1);
    for key in [
        "pageId",
        "blockId",
        "name",
        "fittedSize",
        "continuesOn",
        "printedWholeOn",
    ] {
        assert!(wire["blocks"][0].get(key).is_some(), "{key}");
    }
    assert!(wire.get("provisional").is_none());
    assert!(wire["design"].get("fellBack").is_some());
}

#[test]
fn the_preview_follows_the_editors_paper_and_ink() {
    let (_dir, app, id) = app();
    let layout = borealis_2014();
    let letter = app
        .compose_preview(&id, &layout, &look(), LETTER)
        .expect("letter");
    let a4 = app
        .compose_preview(
            &id,
            &layout,
            &look(),
            PreviewView {
                paper: SheetPaperSetting::A4,
                ink: true,
            },
        )
        .expect("a4");
    assert!(a4.pages[0].html.contains("page a4"));
    assert!(letter.pages[0].html.contains("page letter"));
    let w = |p: &ComposedPreview| p.blocks[0].rect.w;
    assert!(w(&a4) < w(&letter), "A4 columns are narrower");
}

#[test]
fn a_swap_exchanges_the_rectangles_and_adapts_each_block() {
    let (_dir, app, id) = app();
    let layout = borealis_2014();
    let pair = SwapPair {
        page: 0,
        a: "p1-attacks",
        b: "p1-skills",
    };
    let out = app
        .adapt_swap(&id, &layout, &look(), LETTER, pair)
        .expect("swap");
    let find = |l: &Layout, id: &str| {
        l.pages[0]
            .blocks
            .iter()
            .find(|b| b.id == id)
            .cloned()
            .expect("block")
    };
    let (a0, b0) = (find(&layout, "p1-attacks"), find(&layout, "p1-skills"));
    let (a1, b1) = (
        find(&out.layout, "p1-attacks"),
        find(&out.layout, "p1-skills"),
    );
    assert_eq!((a1.x, a1.y, a1.w, a1.h), (b0.x, b0.y, b0.w, b0.h));
    assert_eq!((b1.x, b1.y, b1.w, b1.h), (a0.x, a0.y, a0.w, a0.h));
    assert_eq!(out.blocks[0].block_id, "p1-attacks");
    assert!(out.toast.starts_with("Swapped "), "{}", out.toast);
    let wire = serde_json::to_value(&out).expect("json");
    for key in [
        "arrangementChanged",
        "arrangementName",
        "badge",
        "detail",
        "cells",
    ] {
        assert!(wire["blocks"][0].get(key).is_some(), "{key}");
    }
}

#[test]
fn bad_swaps_are_refused_with_a_reason() {
    let (_dir, app, id) = app();
    let layout = borealis_2014();
    let refused = |page: usize, a: &str, b: &str| {
        app.adapt_swap(&id, &layout, &look(), LETTER, SwapPair { page, a, b })
            .expect_err("refused")
            .code
    };
    let invalid = crate::error::ErrorCode::InvalidArgument;
    assert_eq!(refused(0, "p1-skills", "p1-skills"), invalid);
    assert_eq!(refused(9, "p1-skills", "p1-attacks"), invalid);
    assert_eq!(refused(0, "p1-skills", "nope"), invalid);
}

#[test]
fn alt_arrow_finds_the_engines_neighbour() {
    let layout = borealis_2014();
    assert_eq!(
        neighbour_of(&layout, 0, "p1-skills", Direction::Up).as_deref(),
        Some("p1-abilities")
    );
    assert_eq!(neighbour_of(&layout, 0, "p1-skills", Direction::Down), None);
    assert_eq!(neighbour_of(&layout, 7, "p1-skills", Direction::Up), None);
}

/// #87 bug 6 (2026-12-14): the editor's strip showed the sheet's pages while its status bar
/// counted the card pages too. The preview now says which is which, and its total is what the
/// Sheet page's preview (and so the PDF) prints.
#[test]
fn the_preview_counts_sheet_pages_and_card_pages_as_the_sheet_prints_them() {
    let (_dir, app, id) = app();
    let mut settings = app.settings().expect("settings");
    settings.sheet.cards = crate::settings::CardSettings {
        spell: true,
        item: true,
        attack: true,
        feature: true,
    };
    app.set_settings(settings).expect("cards on");
    app.add_item(&id, "ID_WOTC_PHB_WEAPON_LONGSWORD", 1, false, None)
        .expect("a sword for an item and an attack card");
    let layout = borealis_2014();
    let p = app
        .compose_preview(&id, &layout, &look(), LETTER)
        .expect("preview");
    let kinds = |pred: fn(&PageKind) -> bool| p.pages.iter().filter(|pg| pred(&pg.kind)).count();
    let cards = kinds(|k| matches!(k, PageKind::Cards));
    let sheet = kinds(|k| matches!(k, PageKind::Designed(_) | PageKind::Continuation(_)));
    assert!(cards > 0, "a sword gets cards");
    assert_eq!((p.card_page_count, p.sheet_page_count), (cards, sheet));
    assert_eq!(p.page_count, p.pages.len());
    assert_eq!(p.page_count, sheet + cards);
    // Numbered 1..N in print order, the cards last.
    let numbers: Vec<usize> = p.pages.iter().map(|pg| pg.number).collect();
    assert_eq!(numbers, (1..=p.page_count).collect::<Vec<_>>());
    assert!(p.pages[sheet..]
        .iter()
        .all(|pg| matches!(pg.kind, PageKind::Cards)));

    let wire = serde_json::to_value(&p).expect("json");
    assert_eq!(wire["sheetPageCount"], sheet);
    assert_eq!(wire["cardPageCount"], cards);
    assert_eq!(wire["pageCount"], p.page_count);
    assert!(wire.get("preview").is_none(), "flattened");

    // The Sheet page's preview of the same layout prints the same number of pages.
    app.set_default_layout("builtin:borealis").expect("default");
    let options = crate::dto_ext::SheetOptionsDto {
        default_paper: Some(SheetPaperSetting::Letter),
        art_amount: Some(45),
        ..crate::dto_ext::SheetOptionsDto::default()
    };
    let sheet_tab = app.render_sheet(&id, &options).expect("sheet tab");
    assert_eq!(sheet_tab.page_count, p.page_count);
}

/// S17: the editor shows the Dark sheet when the sheet setting is Dark; its ink-saving look still
/// wins, and an Ink setting with the look switched off previews in colour (as before).
#[test]
fn editor_view_follows_the_dark_setting() {
    let saved = |theme| SheetOptions {
        theme,
        ..SheetOptions::default()
    };
    let cases = [
        (SheetTheme::Dark, false, SheetTheme::Dark),
        (SheetTheme::Dark, true, SheetTheme::Ink),
        (SheetTheme::Ink, false, SheetTheme::Colour),
        (SheetTheme::Ink, true, SheetTheme::Ink),
        (SheetTheme::Colour, false, SheetTheme::Colour),
        (SheetTheme::Colour, true, SheetTheme::Ink),
    ];
    for (setting, ink, shown) in cases {
        assert_eq!(
            view_theme(saved(setting), ink).theme,
            shown,
            "{setting:?} ink={ink}"
        );
    }
}
