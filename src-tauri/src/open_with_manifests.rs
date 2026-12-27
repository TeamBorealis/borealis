//! B-24: the phone projects offer Borealis for the files it opens. The iOS Info.plist is rewritten
//! from the iOS config's file associations on every `tauri ios build` (and committed); the Android
//! manifest's own filters are hand-written beside the generated block. These checks keep both from
//! drifting.

const INFO_PLIST: &str = include_str!("../gen/apple/borealis_iOS/Info.plist");
const ANDROID_MANIFEST: &str = include_str!("../gen/android/app/src/main/AndroidManifest.xml");
const CONFIG: &str = include_str!("../tauri.conf.json");
const IOS_CONFIG: &str = include_str!("../tauri.ios.conf.json");
const WINDOWS_CONFIG: &str = include_str!("../tauri.windows.conf.json");
const LINUX_MIME: &str = include_str!("../linux/borealis-mime.xml");
const PROJECT_YML: &str = include_str!("../gen/apple/project.yml");

fn associations(config: &str) -> Vec<serde_json::Value> {
    let v: serde_json::Value = serde_json::from_str(config).expect("config parses");
    v["bundle"]["fileAssociations"]
        .as_array()
        .expect("file associations")
        .clone()
}

/// The `<dict>` bodies of the `CFBundleDocumentTypes` array.
fn document_types() -> Vec<&'static str> {
    let start = INFO_PLIST
        .find("<key>CFBundleDocumentTypes</key>")
        .expect("Info.plist declares document types");
    let rest = &INFO_PLIST[start..];
    let array_start = rest.find("<array>").expect("document types array");

    let mut cursor = array_start;
    let mut depth = 0usize;

    let end = loop {
        let next_open = rest[cursor..].find("<array>").map(|i| cursor + i);
        let next_close = rest[cursor..].find("</array>").map(|i| cursor + i);

        match (next_open, next_close) {
            (Some(open), Some(close)) if open < close => {
                depth += 1;
                cursor = open + "<array>".len();
            }
            (_, Some(close)) => {
                depth -= 1;
                if depth == 0 {
                    break close;
                }
                cursor = close + "</array>".len();
            }
            _ => panic!("end of the document types"),
        }
    };

    let array = &rest[array_start..end];
    array
        .split("<dict>")
        .skip(1)
        .map(|d| d.split("</dict>").next().unwrap_or_default())
        .collect()
}
fn document_type_for(ext: &str) -> &'static str {
    let tag = format!("<string>{ext}</string>");
    document_types()
        .into_iter()
        .find(|d| {
            d.split("<key>LSItemContentTypes</key>")
                .next()
                .unwrap_or_default()
                .contains(&tag)
        })
        .unwrap_or_else(|| panic!("no iOS document type for .{ext}"))
}

#[test]
fn ios_config_names_a_content_type_for_every_association() {
    // The iOS config replaces the whole list (JSON merge), so it must carry every association, unchanged
    // but for `contentTypes` (kept out of tauri.conf.json: on macOS LSItemContentTypes would hide the
    // extensions, and macOS declares no Borealis UTI).
    let base = associations(CONFIG);
    let ios = associations(IOS_CONFIG);
    assert_eq!(base.len(), ios.len());
    for (b, i) in base.iter().zip(&ios) {
        let mut stripped = i.clone();
        let types = stripped
            .as_object_mut()
            .and_then(|o| o.remove("contentTypes"))
            .and_then(|t| t.as_array().cloned())
            .unwrap_or_default();
        assert!(!types.is_empty(), "{} has content types", b["ext"]);
        assert_eq!(&stripped, b, "the iOS association matches tauri.conf.json");
    }
    assert!(base.iter().all(|a| a.get("contentTypes").is_none()));
}

#[test]
fn ios_document_types_name_their_content_types() {
    // iOS matches document types by UTI only (CFBundleTypeExtensions is ignored), so a type without
    // LSItemContentTypes never offers Borealis in Files > Share (seen for .dnd5e on the simulator).
    for (ext, uti) in [
        ("dnd5e", "app.borealis.dnd5e"),
        ("borealis", "app.borealis.bundle"),
        ("index", "app.borealis.index"),
        ("xml", "public.xml"),
        ("zip", "public.zip-archive"),
        ("json", "public.json"),
    ] {
        let dict = document_type_for(ext);
        let types = dict
            .split("<key>LSItemContentTypes</key>")
            .nth(1)
            .unwrap_or_else(|| panic!(".{ext} has no LSItemContentTypes"));
        assert!(
            types.contains(&format!("<string>{uti}</string>")),
            ".{ext} should name {uti}"
        );
    }
}

