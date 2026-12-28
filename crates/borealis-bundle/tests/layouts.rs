//! #87: user sheet layouts travel as `layout` items (`layouts/<key>.sheet-layout.json`): they round
//! trip, the latest edit wins on receive (SY4), hostile paths are refused, an app without layouts
//! refuses them, and the default-layout settings never travel.

mod common;

use borealis_bundle::{
    apply_plan, build_bundle, plan_receive, portable_settings, scan_layouts, Action, ApplyTargets,
    BuildRequest, Bundle, BundleError, BundleWriter, CharacterSelection, Item, ItemKind,
    ItemValidator, Limits, PackIndex, PackSelection, Usage,
};
use common::{file_entry, manifest_bytes, manifest_of, meta, raw_zip, write};
use std::io::Cursor;
use std::path::Path;

const T0: u64 = 1_700_000_000_000;
const LAYOUT: &[u8] =
    br#"{"format":"borealis.sheet-layout","version":1,"id":"lay-1","name":"Mine","pages":[]}"#;

struct Accept;
impl ItemValidator for Accept {
    fn character(&self, _: &str, bytes: &[u8]) -> Result<Vec<u8>, String> {
        Ok(bytes.to_vec())
    }
    fn pack(&self, _: &str, _: &Path) -> Result<(), String> {
        Ok(())
    }
    fn layout(&self, _: &str, bytes: &[u8]) -> Result<Vec<u8>, String> {
        Ok(bytes.to_vec())
    }
}

/// The default validator: an app without sheet layouts.
struct NoLayouts;
impl ItemValidator for NoLayouts {
    fn character(&self, _: &str, bytes: &[u8]) -> Result<Vec<u8>, String> {
        Ok(bytes.to_vec())
    }
    fn pack(&self, _: &str, _: &Path) -> Result<(), String> {
        Ok(())
    }
}

fn targets(root: &Path) -> ApplyTargets {
    ApplyTargets {
        characters_dir: root.join("characters"),
        library_dir: root.join("library"),
        trash_dir: root.join("sync/trash"),
        staging_dir: root.join("sync/staging"),
        layouts_dir: root.join("sheet-layouts"),
    }
}

fn bundle_with(key: &str, bytes: &[u8], ms: u64) -> Bundle<Cursor<Vec<u8>>> {
    let mut w = BundleWriter::new(Cursor::new(Vec::new()), meta());
    w.add_layout(key, bytes, ms).unwrap();
    let (cur, _) = w.finish().unwrap();
    Bundle::open(Cursor::new(cur.into_inner())).unwrap()
}

fn set_mtime(path: &Path, ms: u64) {
    let f = std::fs::File::options().write(true).open(path).unwrap();
    f.set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_millis(ms))
        .unwrap();
}

#[test]
fn every_layout_file_travels_and_round_trips() {
    let tmp = tempfile::tempdir().unwrap();
    let chars = tmp.path().join("characters");
    let lib = tmp.path().join("library");
    let layouts = tmp.path().join("sheet-layouts");
    write(&layouts.join("lay-1.sheet-layout.json"), LAYOUT);
    write(&layouts.join("notes.txt"), b"not a layout");
    write(&layouts.join("bad key.sheet-layout.json"), LAYOUT);
    let req = BuildRequest {
        characters_dir: &chars,
        library_dir: &lib,
        settings_file: None,
        meta: meta(),
        characters: CharacterSelection::All,
        packs: PackSelection::None,
        layouts_dir: Some(&layouts),
        bundled_index: PackIndex::new(),
        usage: Usage::default(),
        limits: Limits::default(),
    };
    let (cur, manifest, _) = build_bundle(Cursor::new(Vec::new()), &req).unwrap();
    let keys: Vec<_> = manifest
        .items
        .iter()
        .map(|i| (i.kind, i.key.as_str()))
        .collect();
    assert_eq!(keys, vec![(ItemKind::Layout, "lay-1")]);
    let mut b = Bundle::open(Cursor::new(cur.into_inner())).unwrap();
    b.verify_all().unwrap();
    let item = b.read_item(ItemKind::Layout, "lay-1").unwrap();
    assert_eq!(item.files[0].0, "layouts/lay-1.sheet-layout.json");
    assert_eq!(item.files[0].1, LAYOUT);
    // The local scan gives the same digest, so an identical copy is recognised.
    let local = scan_layouts(&layouts).unwrap();
    assert_eq!(local.len(), 1);
    assert_eq!(local[0].sha256, manifest.items[0].sha256);
    // No layouts_dir: no layouts.
    let none = BuildRequest {
        layouts_dir: None,
        ..req
    };
    let (_, m, _) = build_bundle(Cursor::new(Vec::new()), &none).unwrap();
    assert!(m.items.is_empty());
}

