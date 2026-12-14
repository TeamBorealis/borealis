//! #87 print routes: the switch off keeps today's renderer byte for byte; on, Save PDF, Print and
//! the Sheet preview use the composed renderer with the default layout and the character's look.

use super::*;
use crate::dto::{AbilityMethodDto, NewCharacterRequest, OptionsPatch, Ruleset as DtoRuleset};
use crate::dto_ext::SheetOptionsDto;
use crate::sheet_api::sheet_options;
use crate::state::AppPaths;
use borealis_sheet::sheet_layout::{builtin_layouts, BOREALIS_ID};
use std::path::Path;

fn app(ruleset: DtoRuleset) -> (tempfile::TempDir, AppState, String) {
    let dir = tempfile::tempdir().expect("temp dir");
    let app = AppState::new(AppPaths {
        content_root: Path::new(env!("CARGO_MANIFEST_DIR")).join("../content"),
        data: dir.path().join("data"),
    })
    .expect("app");
    let request = NewCharacterRequest {
        name: "Printer".into(),
        ruleset,
        starting_level: 3,
        gender: String::new(),
        ability_method: AbilityMethodDto::Manual,
        options: OptionsPatch::default(),
        portrait: None,
        group: None,
    };
    let id = app.create_character(ruleset, &request).expect("create").id;
    (dir, app, id)
}

fn pdf() -> SheetOptionsDto {
    SheetOptionsDto {
        format: Some("pdf".into()),
        ..SheetOptionsDto::default()
    }
}

fn html_file() -> SheetOptionsDto {
    SheetOptionsDto {
        format: Some("html".into()),
        ..SheetOptionsDto::default()
    }
}

/// What today's renderer gives for the character, straight from `borealis_sheet`.
fn fixed(app: &AppState, id: &str) -> (Vec<u8>, String) {
    let settings = app.settings().expect("settings").sheet;
    app.with_sheet(id, |c, snap, content| {
        let o = sheet_options(&settings);
        Ok((
            borealis_sheet::render_pdf_with(c, snap, &o, content).expect("pdf"),
            borealis_sheet::render_html_with(c, snap, &o, content).expect("html"),
        ))
    })
    .expect("render")
}

fn composed(app: &AppState, id: &str, layout: &Layout, look: &SheetLook) -> (Vec<u8>, String) {
    let settings = app.settings().expect("settings").sheet;
    app.with_sheet(id, |c, snap, content| {
        let o = sheet_options(&settings);
        Ok((
            render_pdf_composed(c, snap, &o, content, layout, look).expect("pdf"),
            render_html_composed(c, snap, &o, content, layout, look).expect("html"),
        ))
    })
    .expect("render")
}

#[test]
fn with_the_switch_off_every_output_is_todays_renderer_byte_for_byte() {
    let (_dir, app, id) = app(DtoRuleset::Dnd2024);
    // Even with a layout, a design and an art amount chosen, the switch off ignores them.
    app.set_default_layout("builtin:compact").expect("default");
    app.set_character_design(&id, "class.fighter")
        .expect("design");
    app.set_character_art(&id, Some(90)).expect("art");
    let (pdf_bytes, html) = fixed(&app, &id);
    assert_eq!(
        app.print_route(&id, &app.settings().expect("s").sheet, false)
            .expect("route"),
        SheetRoute::Fixed
    );
    assert_eq!(
        app.sheet_file_as(&id, &pdf(), false).expect("pdf").bytes,
        pdf_bytes
    );
    assert_eq!(
        app.sheet_file_as(&id, &html_file(), false)
            .expect("html")
            .bytes,
        html.as_bytes()
    );
    let preview = app
        .render_sheet_as(&id, &SheetOptionsDto::default(), false)
        .expect("preview");
    assert_eq!(preview.html, html);
}

#[test]
fn with_the_switch_on_the_sheet_prints_the_default_layout_in_the_characters_look() {
    let (_dir, app, id) = app(DtoRuleset::Dnd2014);
    app.set_character_art(&id, Some(70)).expect("art");
    let route = app
        .print_route(&id, &app.settings().expect("s").sheet, true)
        .expect("route");
    let SheetRoute::Composed { layout, look } = &route else {
        panic!("composed route expected, got {route:?}");
    };
    assert_eq!(
        layout.id, "builtin:borealis-2014",
        "Borealis by the character's edition"
    );
    assert_eq!(look.art_amount, 70, "the character's own amount");
    let (pdf_bytes, html) = composed(&app, &id, layout, look);
    let out = app.sheet_file_as(&id, &pdf(), true).expect("pdf");
    assert_eq!(out.bytes, pdf_bytes);
    assert_ne!(out.bytes, fixed(&app, &id).0, "not today's renderer");
    let preview = app
        .render_sheet_as(&id, &SheetOptionsDto::default(), true)
        .expect("preview");
    assert_eq!(preview.html, html);
    assert!(preview.page_count >= 1);
    assert_eq!(
        app.sheet_file_as(&id, &html_file(), true)
            .expect("html")
            .bytes,
        html.as_bytes()
    );
}

