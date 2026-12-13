//! A2 Stage 0: bundles as files. Export -> open (preview) -> accept through the app service, the
//! same validated apply path a device transfer uses; hostile files are refused with a plain message
//! and nothing is written.
#![cfg(feature = "device-link")]

mod contract_support;

use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use borealis_character::Character;
use borealis_lib::content_packs::NullSink;
use borealis_lib::device_sync::{inbox, DeviceSync, StateRef, SyncConfig, SyncEvents};
use borealis_lib::picked_paths::PickPurpose;
use borealis_lib::state::{AppPaths, AppState};
use borealis_lib::sync_dto::{LinkPackChoice, LinkSelection, LinkStatus};
use borealis_link::{MemoryStore, SecureStore};

struct Quiet;

impl SyncEvents for Quiet {
    fn status(&self, _: &LinkStatus) {}
    fn content(&self) -> &dyn borealis_lib::content_packs::EventSink {
        &NullSink
    }
}

struct Dev {
    data: tempfile::TempDir,
    state: Arc<AppState>,
    sync: Arc<DeviceSync>,
}

fn dev(name: &str) -> Dev {
    dev_with(name, false)
}

/// A device; `sheet_layouts` is the #87 switch.
fn dev_with(name: &str, sheet_layouts: bool) -> Dev {
    let data = tempfile::tempdir().unwrap();
    let paths = AppPaths {
        content_root: PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../content"),
        data: data.path().to_path_buf(),
    };
    let state = Arc::new(AppState::new(paths).unwrap());
    let store = Arc::new(MemoryStore::default());
    let config = SyncConfig {
        bind_ip: Some(IpAddr::V4(Ipv4Addr::LOCALHOST)),
        device_name: name.into(),
        discovery: false,
        sheet_layouts,
    };
    let sync = DeviceSync::new(
        Arc::clone(&state) as Arc<dyn StateRef>,
        Arc::new(Quiet),
        config,
        move || Ok(Arc::clone(&store) as Arc<dyn SecureStore>),
    );
    Dev {
        data,
        state,
        sync: Arc::new(sync),
    }
}

const ID: &str = "c_0123456789abcdef0123456789abcdef";

fn put_character(d: &Dev, name: &str, age: Duration) {
    let mut c = Character::new(name);
    c.meta.id = ID.into();
    let dir = d.state.characters_dir();
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(format!("{ID}.json"));
    std::fs::write(&path, c.to_json_string().unwrap()).unwrap();
    let when = SystemTime::now() - age;
    std::fs::File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .set_modified(when)
        .unwrap();
}

fn selection() -> LinkSelection {
    LinkSelection {
        character_ids: vec![ID.into()],
        packs: LinkPackChoice::Required,
    }
}

fn export(from: &Dev, dir: &Path) -> PathBuf {
    let built = from.sync.build_bundle_file(&selection()).unwrap();
    let dest = dir.join("Mira.borealis");
    let done = DeviceSync::save_bundle(&built, &dest).unwrap();
    assert_eq!(done.file_name, "Mira.borealis");
    assert_eq!((done.characters, done.packs), (1, 0));
    assert!(done.bytes > 0);
    dest
}

fn token(to: &Dev, path: &Path) -> String {
    to.state
        .picked
        .grant(path.to_path_buf(), PickPurpose::BundleFile)
        .unwrap()
        .token
}

fn open(to: &Dev, path: &Path) -> borealis_lib::sync_dto::BundlePreview {
    to.sync.open_bundle(&token(to, path)).unwrap()
}

fn local_name(d: &Dev) -> Option<String> {
    Character::load(&d.state.characters_dir().join(format!("{ID}.json")))
        .ok()
        .map(|c| c.meta.name)
}

/// Rewrite a bundle zip entry by entry; `f` may change an entry's bytes.
fn rewrite(src: &Path, dst: &Path, f: impl Fn(&str, &mut Vec<u8>)) {
    let mut zin = zip::ZipArchive::new(std::fs::File::open(src).unwrap()).unwrap();
    let mut zout = zip::ZipWriter::new(std::fs::File::create(dst).unwrap());
    for i in 0..zin.len() {
        let mut entry = zin.by_index(i).unwrap();
        let name = entry.name().unwrap().into_owned();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        f(&name, &mut bytes);
        zout.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zout.write_all(&bytes).unwrap();
    }
    zout.finish().unwrap();
}

