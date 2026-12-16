//! #87 print route: Save PDF, Print and the Sheet preview use the composed renderer with the
//! default layout and the character's look. A 1.5 character with 1.5 settings prints as 1.5 did:
//! the Borealis layout for its edition, the general design, art 45 (spec §14, §20 "Migration").

use super::*;
use crate::dto::{AbilityMethodDto, NewCharacterRequest, OptionsPatch, Ruleset as DtoRuleset};
use crate::dto_ext::SheetOptionsDto;
use crate::sheet_api::sheet_options;
use crate::state::AppPaths;
use base64::Engine as _;
use borealis_sheet::design::DEFAULT_ART_AMOUNT;
use borealis_sheet::sheet_layout::{builtin_layouts, BOREALIS_ID};
use std::path::Path;

fn paths(dir: &tempfile::TempDir) -> AppPaths {
    AppPaths {
        content_root: Path::new(env!("CARGO_MANIFEST_DIR")).join("../content"),
        data: dir.path().join("data"),
    }
}

fn app(ruleset: DtoRuleset) -> (tempfile::TempDir, AppState, String) {
    named("Printer", ruleset)
}

fn named(name: &str, ruleset: DtoRuleset) -> (tempfile::TempDir, AppState, String) {
    let dir = tempfile::tempdir().expect("temp dir");
    let app = AppState::new(paths(&dir)).expect("app");
    let request = NewCharacterRequest {
        name: name.into(),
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
fn the_sheet_prints_the_default_layout_in_the_characters_look() {
    let (_dir, app, id) = app(DtoRuleset::Dnd2014);
    app.set_character_art(&id, Some(70)).expect("art");
    let SheetRoute { layout, look } = app
        .print_route(&id, &app.settings().expect("s").sheet)
        .expect("route");
    assert_eq!(
        layout.id, "builtin:borealis-2014",
        "Borealis by the character's edition"
    );
    assert_eq!(look.art_amount, 70, "the character's own amount");
    let (pdf_bytes, html) = composed(&app, &id, &layout, &look);
    let out = app.sheet_file(&id, &pdf()).expect("pdf");
    assert_eq!(out.bytes, pdf_bytes);
    let preview = app
        .render_sheet(&id, &SheetOptionsDto::default())
        .expect("preview");
    assert_eq!(preview.html, html);
    assert!(preview.page_count >= 1);
    assert_eq!(
        app.sheet_file(&id, &html_file()).expect("html").bytes,
        html.as_bytes()
    );
}

/// The sheet-layouts tutorial: the save dialog suggested "Seraphine_Vale.pdf". The name is kept as
/// written, as layout exports are (`ids::readable_file_stem`).
#[test]
fn the_suggested_file_name_is_the_characters_name_as_written() {
    for (name, pdf_name) in [
        ("Seraphine Vale", "Seraphine Vale.pdf"),
        ("Mira Stone-Heart (draft)", "Mira Stone-Heart (draft).pdf"),
        ("AC/DC", "AC_DC.pdf"),
    ] {
        let (_dir, app, id) = named(name, DtoRuleset::Dnd2024);
        assert_eq!(
            app.sheet_file(&id, &pdf()).expect("pdf").file_name,
            pdf_name
        );
        let html = app.sheet_file(&id, &html_file()).expect("html").file_name;
        assert_eq!(html, pdf_name.replace(".pdf", ".html"));
    }
}

#[test]
fn the_route_follows_the_default_layout_the_design_and_the_app_art_default() {
    let (_dir, app, id) = app(DtoRuleset::Dnd2024);
    app.set_default_layout("builtin:compact").expect("default");
    app.set_character_design(&id, "auto").expect("design");
    app.save_settings(&serde_json::json!({"sheet": {"artDefault": 20}}))
        .expect("settings");
    let sheet = app.settings().expect("s").sheet;
    let SheetRoute { layout, look } = app.print_route(&id, &sheet).expect("route");
    assert_eq!(layout.id, "builtin:compact");
    assert_eq!(look.design, DesignChoice::Auto);
    assert_eq!(look.art_amount, 20, "no amount of its own: the app default");
    let compact = app.sheet_file(&id, &pdf()).expect("pdf").bytes;
    app.set_default_layout(BOREALIS_ID).expect("default");
    assert_ne!(app.sheet_file(&id, &pdf()).expect("pdf").bytes, compact);
}

/// Settings files of 1.5 apps: 1.5.0 had no `layout` and no `artDefault`; 1.5.1 to 1.5.3 wrote
/// them with the hidden switch's defaults.
const SETTINGS_1_5: [&str; 2] = [
    r#"{"sheet": {"paper": "letter", "formFillable": false, "theme": "colour", "edition": "auto",
        "styleFormatting": true, "swapAbilityPositions": false, "includeNonPreparedSpells": false}}"#,
    r#"{"sheet": {"paper": "letter", "formFillable": false, "theme": "colour", "edition": "auto",
        "styleFormatting": true, "swapAbilityPositions": false, "includeNonPreparedSpells": false,
        "layout": "builtin:borealis", "artDefault": 45}}"#,
];

