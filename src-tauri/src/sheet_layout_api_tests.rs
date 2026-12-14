use super::*;
use borealis_sheet::sheet_layout::LAYOUT_VERSION;

fn builtin(id: &str) -> Layout {
    builtin_layouts()
        .into_iter()
        .find(|l| l.id == id)
        .expect("built-in")
}

fn user(id: &str, name: &str, from: &str, edited_ms: u64) -> StoredLayout {
    StoredLayout {
        layout: Layout {
            id: id.into(),
            name: name.into(),
            ..builtin(from)
        },
        edited_ms,
    }
}

fn lib(users: Vec<StoredLayout>) -> Library {
    Library {
        builtins: builtin_layouts(),
        users,
    }
}

fn choice(layout: &str, ret: Option<&str>) -> DefaultChoice {
    DefaultChoice {
        layout: layout.into(),
        classic_return: ret.map(str::to_string),
    }
}

#[test]
fn the_list_shows_borealis_once_then_the_users_layouts() {
    let l = lib(vec![user("mine", "Mine", "builtin:compact", 5)]);
    let list = layout_list(&l, &choice(BOREALIS_ID, None));
    let ids: Vec<&str> = list.layouts.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(
        ids,
        [
            BOREALIS_ID,
            "builtin:compact",
            CLASSIC_ID,
            "builtin:blank",
            "mine"
        ]
    );
    assert!(list.layouts[0].builtin && !list.layouts[4].builtin);
    assert_eq!(list.layouts[4].edited_ms, Some(5));
    assert_eq!(list.layouts[0].name, "Borealis");
    assert!(!list.layouts[0].thumbnail.is_empty());
    assert_eq!(list.effective_id, BOREALIS_ID);
    assert!(list.note.is_none() && !list.classic);
    assert!(list.leaves_out.is_empty(), "{:?}", list.leaves_out);
}

#[test]
fn a_missing_default_falls_back_to_borealis_with_a_note() {
    let list = layout_list(&lib(vec![]), &choice("gone-id", None));
    assert_eq!(list.default_id, "gone-id");
    assert_eq!(list.effective_id, BOREALIS_ID);
    assert_eq!(list.note.as_deref(), Some(MISSING_NOTE));
}

#[test]
fn the_blank_layout_leaves_out_core_content() {
    let out = leaves_out(&builtin("builtin:blank"));
    assert!(out.iter().any(|n| n.contains("Spell")), "{out:?}");
    assert!(!out.iter().any(|n| n == "Character header"), "{out:?}");
}

#[test]
fn nested_skills_count_as_skills() {
    let mut l = builtin("builtin:borealis-2024");
    for p in &mut l.pages {
        p.blocks.retain(|b| b.kind != "skills");
    }
    let nested = l
        .pages
        .iter()
        .flat_map(|p| &p.blocks)
        .any(|b| b.kind == "abilities" && b.effective_arrangement() == Some("nested"));
    let out = leaves_out(&l);
    assert_eq!(
        out.iter().any(|n| n == "Skills"),
        !nested,
        "{out:?} (nested: {nested})"
    );
}

#[test]
fn classic_on_remembers_the_default_and_off_restores_it() {
    let l = lib(vec![user("mine", "Mine", "builtin:compact", 1)]);
    let on = after_set_classic(&l, &choice("mine", None), true);
    assert_eq!(on, choice(CLASSIC_ID, Some("mine")));
    assert!(layout_list(&l, &on).classic);
    assert_eq!(after_set_classic(&l, &on, true), on, "already on");
    let off = after_set_classic(&l, &on, false);
    assert_eq!(off, choice("mine", None));
    assert!(!layout_list(&l, &off).classic);
    // Nothing remembered (or the remembered layout is gone): Borealis.
    assert_eq!(
        after_set_classic(&l, &choice(CLASSIC_ID, None), false),
        choice(BOREALIS_ID, None)
    );
    assert_eq!(
        after_set_classic(&l, &choice(CLASSIC_ID, Some("deleted")), false),
        choice(BOREALIS_ID, None)
    );
}

#[test]
fn classic_on_uses_the_newest_edited_classic() {
    let old = user("c-old", "Classic (edited)", CLASSIC_ID, 10);
    let new = user("c-new", "Classic (mine)", CLASSIC_ID, 20);
    let l = lib(vec![
        old,
        new,
        user("other", "Other", "builtin:compact", 30),
    ]);
    assert_eq!(
        after_set_classic(&l, &choice(BOREALIS_ID, None), true),
        choice("c-new", Some(BOREALIS_ID))
    );
}