#[test]
fn export_open_preview_accept_round_trip() {
    let (a, b) = (dev("Mac"), dev("Phone"));
    put_character(&a, "Mira", Duration::from_secs(60));
    let files = tempfile::tempdir().unwrap();
    let file = export(&a, files.path());

    // Preview: one new character, labelled with its name; nothing written yet.
    let preview = open(&b, &file);
    assert_eq!(preview.file_name, "Mira.borealis");
    assert_eq!(preview.source_device, "Mac");
    let rows = &preview.preview.items;
    assert_eq!(rows.len(), 1);
    assert_eq!(
        (rows[0].label.as_str(), rows[0].action.as_str()),
        ("Mira", "new")
    );
    assert_eq!(local_name(&b), None, "previewing writes nothing");

    // Accept: applied through the validated apply path, with the source edit time stamped.
    let summary = b.sync.accept_bundle(&preview.bundle_id).unwrap();
    assert_eq!(
        (summary.added, summary.replaced, summary.kept_local),
        (1, 0, 0)
    );
    assert_eq!(local_name(&b).as_deref(), Some("Mira"));
    let src_time = std::fs::metadata(a.state.characters_dir().join(format!("{ID}.json")))
        .unwrap()
        .modified()
        .unwrap();
    let got_time = std::fs::metadata(b.state.characters_dir().join(format!("{ID}.json")))
        .unwrap()
        .modified()
        .unwrap();
    let skew = src_time
        .duration_since(got_time)
        .unwrap_or_else(|e| e.duration());
    assert!(skew < Duration::from_secs(2), "edit time kept: {skew:?}");
    assert!(file.exists(), "the user's file is never deleted");

    // Opening it again: already here.
    let again = open(&b, &file);
    assert_eq!(again.preview.items[0].action, "identical");
    b.sync.discard_bundle(&again.bundle_id);
    assert!(b.sync.accept_bundle(&again.bundle_id).is_err());
}

#[test]
fn newest_edit_wins_and_the_replaced_copy_goes_to_the_trash() {
    let (a, b) = (dev("Mac"), dev("Phone"));
    let files = tempfile::tempdir().unwrap();
    // The phone has an older copy: the bundle replaces it, the old one is kept in the trash.
    put_character(&b, "Mira (old)", Duration::from_secs(3600));
    put_character(&a, "Mira", Duration::from_secs(60));
    let newer = export(&a, files.path());
    let preview = open(&b, &newer);
    assert_eq!(preview.preview.items[0].action, "replace");
    let summary = b.sync.accept_bundle(&preview.bundle_id).unwrap();
    assert_eq!((summary.replaced, summary.added), (1, 0));
    assert_eq!(local_name(&b).as_deref(), Some("Mira"));
    let trash = b.data.path().join("sync").join("trash");
    assert_eq!(
        std::fs::read_dir(trash).unwrap().count(),
        1,
        "old copy kept"
    );

    // The phone's copy is newer than an old bundle: kept.
    let (c, d) = (dev("Mac 2"), dev("Phone 2"));
    put_character(&c, "Mira (stale)", Duration::from_secs(7200));
    put_character(&d, "Mira (mine)", Duration::from_secs(10));
    let older = export(&c, files.path());
    let preview = open(&d, &older);
    assert_eq!(preview.preview.items[0].action, "keep_local");
    let summary = d.sync.accept_bundle(&preview.bundle_id).unwrap();
    assert_eq!((summary.kept_local, summary.replaced), (1, 0));
    assert_eq!(local_name(&d).as_deref(), Some("Mira (mine)"));
}

/// HW1 S9 (emulator): a newer copy received while that character was open was written to disk, but
/// the open session kept the old copy, showed it, and the next (auto)save wrote it back over the
/// newer one. The open character now follows the received copy.
#[test]
fn an_open_character_follows_a_received_newer_copy() {
    let (a, b) = (dev("Mac"), dev("Phone"));
    let files = tempfile::tempdir().unwrap();
    put_character(&b, "Mira (old)", Duration::from_secs(3600));
    assert_eq!(b.state.load_character(ID).unwrap().name, "Mira (old)");
    put_character(&a, "Mira", Duration::from_secs(60));
    let preview = open(&b, &export(&a, files.path()));
    assert_eq!(preview.preview.items[0].action, "replace");
    b.sync.accept_bundle(&preview.bundle_id).unwrap();
    assert_eq!(b.state.get_snapshot(ID).unwrap().name, "Mira");
    b.state.save_character(ID).unwrap();
    assert_eq!(
        local_name(&b).as_deref(),
        Some("Mira"),
        "a save keeps the received copy"
    );
}

