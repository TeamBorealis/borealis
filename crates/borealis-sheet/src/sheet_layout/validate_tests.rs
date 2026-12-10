//! Validation of untrusted layout files (spec §8, §20 "Import safety").

use serde_json::{json, Value};

use super::*;

/// A valid one-page layout to break in each test.
fn base() -> Value {
    json!({
        "format": "borealis.sheet-layout", "version": 1, "id": "t1", "name": "Test",
        "pages": [{ "id": "p1", "role": "core", "print": "always", "blocks": [
            { "id": "hdr", "kind": "header", "x": 0, "y": 0, "w": 12, "h": 3, "arrangement": "slim" },
            { "id": "skl", "kind": "skills", "x": 0, "y": 3, "w": 6, "h": 11, "options": { "sort": "name" } }
        ]}]
    })
}

fn parse(v: &Value) -> Result<LayoutImport, LayoutError> {
    parse_layout(v.to_string().as_bytes())
}

fn block(id: &str, x: i64, y: i64, w: i64, h: i64) -> Value {
    json!({ "id": id, "kind": "notes", "x": x, "y": y, "w": w, "h": h })
}

fn with_blocks(extra: Vec<Value>) -> Value {
    let mut v = base();
    let blocks = v["pages"][0]["blocks"].as_array_mut().expect("blocks");
    blocks.extend(extra);
    v
}

fn unplaced(i: &LayoutImport) -> Vec<(usize, usize)> {
    i.problems
        .iter()
        .filter(|p| p.action == ProblemAction::Unplaced)
        .map(|p| (p.page.unwrap_or(99), p.block.unwrap_or(99)))
        .collect()
}

#[test]
fn a_valid_file_has_no_problems() {
    let i = parse(&base()).expect("loads");
    assert!(i.is_clean() && i.problems.is_empty());
    assert_eq!(i.layout.text, TextSizes::default());
    assert_eq!(i.layout.grid, GridSize::default());
}

#[test]
fn oversized_and_non_json_files_are_refused() {
    let big = vec![b' '; MAX_FILE_BYTES + 1];
    assert_eq!(parse_layout(&big), Err(LayoutError::TooLarge));
    assert!(matches!(
        parse_layout(b"{not json"),
        Err(LayoutError::NotJson(_))
    ));
    let deep = "[".repeat(100_000);
    assert!(matches!(
        parse_layout(deep.as_bytes()),
        Err(LayoutError::NotJson(_))
    ));
}

#[test]
fn files_of_another_format_are_refused() {
    assert_eq!(parse(&json!([1, 2])), Err(LayoutError::NotALayout));
    let mut v = base();
    v["format"] = json!("borealis.sheet-design");
    assert_eq!(parse(&v), Err(LayoutError::NotALayout));
}

#[test]
fn newer_versions_are_refused_with_the_update_message() {
    let mut v = base();
    v["version"] = json!(2);
    let err = parse(&v).expect_err("newer");
    assert_eq!(err, LayoutError::NewerVersion);
    assert_eq!(
        err.to_string(),
        "This layout was made with a newer Borealis. Update to use it."
    );
    for bad in [json!(0), json!("1"), json!(1.5), Value::Null] {
        v["version"] = bad;
        assert!(matches!(parse(&v), Err(LayoutError::BadVersion(_))), "{v}");
    }
    v.as_object_mut().expect("object").remove("version");
    assert!(matches!(parse(&v), Err(LayoutError::BadVersion(_))));
}

#[test]
fn design_picture_and_script_keys_are_refused_anywhere() {
    for (path, key) in [
        ("", "design"),
        ("/pages/0", "backgroundImage"),
        ("/pages/0/blocks/1", "Art"),
        ("/pages/0/blocks/1/options", "src"),
    ] {
        let mut v = base();
        v.pointer_mut(path)
            .and_then(Value::as_object_mut)
            .expect(path)
            .insert(key.into(), json!("x"));
        assert!(
            matches!(parse(&v), Err(LayoutError::Forbidden(_))),
            "{key} at {path}"
        );
    }
}

#[test]
fn links_paths_and_scripts_in_strings_are_refused() {
    for s in [
        "https://example.com/a.png",
        "data:image/png;base64,AAAA",
        "javascript:alert(1)",
        "file:///etc/passwd",
        "x<script>y</script>",
    ] {
        let mut v = base();
        v["pages"][0]["blocks"][1]["title"] = json!(s);
        assert!(matches!(parse(&v), Err(LayoutError::Forbidden(_))), "{s}");
        let mut v = base();
        v["unknownKey"] = json!([{ "deep": s }]);
        assert!(
            matches!(parse(&v), Err(LayoutError::Forbidden(_))),
            "{s} in an unknown key"
        );
    }
}