#[test]
fn the_route_follows_the_default_layout_the_design_and_the_app_art_default() {
    let (_dir, app, id) = app(DtoRuleset::Dnd2024);
    app.set_default_layout("builtin:compact").expect("default");
    app.set_character_design(&id, "auto").expect("design");
    app.save_settings(&serde_json::json!({"sheet": {"artDefault": 20}}))
        .expect("settings");
    let sheet = app.settings().expect("s").sheet;
    let SheetRoute::Composed { layout, look } = app.print_route(&id, &sheet, true).expect("route")
    else {
        panic!("composed route expected");
    };
    assert_eq!(layout.id, "builtin:compact");
    assert_eq!(look.design, DesignChoice::Auto);
    assert_eq!(look.art_amount, 20, "no amount of its own: the app default");
    let compact = app.sheet_file_as(&id, &pdf(), true).expect("pdf").bytes;
    app.set_default_layout(BOREALIS_ID).expect("default");
    assert_ne!(
        app.sheet_file_as(&id, &pdf(), true).expect("pdf").bytes,
        compact
    );
}

#[test]
fn the_sheet_edition_setting_picks_the_borealis_pair_member() {
    assert_eq!(
        layout_edition(SheetEditionSetting::Auto, Ruleset::Dnd2014),
        LayoutEdition::Y2014
    );
    assert_eq!(
        layout_edition(SheetEditionSetting::Auto, Ruleset::Dnd2024),
        LayoutEdition::Y2024
    );
    assert_eq!(
        layout_edition(SheetEditionSetting::Y2014, Ruleset::Dnd2024),
        LayoutEdition::Y2014
    );
    assert_eq!(
        layout_edition(SheetEditionSetting::Y2024, Ruleset::Dnd2014),
        LayoutEdition::Y2024
    );
    assert!(builtin_layouts()
        .iter()
        .any(|l| l.id == "builtin:borealis-2024"));
}

#[test]
fn a_look_takes_the_characters_values_else_the_app_default() {
    let old = look_of(None, None, 45);
    assert_eq!((old.design, old.art_amount), (DesignChoice::General, 45));
    let own = look_of(Some("auto"), Some(0), 45);
    assert_eq!((own.design, own.art_amount), (DesignChoice::Auto, 0));
    assert_eq!(look_of(None, Some(250), 45).art_amount, MAX_ART_AMOUNT);
}

/// §9.9: while the Sheet page's art slider moves, the preview draws the slider's amount; the kept
/// amount, the saved file and today's fixed pages do not change.
#[test]
fn the_preview_follows_the_art_slider_before_the_amount_is_kept() {
    let (_dir, app, id) = app(DtoRuleset::Dnd2024);
    app.set_character_art(&id, Some(20)).expect("art");
    let at = |amount: Option<u8>| {
        let options = SheetOptionsDto {
            art_amount: amount,
            ..SheetOptionsDto::default()
        };
        app.render_sheet_as(&id, &options, true)
            .expect("preview")
            .html
    };
    let route = app
        .print_route(&id, &app.settings().expect("s").sheet, true)
        .expect("route");
    let SheetRoute::Composed { layout, look } = &route else {
        panic!("composed route expected, got {route:?}");
    };
    let rich = SheetLook {
        art_amount: 100,
        ..look.clone()
    };
    assert_eq!(at(None), composed(&app, &id, layout, look).1, "the kept 20");
    assert_eq!(at(Some(100)), composed(&app, &id, layout, &rich).1);
    assert_ne!(at(Some(100)), at(None), "the art changes the page");
    assert_eq!(at(Some(250)), at(Some(100)), "capped like a kept amount");
    assert_eq!(
        app.print_route(&id, &app.settings().expect("s").sheet, true)
            .expect("route"),
        route,
        "nothing is kept"
    );
    // Today's fixed pages have no art to move.
    let fixed_preview = SheetOptionsDto {
        art_amount: Some(100),
        ..SheetOptionsDto::default()
    };
    assert_eq!(
        app.render_sheet_as(&id, &fixed_preview, false)
            .expect("fixed")
            .html,
        fixed(&app, &id).1
    );
}

#[test]
fn with_art_changes_only_a_composed_route_given_an_amount() {
    assert_eq!(with_art(SheetRoute::Fixed, Some(10)), SheetRoute::Fixed);
    let layout = Box::new(builtin_layouts().into_iter().next().expect("a built-in"));
    let route = SheetRoute::Composed {
        layout: layout.clone(),
        look: look_of(Some("auto"), Some(30), 45),
    };
    assert_eq!(with_art(route.clone(), None), route);
    let SheetRoute::Composed { look, .. } = with_art(route, Some(80)) else {
        panic!("composed");
    };
    assert_eq!((look.design, look.art_amount), (DesignChoice::Auto, 80));
}