#[test]
fn a_tampered_bundle_is_refused_with_a_plain_message_and_writes_nothing() {
    let (a, b) = (dev("Mac"), dev("Phone"));
    put_character(&a, "Mira", Duration::from_secs(60));
    let files = tempfile::tempdir().unwrap();
    let good = export(&a, files.path());
    let bad = files.path().join("tampered.borealis");
    // Same size, different content: the manifest's checksum no longer matches.
    rewrite(&good, &bad, |name, bytes| {
        if name == format!("characters/{ID}.json") {
            let at = bytes.iter().position(|&c| c == b'M').unwrap();
            bytes[at] = b'N';
        }
    });
    let err = b.sync.open_bundle(&token(&b, &bad)).unwrap_err();
    assert!(
        err.message.contains("damaged or was changed")
            && err.message.contains("Nothing was changed"),
        "{}",
        err.message
    );
    assert!(!err.message.contains("sha") && !err.message.contains("zip"));
    assert_eq!(local_name(&b), None);
}

#[test]
fn a_file_changed_between_preview_and_accept_is_refused() {
    let (a, b) = (dev("Mac"), dev("Phone"));
    put_character(&a, "Mira", Duration::from_secs(60));
    let files = tempfile::tempdir().unwrap();
    let file = export(&a, files.path());
    let preview = open(&b, &file);
    let other = dev("Other");
    put_character(&other, "Mallory", Duration::from_secs(30));
    let elsewhere = tempfile::tempdir().unwrap();
    let swapped = export(&other, elsewhere.path());
    std::fs::copy(&swapped, &file).unwrap();
    let err = b.sync.accept_bundle(&preview.bundle_id).unwrap_err();
    assert!(
        err.message.contains("Nothing was changed"),
        "{}",
        err.message
    );
    assert_eq!(local_name(&b), None);
}

#[test]
fn something_that_is_not_a_bundle_or_is_oversize_is_refused_plainly() {
    let b = dev("Phone");
    let files = tempfile::tempdir().unwrap();
    let junk = files.path().join("notes.borealis");
    std::fs::write(&junk, b"just some text, not a zip").unwrap();
    let err = b.sync.open_bundle(&token(&b, &junk)).unwrap_err();
    assert!(
        err.message.contains("not a Borealis bundle"),
        "{}",
        err.message
    );

    // A zip with no manifest.
    let plain_zip = files.path().join("plain.borealis");
    let mut z = zip::ZipWriter::new(std::fs::File::create(&plain_zip).unwrap());
    z.start_file("hello.txt", zip::write::SimpleFileOptions::default())
        .unwrap();
    z.write_all(b"hi").unwrap();
    z.finish().unwrap();
    let err = b.sync.open_bundle(&token(&b, &plain_zip)).unwrap_err();
    assert!(
        err.message.contains("not a Borealis bundle"),
        "{}",
        err.message
    );

    // A file whose single entry is far over the per-file cap (64 MiB), compressed to almost nothing.
    let huge = files.path().join("huge.borealis");
    let mut z = zip::ZipWriter::new(std::fs::File::create(&huge).unwrap());
    z.start_file("manifest.json", zip::write::SimpleFileOptions::default())
        .unwrap();
    z.write_all(&vec![b' '; 70 << 20]).unwrap();
    z.finish().unwrap();
    let err = b.sync.open_bundle(&token(&b, &huge)).unwrap_err();
    assert!(
        err.message.contains("larger than Borealis accepts") || err.message.contains("damaged"),
        "{}",
        err.message
    );
    assert!(err.message.ends_with("Nothing was changed."));
    assert_eq!(local_name(&b), None);
}

#[test]
fn an_unknown_or_foreign_token_is_refused() {
    let b = dev("Phone");
    assert!(b.sync.open_bundle("pick_unknown").is_err());
    // A token minted for another purpose cannot open a bundle.
    let files = tempfile::tempdir().unwrap();
    let f = files.path().join("x.borealis");
    std::fs::write(&f, b"x").unwrap();
    let t = b
        .state
        .picked
        .grant(f, PickPurpose::ImportFile)
        .unwrap()
        .token;
    assert!(b.sync.open_bundle(&t).is_err());
}