#[test]
fn picking_from_the_list_keeps_the_classic_switch_in_step() {
    let l = lib(vec![user("c-mine", "Classic (edited)", CLASSIC_ID, 1)]);
    let start = choice("builtin:compact", None);
    let classic = after_set_default(&l, &start, "c-mine").expect("pick");
    assert_eq!(classic, choice("c-mine", Some("builtin:compact")));
    assert!(layout_list(&l, &classic).classic);
    let other_classic = after_set_default(&l, &classic, CLASSIC_ID).expect("pick");
    assert_eq!(
        other_classic.classic_return.as_deref(),
        Some("builtin:compact")
    );
    let plain = after_set_default(&l, &classic, "builtin:blank").expect("pick");
    assert_eq!(plain, choice("builtin:blank", None));
    assert!(after_set_default(&l, &start, "nope").is_err());
}

#[test]
fn deleting_the_default_falls_back_to_borealis() {
    assert_eq!(
        after_delete(&choice("x", Some("y")), "x"),
        choice(BOREALIS_ID, Some("y"))
    );
    assert_eq!(
        after_delete(&choice(CLASSIC_ID, Some("y")), "y"),
        choice(CLASSIC_ID, None)
    );
}

#[test]
fn saving_a_built_in_makes_an_edited_copy_that_keeps_its_style() {
    let l = lib(vec![]);
    let (saved, copied) = prepare_save(&l, &builtin(CLASSIC_ID), false, "1.6.0").expect("save");
    assert!(copied);
    assert!(store::is_user_id(&saved.id));
    assert_eq!(saved.name, "Classic (edited)");
    assert_eq!(saved.style, LayoutStyle::Classic);
    assert_eq!(saved.created_with, "1.6.0");
    // A renamed copy keeps the user's name.
    let renamed = Layout {
        name: "My classic".into(),
        ..builtin(CLASSIC_ID)
    };
    assert_eq!(
        prepare_save(&l, &renamed, false, "1").expect("save").0.name,
        "My classic"
    );
}

#[test]
fn saving_a_user_layout_keeps_its_id_unless_save_as() {
    let mine = user("mine", "Mine", "builtin:compact", 1);
    let l = lib(vec![mine.clone()]);
    let (same, copied) = prepare_save(&l, &mine.layout, false, "1").expect("save");
    assert_eq!((same.id.as_str(), copied), ("mine", false));
    let (copy, copied) = prepare_save(&l, &mine.layout, true, "1").expect("save as");
    assert!(copied && copy.id != "mine");
}

#[test]
fn saving_refuses_overlapping_blocks() {
    let mut l = builtin("builtin:compact");
    let first = l.pages[0].blocks[0].clone();
    l.pages[0].blocks.push(Block {
        id: "dup".into(),
        ..first
    });
    let err = prepare_save(&lib(vec![]), &l, false, "1").expect_err("refused");
    assert_eq!(err.code, crate::error::ErrorCode::InvalidArgument);
}

fn file_of(layout: &Layout) -> Vec<u8> {
    serde_json::to_vec(layout).expect("json")
}

#[test]
fn import_conflict_replace_and_keep_both() {
    let mine = user("mine", "Mine", "builtin:compact", 1);
    let l = lib(vec![mine.clone()]);
    let bytes = file_of(&mine.layout);
    let ask = prepare_import(&l, &bytes, None).expect("import");
    assert_eq!(ask.conflict.as_deref(), Some("Mine"));
    let replace = prepare_import(&l, &bytes, Some(LayoutConflict::Replace)).expect("replace");
    assert!(replace.conflict.is_none());
    assert_eq!(replace.layout.id, "mine");
    let both = prepare_import(&l, &bytes, Some(LayoutConflict::KeepBoth)).expect("keep both");
    assert_ne!(both.layout.id, "mine");
    assert_eq!(both.layout.name, "Mine (2)");
    // A new id imports straight away.
    let fresh = Layout {
        id: "new-one".into(),
        ..mine.layout
    };
    let plan = prepare_import(&l, &file_of(&fresh), None).expect("import");
    assert!(plan.conflict.is_none());
    assert_eq!(plan.layout.id, "new-one");
}

#[test]
fn an_imported_built_in_id_gets_a_new_id() {
    let plan = prepare_import(&lib(vec![]), &file_of(&builtin(CLASSIC_ID)), None).expect("import");
    assert!(store::is_user_id(&plan.layout.id));
    assert_eq!(
        plan.layout.name, "Classic (2)",
        "the built-in keeps its name"
    );
    assert_eq!(plan.layout.style, LayoutStyle::Classic);
}

#[test]
fn import_moves_offending_blocks_to_the_tray() {
    let mut l = Layout {
        id: "imp".into(),
        ..builtin("builtin:compact")
    };
    let first = l.pages[0].blocks[0].clone();
    l.pages[0].blocks.push(Block {
        id: "overlapper".into(),
        ..first
    });
    let plan = prepare_import(&lib(vec![]), &file_of(&l), None).expect("import");
    assert!(!plan.unplaced.is_empty());
    assert!(plan.problems.iter().any(|p| p.action == "unplaced"));
    let placed: usize = plan.layout.pages.iter().map(|p| p.blocks.len()).sum();
    let original: usize = l.pages.iter().map(|p| p.blocks.len()).sum();
    assert_eq!(placed + plan.unplaced.len(), original);
}

