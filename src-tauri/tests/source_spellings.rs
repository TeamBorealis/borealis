//! GitHub #92: a book whose elements spell its name with different apostrophes (one element with a
//! typographic one, the rest with a straight one) is one book: the Sources page and the Compendium's
//! source filter list it once, and a restriction saved with either spelling covers all of it.

use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use borealis_lib::content_dto::ImportPackRequest;
use borealis_lib::content_packs::NullSink;
use borealis_lib::dto::{AbilityMethodDto, NewCharacterRequest, OptionsPatch, Ruleset};
use borealis_lib::state::{AppPaths, AppState};
use std::path::PathBuf;

const BOOK: &str = "Tester's Guide";

const BOOK_XML: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<elements>
  <info><name>Spelling Books</name>
    <update version="1.0.0"><file name="spelling-books.xml" url="https://example.invalid/spelling-books.xml"/></update>
  </info>
  <element name="Tester's Guide" type="Source" source="Core" id="ID_TEST_SOURCE_TG">
    <description><p>A test book.</p></description>
    <setters><set name="url"></set><set name="abbreviation">TG</set></setters>
  </element>
  <element name="Guide Gift" type="Feat" source="Tester's Guide" id="ID_TEST_FEAT_TG_ONE">
    <description><p>A test feat.</p></description>
    <sheet display="true"><description>Test feat.</description></sheet>
    <setters><set name="category">General</set></setters>
  </element>
  <element name="Guide Boon" type="Feat" source="Tester's Guide" id="ID_TEST_FEAT_TG_TWO">
    <description><p>A test feat.</p></description>
    <sheet display="true"><description>Test feat.</description></sheet>
    <setters><set name="category">General</set></setters>
  </element>
  <element name="Guide Rite" type="Class Feature" source="Tester’s Guide" id="ID_TEST_FEATURE_TG">
    <description><p>A test class feature.</p></description>
    <sheet display="true"><description>Test feature.</description></sheet>
  </element>
</elements>"#;

fn app() -> (tempfile::TempDir, AppState) {
    let dir = tempfile::tempdir().expect("temp dir");
    let paths = AppPaths {
        content_root: PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../content"),
        data: dir.path().to_path_buf(),
    };
    let app = AppState::new(paths).expect("state");
    app.import_pack(
        &ImportPackRequest {
            file_name: "spelling-books.xml".into(),
            content_base64: STANDARD.encode(BOOK_XML),
            format: None,
        },
        &NullSink,
    )
    .expect("import");
    (dir, app)
}

fn guides(ids: impl IntoIterator<Item = String>) -> Vec<String> {
    ids.into_iter().filter(|id| id.contains("Guide")).collect()
}

#[test]
fn the_sources_page_lists_the_book_once_with_all_its_elements() {
    let (_dir, app) = app();
    let sources = app.list_sources().expect("sources");
    let books: Vec<_> = sources.iter().filter(|s| s.id.contains("Guide")).collect();
    assert_eq!(books.len(), 1, "{books:?}");
    assert_eq!(books[0].id, BOOK);
    assert_eq!(books[0].element_count, 3);
    assert_eq!(books[0].description, "A test book.");
}

#[test]
fn the_compendium_source_filter_lists_the_book_once() {
    let (_dir, app) = app();
    let facets = app.compendium_facets().expect("facets");
    assert_eq!(
        guides(facets.sources.into_iter().map(|f| f.id)),
        [BOOK.to_string()]
    );
}

#[test]
fn a_restriction_saved_with_either_spelling_covers_the_whole_book() {
    let (_dir, app) = app();
    let request = NewCharacterRequest {
        name: "Mira".into(),
        ruleset: Ruleset::Dnd2014,
        starting_level: 1,
        gender: "f".into(),
        ability_method: AbilityMethodDto::PointBuy,
        options: OptionsPatch::default(),
        portrait: None,
        group: None,
    };
    let snap = app
        .create_character(Ruleset::Dnd2014, &request)
        .expect("create");
    let all: Vec<String> = app
        .list_sources()
        .expect("sources")
        .into_iter()
        .map(|s| s.id)
        .collect();
    let others: Vec<String> = all.iter().filter(|id| *id != BOOK).cloned().collect();

    // Switched off: the book is off, and it is listed once among the enabled sources.
    let off = app
        .set_source_restrictions(&snap.id, Some(&others))
        .expect("switch off");
    let enabled = off.source_restrictions.expect("restricted");
    assert!(guides(enabled).is_empty());

    // A setting saved while the page listed the typographic spelling keeps the book on.
    let mut saved = others.clone();
    saved.push("Tester’s Guide".into());
    let on = app
        .set_source_restrictions(&snap.id, Some(&saved))
        .expect("switch on");
    let enabled = on.source_restrictions.unwrap_or(all);
    assert_eq!(guides(enabled), [BOOK.to_string()]);
}