#[test]
fn os_opened_bundles_are_queued_by_path_and_android_bytes_become_files() {
    use base64::engine::general_purpose::STANDARD;
    use base64::Engine as _;
    let b = dev("Phone");
    let files = tempfile::tempdir().unwrap();
    let path = files.path().join("Shared.BOREALIS");
    std::fs::write(&path, b"zip bytes").unwrap();
    assert!(inbox::push_opened_path(&path));
    assert!(!inbox::push_opened_path(&files.path().join("a.dnd5e")));
    assert_eq!(inbox::take_opened_paths(), vec![path]);
    assert!(inbox::take_opened_paths().is_empty());

    // Android: bytes with a .borealis name are set aside as a file in sync/incoming; others stay.
    let opened = vec![
        borealis_lib::content_preview::OpenedFile {
            file_name: "Mira.borealis".into(),
            content_base64: STANDARD.encode(b"PK-not-checked-here"),
            refused: None,
        },
        borealis_lib::content_preview::OpenedFile {
            file_name: "set.index".into(),
            content_base64: STANDARD.encode(b"<index/>"),
            refused: None,
        },
        borealis_lib::content_preview::OpenedFile {
            file_name: "msf:1234".into(),
            content_base64: STANDARD.encode(b"not a zip at all"),
            refused: None,
        },
        // H5wn8: a file Android did not open stays for the UI's message, even with a bundle's name
        borealis_lib::content_preview::OpenedFile {
            file_name: "Shared.borealis".into(),
            content_base64: String::new(),
            refused: Some("not opened".into()),
        },
    ];
    let rest = inbox::claim_bundles(&b.state, opened);
    let names: Vec<_> = rest.iter().map(|f| f.file_name.as_str()).collect();
    assert_eq!(names, ["set.index", "msf:1234", "Shared.borealis"]);
    let queued = inbox::take_opened_paths();
    assert_eq!(queued.len(), 1);
    assert!(queued[0].starts_with(borealis_lib::device_sync::incoming_dir(&b.state)));
}

#[test]
fn a_bundle_copied_by_the_app_is_deleted_after_accept_or_discard() {
    let (a, b) = (dev("Mac"), dev("Phone"));
    put_character(&a, "Mira", Duration::from_secs(60));
    let files = tempfile::tempdir().unwrap();
    let file = export(&a, files.path());
    let incoming = borealis_lib::device_sync::incoming_dir(&b.state);
    std::fs::create_dir_all(&incoming).unwrap();
    let mine = incoming.join("open-1.borealis");
    std::fs::copy(&file, &mine).unwrap();
    let p = open(&b, &mine);
    b.sync.accept_bundle(&p.bundle_id).unwrap();
    assert!(!mine.exists(), "our own copy is removed after Accept");
    std::fs::copy(&file, &mine).unwrap();
    let p = open(&b, &mine);
    b.sync.discard_bundle(&p.bundle_id);
    assert!(!mine.exists(), "and after Cancel");
}

/// Android hands the bundle over as bytes; the preview and the status line must still name the
/// file the user opened (seen on the emulator as "Opened open-<uuid>.borealis"), and the app's
/// copy (with its folder) is gone after Accept or Cancel.
#[test]
fn an_android_opened_bundle_keeps_its_own_name_and_its_copy_is_removed() {
    use base64::engine::general_purpose::STANDARD;
    use base64::Engine as _;
    let (a, b) = (dev("Mac"), dev("Phone"));
    put_character(&a, "Mira", Duration::from_secs(60));
    let files = tempfile::tempdir().unwrap();
    let bytes = std::fs::read(export(&a, files.path())).unwrap();
    let incoming = borealis_lib::device_sync::incoming_dir(&b.state);
    let opened = |name: &str| borealis_lib::content_preview::OpenedFile {
        file_name: name.into(),
        content_base64: STANDARD.encode(&bytes),
        refused: None,
    };
    for (given, shown) in [
        (
            "Mira from the phone.borealis",
            "Mira from the phone.borealis",
        ),
        ("../../evil/x.borealis", "x.borealis"),
        ("msf:1234", "msf_1234.borealis"),
    ] {
        assert!(inbox::claim_bundles(&b.state, vec![opened(given)]).is_empty());
        let queued = inbox::take_opened_paths();
        assert_eq!(queued.len(), 1, "{given}");
        assert!(
            queued[0].starts_with(&incoming),
            "{given}: copy stays in sync/incoming"
        );
        let p = open(&b, &queued[0]);
        assert_eq!(p.file_name, shown, "{given}");
        b.sync.discard_bundle(&p.bundle_id);
        assert!(!queued[0].exists(), "{given}: copy removed after Cancel");
    }
    assert!(inbox::claim_bundles(&b.state, vec![opened("Mira.borealis")]).is_empty());
    let queued = inbox::take_opened_paths();
    let p = open(&b, &queued[0]);
    b.sync.accept_bundle(&p.bundle_id).unwrap();
    assert!(!queued[0].exists(), "copy removed after Accept");
    let left: Vec<_> = std::fs::read_dir(&incoming).unwrap().collect();
    assert!(left.is_empty(), "no per-open folders left behind: {left:?}");
}