#[test]
fn import_refuses_a_newer_version_and_junk() {
    let mut v = serde_json::to_value(builtin("builtin:compact")).expect("json");
    v["version"] = serde_json::json!(LAYOUT_VERSION + 1);
    let err = prepare_import(&lib(vec![]), &serde_json::to_vec(&v).expect("bytes"), None)
        .expect_err("newer");
    assert_eq!(
        err.message,
        "This layout was made with a newer Borealis. Update to use it."
    );
    assert!(prepare_import(&lib(vec![]), b"not json", None).is_err());
}

#[test]
fn export_names_the_file_after_the_layout() {
    let (name, bytes) = export_file(&builtin(CLASSIC_ID)).expect("export");
    assert_eq!(name, "Classic.sheet-layout.json");
    assert!(parse_layout(&bytes).is_ok());
}

#[test]
fn export_of_the_editor_draft_writes_what_it_shows() {
    let (name, _) = export_draft(&lib(vec![]), &builtin(CLASSIC_ID), "1.6.0").expect("export");
    let file = |n: &str| {
        format!(
            "{}{LAYOUT_FILE_EXTENSION}",
            crate::ids::readable_file_stem(n, "layout")
        )
    };
    assert_eq!(
        name,
        file("Classic"),
        "an unchanged built-in keeps its name"
    );

    let mut draft = builtin(CLASSIC_ID);
    let first = draft.pages[0].blocks[0].clone();
    draft.pages[0].blocks.retain(|b| b.id != first.id);
    let (name, bytes) = export_draft(&lib(vec![]), &draft, "1.6.0").expect("export");
    assert_eq!(name, file("Classic (edited)"), "an edited built-in");
    let read = parse_layout(&bytes).expect("a layout file").layout;
    assert_eq!(read.name, "Classic (edited)");
    assert_eq!(read.created_with, "1.6.0");
    assert!(
        read.pages[0].blocks.iter().all(|b| b.id != first.id),
        "the unsaved removal"
    );

    let mine = Layout {
        name: "Mine".into(),
        ..draft.clone()
    };
    let (name, _) = export_draft(&lib(vec![]), &mine, "1.6.0").expect("export");
    assert_eq!(name, file("Mine"), "a renamed draft keeps its name");

    let mut broken = draft;
    let overlap = borealis_sheet::sheet_layout::Block {
        id: "overlap".into(),
        ..broken.pages[0].blocks[0].clone()
    };
    broken.pages[0].blocks.push(overlap);
    assert!(
        export_draft(&lib(vec![]), &broken, "1.6.0").is_err(),
        "a draft that breaks the rules"
    );
}

#[test]
fn the_catalogue_lists_every_kind_with_its_arrangements() {
    let c = catalogue();
    assert_eq!(c.kinds.len(), CATALOGUE.len());
    assert_eq!((c.grid.columns, c.grid.rows, c.grid.floor), (12, 58, 2));
    let skills = c.kinds.iter().find(|k| k.id == "skills").expect("skills");
    assert_eq!(skills.group, "core");
    assert!(skills.arrangements.iter().any(|a| a.classic));
    let wire = serde_json::to_value(&c).expect("json");
    assert!(wire["grid"]["textFloor"].is_number());
    assert!(wire["grid"]["baseRange"].is_array());
}

#[test]
fn old_settings_files_get_the_layout_defaults() {
    let s: crate::settings::SheetSettings = serde_json::from_str("{}").expect("settings");
    assert_eq!(s.layout, BOREALIS_ID);
    assert_eq!(s.classic_return, None);
    assert_eq!(s.art_default, 45);
    let bad = crate::settings::AppSettings::default()
        .patched(&serde_json::json!({"sheet": {"artDefault": 101}}));
    assert!(bad.is_err());
}

#[test]
fn dtos_use_the_ui_field_names() {
    let list = layout_list(&lib(vec![]), &choice(BOREALIS_ID, None));
    let v = serde_json::to_value(&list).expect("json");
    for key in [
        "layouts",
        "defaultId",
        "effectiveId",
        "classic",
        "note",
        "leavesOut",
    ] {
        assert!(v.get(key).is_some(), "{key}");
    }
    let first = &v["layouts"][0];
    for key in [
        "id",
        "name",
        "description",
        "author",
        "builtin",
        "style",
        "edition",
        "thumbnail",
        "editedMs",
    ] {
        assert!(first.get(key).is_some(), "{key}");
    }
    assert_eq!(first["style"], "borealis");
}