/// A character file written by 1.5 (no `sheetDesign`, no `sheetArt`).
fn character_1_5() -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../crates/borealis-sheet/tests/data/brannoc-ironvale-2014.json");
    let text = std::fs::read_to_string(path).expect("1.5 character file");
    assert!(
        !text.contains("sheetDesign") && !text.contains("sheetArt"),
        "the fixture is a file from before 1.6"
    );
    text
}

/// Spec §14 / §20 "Migration": a 1.5 character file with 1.5 settings prints the Borealis layout
/// for its edition in the general design at art 45, which is what the engine's own default entry
/// points print (`render_pdf_with` / `render_html_with`: the layout the parity guard holds to
/// 1.5's pages, fields and text).
#[test]
fn a_1_5_character_with_1_5_settings_prints_as_1_5_did() {
    for settings in SETTINGS_1_5 {
        let dir = tempfile::tempdir().expect("temp dir");
        let paths = paths(&dir);
        std::fs::create_dir_all(&paths.data).expect("data dir");
        std::fs::write(paths.data.join("settings.json"), settings).expect("1.5 settings");
        let app = AppState::new(paths).expect("app");
        let sheet = app.settings().expect("settings").sheet;
        assert_eq!(sheet.layout, BOREALIS_ID, "1.5 settings use Borealis");
        assert_eq!(sheet.art_default, DEFAULT_ART_AMOUNT);
        let b64 = base64::engine::general_purpose::STANDARD.encode(character_1_5());
        let id = app
            .import_character("Brannoc Ironvale.json", &b64)
            .expect("import")
            .summary
            .id;
        app.load_character(&id).expect("open");

        let SheetRoute { layout, look } = app.print_route(&id, &sheet).expect("route");
        assert_eq!(
            layout.id, "builtin:borealis-2014",
            "Borealis for a 2014 character"
        );
        assert_eq!(look, SheetLook::default());
        assert_eq!(
            (look.design, look.art_amount),
            (DesignChoice::General, 45),
            "the general design at today's art"
        );

        let (pdf_1_5, html_1_5) = app
            .with_sheet(&id, |c, snap, content| {
                let o = sheet_options(&sheet);
                Ok((
                    borealis_sheet::render_pdf_with(c, snap, &o, content).expect("pdf"),
                    borealis_sheet::render_html_with(c, snap, &o, content).expect("html"),
                ))
            })
            .expect("render");
        assert_eq!(app.sheet_file(&id, &pdf()).expect("pdf").bytes, pdf_1_5);
        assert_eq!(
            app.render_sheet(&id, &SheetOptionsDto::default())
                .expect("preview")
                .html,
            html_1_5
        );
    }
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
/// amount and the saved file do not change.
#[test]
fn the_preview_follows_the_art_slider_before_the_amount_is_kept() {
    let (_dir, app, id) = app(DtoRuleset::Dnd2024);
    app.set_character_art(&id, Some(20)).expect("art");
    let at = |amount: Option<u8>| {
        let options = SheetOptionsDto {
            art_amount: amount,
            ..SheetOptionsDto::default()
        };
        app.render_sheet(&id, &options).expect("preview").html
    };
    let route = app
        .print_route(&id, &app.settings().expect("s").sheet)
        .expect("route");
    let rich = SheetLook {
        art_amount: 100,
        ..route.look.clone()
    };
    assert_eq!(
        at(None),
        composed(&app, &id, &route.layout, &route.look).1,
        "the kept 20"
    );
    assert_eq!(at(Some(100)), composed(&app, &id, &route.layout, &rich).1);
    assert_ne!(at(Some(100)), at(None), "the art changes the page");
    assert_eq!(at(Some(250)), at(Some(100)), "capped like a kept amount");
    assert_eq!(
        app.print_route(&id, &app.settings().expect("s").sheet)
            .expect("route"),
        route,
        "nothing is kept"
    );
    let file = SheetOptionsDto {
        art_amount: Some(100),
        ..pdf()
    };
    assert_eq!(
        app.sheet_file(&id, &file).expect("pdf").bytes,
        composed(&app, &id, &route.layout, &route.look).0,
        "files print the kept amount"
    );
}

#[test]
fn with_art_changes_only_a_route_given_an_amount() {
    let route = SheetRoute {
        layout: builtin_layouts().into_iter().next().expect("a built-in"),
        look: look_of(Some("auto"), Some(30), 45),
    };
    assert_eq!(with_art(route.clone(), None), route);
    let look = with_art(route, Some(80)).look;
    assert_eq!((look.design, look.art_amount), (DesignChoice::Auto, 80));
}