/// Z privacy gate (BR2/EM3 extended to bundles, local-search-spec section 11): with the app's
/// search index built, a paired device in the registry, the AI host key in the data folder and
/// planted copies of all of them inside a user pack, an "everything" export carries no `search/`
/// or `link/` path, no key file, no registry data and none of the index files' bytes.
#[test]
fn an_everything_export_carries_no_search_index_link_state_or_keys() {
    use borealis_link::{CertFingerprint, DeviceRegistry, PairedDevice, Platform};
    let a = dev("Mac");
    put_character(&a, "Mira", Duration::from_secs(60));
    let data = a.data.path();
    a.state.build_search_index_now().unwrap();
    let index_manifest = std::fs::read(data.join("search/v1/manifest.json")).unwrap();
    let peer = CertFingerprint::of_der(b"paired phone certificate");
    DeviceRegistry::default()
        .with_paired(PairedDevice::new(
            "Quillphone",
            Platform::Android,
            peer,
            1_800_000_000,
        ))
        .unwrap()
        .save(data)
        .unwrap();
    std::fs::write(data.join("ai-host-key.der"), b"KEYMATERIAL-DO-NOT-SEND").unwrap();
    let pack = a.state.paths.library().join("homebrew");
    std::fs::create_dir_all(pack.join("search/v1")).unwrap();
    std::fs::create_dir_all(pack.join("link")).unwrap();
    std::fs::write(
        pack.join("pack.json"),
        r#"{"format":"borealis-pack/1","id":"homebrew","name":"Homebrew","version":"1.0.0","origin":"custom","rulesets":["dnd2024"],"files":[]}"#,
    )
    .unwrap();
    std::fs::write(pack.join("search/v1/manifest.json"), &index_manifest).unwrap();
    std::fs::copy(
        a.state.paths.link_registry(),
        pack.join("link/devices.json"),
    )
    .unwrap();
    std::fs::write(pack.join("ai-host-key.der"), b"KEYMATERIAL-DO-NOT-SEND").unwrap();
    std::fs::write(pack.join("device.pem"), b"KEYMATERIAL-DO-NOT-SEND").unwrap();

    let built = a
        .sync
        .build_bundle_file(&LinkSelection {
            character_ids: vec![ID.into()],
            packs: LinkPackChoice::All,
        })
        .unwrap();
    let out = tempfile::tempdir().unwrap();
    let dest = out.path().join("all.borealis");
    DeviceSync::save_bundle(&built, &dest).unwrap();

    let mut zip = zip::ZipArchive::new(std::fs::File::open(&dest).unwrap()).unwrap();
    let mut names = Vec::new();
    let mut all = Vec::new();
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).unwrap();
        names.push(entry.name().unwrap().into_owned());
        entry.read_to_end(&mut all).unwrap();
    }
    assert!(
        names.iter().any(|n| n == "packs/homebrew/pack.json"),
        "{names:?}"
    );
    assert!(
        names.iter().any(|n| n.starts_with("characters/")),
        "{names:?}"
    );
    for n in &names {
        let lower = n.to_lowercase();
        assert!(
            !lower.contains("search/") && !lower.contains("link/") && !lower.contains("ai-"),
            "{n} reached the bundle"
        );
        assert!(!lower.ends_with(".der") && !lower.ends_with(".pem"), "{n}");
    }
    let text = String::from_utf8_lossy(&all);
    for leak in [
        peer.to_base64url().as_str(),
        "Quillphone",
        "borealis-link-devices",
        "KEYMATERIAL",
    ] {
        assert!(!text.contains(leak), "{leak} reached the bundle");
    }
    assert!(
        !all.windows(index_manifest.len())
            .any(|w| w == index_manifest),
        "the search index manifest reached the bundle"
    );
}