#[test]
fn the_most_recently_edited_layout_wins() {
    let root = tempfile::tempdir().unwrap();
    let t = targets(root.path());
    let local_path = t.layouts_dir.join("lay-1.sheet-layout.json");
    let older_local =
        br#"{"format":"borealis.sheet-layout","version":1,"id":"lay-1","name":"Old","pages":[]}"#;
    write(&local_path, older_local);
    set_mtime(&local_path, T0);

    // Incoming is newer: it replaces the local copy (which goes to the trash).
    let mut b = bundle_with("lay-1", LAYOUT, T0 + 1000);
    let plan = plan_receive(
        b.manifest(),
        &scan_layouts(&t.layouts_dir).unwrap(),
        &Default::default(),
    );
    assert_eq!(plan.entries[0].action, Action::ReplaceWithIncoming);
    let report = apply_plan(&mut b, &plan, &t, &Accept).unwrap();
    assert_eq!(
        report.replaced,
        vec![(ItemKind::Layout, "lay-1".to_string())]
    );
    assert_eq!(std::fs::read(&local_path).unwrap(), LAYOUT);
    assert_eq!(borealis_bundle::mtime_ms(&local_path), T0 + 1000);
    assert!(t.trash_dir.read_dir().unwrap().count() >= 1);

    // Incoming is older: the local copy stays.
    let mut b = bundle_with("lay-1", older_local, T0 - 5000);
    let plan = plan_receive(
        b.manifest(),
        &scan_layouts(&t.layouts_dir).unwrap(),
        &Default::default(),
    );
    assert_eq!(plan.entries[0].action, Action::KeepLocalNewer);
    let report = apply_plan(&mut b, &plan, &t, &Accept).unwrap();
    assert_eq!(report.kept_local.len(), 1);
    assert_eq!(std::fs::read(&local_path).unwrap(), LAYOUT);
}

#[test]
fn an_app_without_layouts_refuses_them() {
    let root = tempfile::tempdir().unwrap();
    let t = targets(root.path());
    let mut b = bundle_with("lay-1", LAYOUT, T0);
    let plan = plan_receive(b.manifest(), &[], &Default::default());
    let err = apply_plan(&mut b, &plan, &t, &NoLayouts).unwrap_err();
    assert!(matches!(err, BundleError::Rejected(_)), "{err}");
    assert!(!t.layouts_dir.exists(), "nothing written");
}

fn layout_item(key: &str, path: &str, bytes: &[u8]) -> Item {
    let f = file_entry(path, bytes);
    Item {
        kind: ItemKind::Layout,
        key: key.into(),
        sha256: f.sha256.clone(),
        size: f.size,
        edited_at_ms: T0,
        files: vec![f],
        required_packs: Vec::new(),
    }
}

#[test]
fn hostile_layout_paths_are_refused() {
    for (key, path) in [
        ("lay-1", "layouts/other.sheet-layout.json"),
        ("lay-1", "layouts/../lay-1.sheet-layout.json"),
        ("lay-1", "characters/lay-1.sheet-layout.json"),
        ("lay-1", "layouts/lay-1.json"),
        ("../x", "layouts/../x.sheet-layout.json"),
    ] {
        let m = manifest_of(vec![layout_item(key, path, LAYOUT)]);
        let z = raw_zip(&[("manifest.json", &manifest_bytes(&m)), (path, LAYOUT)]);
        assert!(Bundle::open(Cursor::new(z)).is_err(), "{key} {path}");
    }
    // A layout must be a JSON object.
    let mut w = BundleWriter::new(Cursor::new(Vec::new()), meta());
    assert!(w.add_layout("lay-2", b"[1]", T0).is_err());
    assert!(w.add_layout("bad/key", LAYOUT, T0).is_err());
}

#[test]
fn the_default_layout_settings_never_travel() {
    let full = serde_json::json!({
        "playerName": "Pat",
        "sheet": {"theme": "ink", "layout": "mine", "classicReturn": "x", "artDefault": 60}
    });
    let portable = portable_settings(&full);
    assert_eq!(portable["sheet"]["theme"], "ink");
    assert_eq!(portable["sheet"]["artDefault"], 60);
    assert!(portable["sheet"].get("layout").is_none());
    assert!(portable["sheet"].get("classicReturn").is_none());
}