#[test]
fn ios_declares_the_borealis_utis() {
    let imported = INFO_PLIST
        .split("<key>UTImportedTypeDeclarations</key>")
        .nth(1)
        .expect("imported type declarations");
    for uti in [
        "app.borealis.dnd5e",
        "app.borealis.index",
        "app.borealis.bundle",
    ] {
        assert!(
            imported.contains(&format!("<string>{uti}</string>")),
            "{uti} is declared"
        );
    }
}

#[test]
fn android_offers_borealis_for_downloads_provider_files() {
    // The Downloads provider names a file by an opaque id, so only a MIME-type filter can match a
    // .dnd5e or .index opened from there (it arrives as application/octet-stream).
    let filter = ANDROID_MANIFEST
        .split("<intent-filter>")
        .skip(1)
        .map(|f| f.split("</intent-filter>").next().unwrap_or_default())
        .find(|f| {
            f.contains("android.intent.action.VIEW")
                && f.contains(r#"android:mimeType="application/octet-stream""#)
                && !f.contains("android:pathPattern")
        })
        .expect("a VIEW filter for application/octet-stream without a path pattern");
    assert!(filter.contains(r#"android:scheme="content""#));
    assert!(filter.contains("android.intent.category.DEFAULT"));
}

fn association<'a>(list: &'a [serde_json::Value], ext: &str) -> &'a serde_json::Value {
    list.iter()
        .find(|a| {
            a["ext"]
                .as_array()
                .is_some_and(|e| e.iter().any(|x| x == ext))
        })
        .unwrap_or_else(|| panic!("no association for .{ext}"))
}

#[test]
fn every_desktop_config_registers_the_bundle_file_type() {
    // macOS and Linux read the base config (Linux also the shared-mime-info file below); Windows has
    // its own list, which replaces the base one.
    for (label, config) in [("base", CONFIG), ("windows", WINDOWS_CONFIG)] {
        let list = associations(config);
        let a = association(&list, "borealis");
        assert_eq!(a["mimeType"], "application/x-borealis-bundle", "{label}");
        assert_eq!(a["role"], "Editor", "{label}");
        assert!(a.get("contentTypes").is_none(), "{label}");
    }
    let names: Vec<_> = associations(WINDOWS_CONFIG)
        .iter()
        .map(|a| a["name"].as_str().unwrap_or_default().to_string())
        .collect();
    let unique: std::collections::BTreeSet<_> = names.iter().collect();
    assert_eq!(unique.len(), names.len(), "Windows ProgIDs are distinct");
    assert!(LINUX_MIME.contains(r#"<mime-type type="application/x-borealis-bundle">"#));
    assert!(LINUX_MIME.contains(r#"<glob pattern="*.borealis"/>"#));
}

#[test]
fn the_ios_project_spec_declares_the_bundle_type_too() {
    // The project spec regenerates Info.plist, so both must carry it.
    assert!(PROJECT_YML.contains("app.borealis.bundle"));
    assert!(PROJECT_YML.contains("public.filename-extension: [borealis]"));
}

#[test]
fn android_matches_borealis_bundles_by_name_and_by_mime_type() {
    let filters: Vec<&str> = ANDROID_MANIFEST
        .split("<intent-filter>")
        .skip(1)
        .map(|f| f.split("</intent-filter>").next().unwrap_or_default())
        .collect();
    let has_pattern = |f: &&str| f.contains(r#"android:pathPattern=".*\\.borealis""#);
    // The hand-written VIEW filter (content and file URIs with a readable name).
    assert!(
        filters
            .iter()
            .any(|f| has_pattern(f) && f.contains(r#"android:scheme="content""#)),
        "a VIEW filter with the .borealis path pattern"
    );
    // The generated block: VIEW and SEND with the bundle MIME type.
    let generated = filters
        .iter()
        .find(|f| f.contains(r#"android:mimeType="application/x-borealis-bundle""#))
        .expect("a filter for the bundle MIME type");
    assert!(has_pattern(generated));
    assert!(generated.contains("android.intent.action.SEND"));
    assert!(generated.contains("android.intent.action.VIEW"));
    // Downloads URIs carry no extension: the octet-stream filter (tested above) is what opens them.
}

const MAIN_ACTIVITY: &str =
    include_str!("../gen/android/app/src/main/java/app/borealis/MainActivity.kt");
const OPENED_URI_RULES: &str =
    include_str!("../gen/android/app/src/main/java/app/borealis/OpenedUriRules.kt");

/// Z: Android reads an opened file only through `OpenedUriRules`: `content:` URIs of other apps
/// (never `file:` or Borealis's own providers), streamed with the bundle reader's per-file cap,
/// never `readBytes()` of an unbounded stream. The rules themselves are unit-tested in Kotlin
/// (`app/src/test/.../OpenedUriRulesTest.kt`).
#[test]
fn android_reads_opened_files_only_through_the_capped_rules() {
    assert!(MAIN_ACTIVITY.contains("OpenedUriRules.refusal(uri.scheme, uri.authority, own)"));
    assert!(MAIN_ACTIVITY.contains("OpenedUriRules.readCapped(it)"));
    assert!(!MAIN_ACTIVITY.contains("readBytes()"), "no unbounded read");
    let cap = borealis_bundle::Limits::default().max_file_bytes;
    assert_eq!(cap, 64 * 1024 * 1024);
    assert!(OPENED_URI_RULES.contains("const val MAX_OPEN_BYTES: Int = 64 * 1024 * 1024"));
    assert!(OPENED_URI_RULES.contains(r#"scheme.equals("content", ignoreCase = true)"#));
}

const FILE_PATHS: &str = include_str!("../gen/android/app/src/main/res/xml/file_paths.xml");
const SHARE_PLUGIN: &str =
    include_str!("../gen/android/app/src/main/java/app/borealis/SharePlugin.kt");

/// Z: the FileProvider gives content URIs only to `cache/share/`, the folder SharePlugin copies
/// shared logs and bundles into; never the whole cache, the app's files or external storage.
#[test]
fn the_file_provider_serves_only_the_share_folder() {
    let paths: Vec<&str> = FILE_PATHS
        .split('<')
        .skip(1)
        .filter(|t| t.ends_with("/>\n") || t.trim_end().ends_with("/>"))
        .collect();
    assert_eq!(paths.len(), 1, "{paths:?}");
    let only = paths[0];
    assert!(only.starts_with("cache-path "), "{only}");
    assert!(only.contains(r#"path="share/""#), "{only}");
    for broad in [
        "external-path",
        "files-path",
        "root-path",
        "external-files-path",
        "external-cache-path",
        r#"path=".""#,
    ] {
        assert!(!FILE_PATHS.contains(broad), "{broad}");
    }
    assert!(SHARE_PLUGIN.contains(r#"private const val SHARE_DIR = "share""#));
    assert!(
        ANDROID_MANIFEST.contains(r#"android:exported="false""#)
            && ANDROID_MANIFEST.contains(r#"android:grantUriPermissions="true""#),
        "the provider stays private; access only through per-share grants"
    );
}

/// H5wn8: Borealis is left out of its own share sheet (it refuses its own provider's files), and a file it does not
/// read is reported to the UI with a message, never dropped silently.
#[test]
fn android_leaves_itself_out_of_its_share_sheet_and_reports_refusals() {
    assert_eq!(SHARE_PLUGIN.matches("Intent.createChooser(").count(), 1);
    assert_eq!(SHARE_PLUGIN.matches("chooser(send, args.title)").count(), 2);
    assert!(SHARE_PLUGIN.contains(
        "putExtra(Intent.EXTRA_EXCLUDE_COMPONENTS, arrayOf(ComponentName(activity, MainActivity::class.java)))"
    ));
    assert!(MAIN_ACTIVITY.contains("OpenedFiles.refuse(name, OpenedUriRules.message(name, why))"));
    assert!(
        !MAIN_ACTIVITY.contains("?: continue") && !MAIN_ACTIVITY.contains("isEmpty()) continue"),
        "no silent skip"
    );
    assert!(MAIN_ACTIVITY.contains(r#"put("refused", message)"#));
}

/// #87 (spec §12, U13): sheet layout files (`<name>.sheet-layout.json`) open with Borealis. macOS, iOS and Android
/// match the last extension only, so Borealis is an Alternate viewer of `.json` there (the UI routes a file by its full
/// name: a layout to the layout import, other JSON to the character or homebrew import). Linux has its own glob for the
/// full name. Windows registers nothing: NSIS `APP_ASSOCIATE` would take over the system's `.json` handler.
#[test]
fn sheet_layout_files_open_with_borealis() {
    let base = associations(CONFIG);
    let a = association(&base, "json");
    assert_eq!(a["role"], "Viewer");
    assert_eq!(a["rank"], "Alternate");
    assert_eq!(a["mimeType"], "application/x-borealis-sheet-layout");
    assert!(
        !associations(WINDOWS_CONFIG).iter().any(|w| w["ext"]
            .as_array()
            .is_some_and(|e| e.iter().any(|x| x == "json"))),
        "Windows must not take over .json"
    );
    assert!(LINUX_MIME.contains(r#"<mime-type type="application/x-borealis-sheet-layout">"#));
    assert!(LINUX_MIME.contains(r#"<glob pattern="*.sheet-layout.json""#));
    assert!(LINUX_MIME.contains(r#"<sub-class-of type="application/json"/>"#));
    assert!(document_type_for("json").contains("<string>Alternate</string>"));
    assert!(PROJECT_YML.contains("public.json"));
    let filters: Vec<&str> = ANDROID_MANIFEST
        .split("<intent-filter>")
        .skip(1)
        .map(|f| f.split("</intent-filter>").next().unwrap_or_default())
        .collect();
    assert!(
        filters.iter().any(
            |f| f.contains(r#"android:pathPattern=".*\\.sheet-layout\\.json""#)
                && f.contains(r#"android:scheme="content""#)
                && f.contains("android.intent.action.VIEW")
        ),
        "a VIEW filter for named .sheet-layout.json files"
    );
    assert!(
        filters
            .iter()
            .any(|f| f.contains("android.intent.action.SEND")
                && f.contains(r#"android:mimeType="application/json""#)),
        "a layout file shared to Borealis"
    );
}

/// iOS cold starts (board: "a file opened with Borealis while the app is not running is dropped"): tao 0.37 reads
/// only warm-open URLs, so `ios_launch_urls` wraps its scene connection. tao 0.38 reads the launch URLs itself; with
/// both, every file that starts the app would be imported twice. Remove `ios_launch_urls.rs` when this fails.
#[test]
fn the_ios_launch_url_workaround_goes_when_tao_reads_launch_urls() {
    let lock = include_str!("../../Cargo.lock");
    let tao = lock
        .split("[[package]]")
        .find(|p| p.lines().any(|line| line.trim() == "name = \"tao\""))
        .expect("tao is in Cargo.lock");
    assert!(
        tao.contains("\nversion = \"0.37."),
        "tao moved past 0.37: it queues iOS launch URLs itself, delete src/ios_launch_urls.rs and its install() call"
    );
}

/// The queue the UI drains: `file://` URLs are parked with their bytes, other schemes are not files.
#[test]
fn opened_file_urls_are_parked_for_the_ui() {
    // Arrange: a layout file iOS copied into the app's Inbox, and a link that is not a file.
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("Compact (one page).sheet-layout.json");
    std::fs::write(&path, br#"{"format":"borealis-sheet-layout"}"#).expect("write");
    let file = tauri::Url::from_file_path(&path).expect("file URL");
    let link: tauri::Url = "https://borealisbuilder.com/x.json".parse().expect("URL");

    // Act
    crate::content_preview::push_opened_urls(&[link, file]);
    let taken = crate::content_preview::take_opened_files();

    // Assert
    let mine: Vec<_> = taken
        .iter()
        .filter(|f| f.file_name == "Compact (one page).sheet-layout.json")
        .collect();
    assert_eq!(mine.len(), 1, "{taken:?}");
    use base64::Engine as _;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(&mine[0].content_base64)
        .expect("base64");
    assert_eq!(bytes, br#"{"format":"borealis-sheet-layout"}"#);
    assert!(mine[0].refused.is_none());
}