/// Z: only the iOS document inbox is the app's own; a user's file that merely sits in a folder
/// called `Inbox` (mail exports, a Downloads subfolder) is never deleted, whether it is
/// accepted, cancelled or refused.
#[test]
fn a_users_file_in_a_folder_named_inbox_is_never_deleted() {
    let (a, b) = (dev("Mac"), dev("PC"));
    put_character(&a, "Mira", Duration::from_secs(60));
    let files = tempfile::tempdir().unwrap();
    let inbox_dir = files.path().join("Inbox");
    std::fs::create_dir_all(&inbox_dir).unwrap();
    let file = export(&a, &inbox_dir);
    let p = open(&b, &file);
    b.sync.discard_bundle(&p.bundle_id);
    assert!(file.exists(), "kept after Cancel");
    let p = open(&b, &file);
    b.sync.accept_bundle(&p.bundle_id).unwrap();
    assert!(file.exists(), "kept after Accept");
    let junk = inbox_dir.join("junk.borealis");
    std::fs::write(&junk, b"not a zip").unwrap();
    assert!(b.sync.open_bundle(&token(&b, &junk)).is_err());
    assert!(junk.exists(), "kept after a refusal");
}

#[test]
fn the_dtos_match_the_ts_contract() {
    let (a, b) = (dev("Mac"), dev("Phone"));
    put_character(&a, "Mira", Duration::from_secs(60));
    let files = tempfile::tempdir().unwrap();
    let built = a.sync.build_bundle_file(&selection()).unwrap();
    let exported = DeviceSync::save_bundle(&built, &files.path().join("Mira.borealis")).unwrap();
    let preview = open(&b, &files.path().join("Mira.borealis"));
    let shared = borealis_lib::sync_dto::BundleShare {
        file_name: "Mira.borealis".into(),
        characters: 1,
        packs: 0,
        bytes: 10,
        shared: false,
        data_base64: Some("UEs=".into()),
    };
    let contract = contract_support::Contract::load();
    for (name, value) in [
        ("BundleExport", serde_json::to_value(&exported).unwrap()),
        ("BundlePreview", serde_json::to_value(&preview).unwrap()),
        ("BundleShare", serde_json::to_value(&shared).unwrap()),
    ] {
        let errs = contract.def(name, &value);
        assert!(errs.is_empty(), "{name}: {errs:?}\n{value:#}");
    }
}

fn layout_items(built: &borealis_lib::device_sync::OutgoingBundle) -> usize {
    built
        .manifest
        .items
        .iter()
        .filter(|i| i.kind == borealis_bundle::ItemKind::Layout)
        .count()
}

/// #87: a bundle file has no handshake, and an app from before #87 refuses a whole bundle that holds
/// a layout item. So a file carries the user's layouts only when asked, and only from an app with
/// sheet layouts; the file then opens in an app that has them.
#[test]
fn bundle_files_carry_sheet_layouts_only_on_request() {
    let (a, b) = (dev_with("Mac", true), dev_with("Phone", true));
    put_character(&a, "Mira", Duration::from_secs(60));
    let base = borealis_sheet::sheet_layout::builtin_layouts()
        .into_iter()
        .next()
        .expect("a built-in layout");
    a.state.save_layout(&base, true).expect("save layout");

    let plain = a.sync.build_bundle_file(&selection()).unwrap();
    assert_eq!(layout_items(&plain), 0, "no layouts unless asked");
    let declined = a.sync.build_bundle_file_with(&selection(), false).unwrap();
    assert_eq!(layout_items(&declined), 0);
    let asked = a.sync.build_bundle_file_with(&selection(), true).unwrap();
    assert_eq!(layout_items(&asked), 1, "the user's layout when asked");

    let files = tempfile::tempdir().unwrap();
    let dest = files.path().join("Mira.borealis");
    DeviceSync::save_bundle(&asked, &dest).unwrap();
    let preview = open(&b, &dest);
    b.sync.accept_bundle(&preview.bundle_id).unwrap();
    let dir = borealis_lib::sheet_layout_store::layouts_dir(&b.state.paths.data);
    assert_eq!(borealis_lib::sheet_layout_store::list(&dir).len(), 1);

    let off = dev_with("Old", false);
    put_character(&off, "Mira", Duration::from_secs(60));
    off.state.save_layout(&base, true).expect("save layout");
    let without = off.sync.build_bundle_file_with(&selection(), true).unwrap();
    assert_eq!(
        layout_items(&without),
        0,
        "an app without sheet layouts never sends them"
    );
}