#[test]
fn markup_that_is_not_a_script_is_kept_as_text() {
    let mut v = base();
    v["pages"][0]["blocks"][1]["title"] = json!("<b>Skills</b> & more");
    let l = parse(&v).expect("loads").layout;
    assert_eq!(
        l.pages[0].blocks[1].effective_title(),
        Some("<b>Skills</b> & more")
    );
}

#[test]
fn malformed_shapes_are_refused() {
    let mut v = base();
    v.as_object_mut().expect("object").remove("pages");
    assert!(matches!(parse(&v), Err(LayoutError::Malformed(_))));
    let mut v = base();
    v["pages"][0]["role"] = json!("cover");
    assert!(matches!(parse(&v), Err(LayoutError::Malformed(_))));
    let mut v = base();
    v["pages"][0]["blocks"][0]["x"] = json!("0");
    assert!(matches!(parse(&v), Err(LayoutError::Malformed(_))));
    let mut v = base();
    v["id"] = json!(" \u{7}");
    assert!(matches!(parse(&v), Err(LayoutError::Malformed(_))));
}

#[test]
fn page_and_grid_caps_are_enforced() {
    let mut v = base();
    v["grid"] = json!({ "columns": 10, "rows": 58 });
    assert_eq!(parse(&v), Err(LayoutError::Grid(10, 58)));
    let mut v = base();
    v["pages"] = json!([]);
    assert_eq!(parse(&v), Err(LayoutError::NoPages));
    let page = |i: usize| json!({ "id": format!("p{i}"), "role": "other", "blocks": [] });
    let mut v = base();
    v["pages"] = Value::Array((0..=MAX_PAGES).map(page).collect());
    assert_eq!(parse(&v), Err(LayoutError::TooManyPages));
    v["pages"] = Value::Array((0..MAX_PAGES).map(page).collect());
    assert!(parse(&v).is_ok());
    let mut v = base();
    v["pages"][0]["blocks"] = Value::Array(
        (0..=MAX_BLOCKS_PER_PAGE)
            .map(|i| block(&format!("b{i}"), 0, 0, 2, 2))
            .collect(),
    );
    assert_eq!(parse(&v), Err(LayoutError::TooManyBlocks(1)));
    let mut v = base();
    v["pages"] = json!([page(1), page(1)]);
    assert_eq!(parse(&v), Err(LayoutError::DuplicatePage("p1".into())));
}

#[test]
fn long_strings_are_shortened_and_reported() {
    let mut v = base();
    v["name"] = json!("n".repeat(MAX_NAME_CHARS + 5));
    v["description"] = json!("d".repeat(MAX_DESCRIPTION_CHARS + 1));
    v["pages"][0]["blocks"][1]["title"] = json!("t".repeat(MAX_TITLE_CHARS + 1));
    v["pages"][0]["blocks"][1]["options"] = json!({ "sort": "s".repeat(MAX_OTHER_CHARS + 1) });
    let i = parse(&v).expect("loads");
    assert_eq!(i.layout.name.chars().count(), MAX_NAME_CHARS);
    assert_eq!(i.layout.description.chars().count(), MAX_DESCRIPTION_CHARS);
    let skills = &i.layout.pages[0].blocks[1];
    assert_eq!(
        skills.effective_title().map(|t| t.chars().count()),
        Some(MAX_TITLE_CHARS)
    );
    assert_eq!(
        skills.options["sort"].as_str().map(str::len),
        Some(MAX_OTHER_CHARS)
    );
    assert_eq!(i.problems.len(), 4, "{:?}", i.problems);
    assert!(
        i.is_clean(),
        "shortening is an adjustment, not an unplaced block"
    );
}

#[test]
fn control_characters_are_stripped_without_a_report() {
    let mut v = base();
    v["name"] = json!("Mi\u{0}ne\n\t");
    v["pages"][0]["blocks"][1]["title"] = json!("Sk\u{1b}[31mills");
    let i = parse(&v).expect("loads");
    assert_eq!(i.layout.name, "Mine");
    assert_eq!(
        i.layout.pages[0].blocks[1].effective_title(),
        Some("Sk[31mills")
    );
    assert!(i.problems.is_empty());
}

#[test]
fn an_empty_name_becomes_untitled() {
    let mut v = base();
    v["name"] = json!("   ");
    let i = parse(&v).expect("loads");
    assert_eq!(i.layout.name, "Untitled layout");
    assert_eq!(i.problems.len(), 1);
}

#[test]
fn text_sizes_are_clamped_to_their_ranges() {
    let mut v = base();
    v["text"] = json!({ "base": 12, "min": 5 });
    v["pages"][0]["blocks"][1]["fit"] = json!({ "shrink": true, "min": 4.0, "base": 6.5 });
    v["continuation"] = json!({ "columns": 0 });
    let i = parse(&v).expect("loads");
    assert_eq!(i.layout.text.base, TEXT_BASE_RANGE.1);
    assert_eq!(i.layout.text.min, TEXT_FLOOR_PT);
    let fit = i.layout.pages[0].blocks[1].fit.clone().expect("fit");
    assert_eq!(
        (fit.min, fit.base, fit.shrink),
        (Some(TEXT_FLOOR_PT), Some(6.5), Some(true))
    );
    assert_eq!(i.layout.continuation.columns, 1);
    assert_eq!(i.problems.len(), 4, "{:?}", i.problems);
    assert!(i
        .problems
        .iter()
        .all(|p| p.action == ProblemAction::Adjusted));
}

#[test]
fn reading_order_is_repaired() {
    let mut v = base();
    v["pages"][0]["order"] = json!(["skl", "ghost", "skl"]);
    let i = parse(&v).expect("loads");
    assert_eq!(
        i.layout.pages[0].order,
        Some(vec!["skl".to_string(), "hdr".to_string()])
    );
    assert_eq!(i.problems.len(), 1);
    let mut v = base();
    v["pages"][0]["order"] = json!(["skl", "hdr"]);
    assert!(parse(&v).expect("loads").problems.is_empty());
}

#[test]
fn blocks_under_the_floor_or_outside_the_grid_are_unplaced() {
    let v = with_blocks(vec![
        block("thin", 6, 3, 1, 4),
        block("short", 6, 8, 3, 1),
        block("wide", 11, 20, 2, 2),
        block("low", 0, 57, 2, 2),
        block("neg", -1, 30, 2, 2),
        block("fine", 10, 40, 2, 2),
    ]);
    let i = parse(&v).expect("loads");
    assert_eq!(unplaced(&i), [(0, 2), (0, 3), (0, 4), (0, 5), (0, 6)]);
    assert!(!i.is_clean());
    assert!(
        i.problems[0].message.contains("at least 2 x 2"),
        "{}",
        i.problems[0].message
    );
}

#[test]
fn overlaps_and_duplicate_ids_unplace_the_later_block() {
    let mut v = with_blocks(vec![block("over", 4, 10, 4, 4), block("hdr", 8, 20, 2, 2)]);
    v["pages"].as_array_mut().expect("pages").push(json!({
        "id": "p2", "role": "other", "blocks": [block("skl", 0, 0, 2, 2), block("ok", 2, 0, 2, 2)]
    }));
    let i = parse(&v).expect("loads");
    assert_eq!(unplaced(&i), [(0, 2), (0, 3), (1, 0)]);
    assert!(
        i.problems[0].message.contains("overlaps Skills"),
        "{}",
        i.problems[0].message
    );
    assert!(
        i.problems[1].message.contains("same id"),
        "{}",
        i.problems[1].message
    );
}

#[test]
fn into_placed_moves_offending_blocks_to_the_tray() {
    let mut v = with_blocks(vec![block("over", 4, 10, 4, 4), block("fine", 6, 3, 2, 2)]);
    v["pages"][0]["order"] = json!(["fine", "over", "skl", "hdr"]);
    let i = parse(&v).expect("loads");
    let (layout, tray) = i.into_placed();
    let ids: Vec<&str> = layout.pages[0]
        .blocks
        .iter()
        .map(|b| b.id.as_str())
        .collect();
    assert_eq!(ids, ["hdr", "skl", "fine"]);
    assert_eq!(
        layout.pages[0].order,
        Some(vec!["fine".into(), "skl".into(), "hdr".into()])
    );
    assert_eq!(tray.len(), 1);
    assert_eq!((tray[0].page, tray[0].block.id.as_str()), (0, "over"));
    assert_eq!(check_layout(&layout), Ok(vec![]));
}

#[test]
fn check_layout_reports_without_changing() {
    let mut l = parse(&base()).expect("loads").layout;
    l.pages[0].blocks[1].w = 1;
    l.text.base = 20.0;
    let problems = check_layout(&l).expect("not fatal");
    assert_eq!(problems.len(), 2, "{problems:?}");
    assert_eq!(l.text.base, 20.0);
    l.version = 2;
    assert_eq!(check_layout(&l), Err(LayoutError::NewerVersion));
}

#[test]
fn mangled_files_never_panic() {
    let src = builtin_for("builtin:compact", LayoutEdition::Any)
        .expect("compact")
        .to_json()
        .into_bytes();
    let mut seed: u64 = 0x9E37_79B9_7F4A_7C15;
    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    let bytes = b"{}[],:\"0123456789-.e\\ abcxyz";
    for _ in 0..3_000 {
        let mut doc = src.clone();
        for _ in 0..(next() % 4 + 1) {
            let at = usize::try_from(next()).unwrap_or(0) % doc.len();
            let b = bytes[usize::try_from(next()).unwrap_or(0) % bytes.len()];
            doc[at] = b;
        }
        if let Ok(i) = parse_layout(&doc) {
            let (layout, _) = i.into_placed();
            assert!(check_layout(&layout).is_ok());
        }
    }
}
