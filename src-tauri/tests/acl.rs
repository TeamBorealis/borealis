//! Command ACL parity: every command registered in `generate_handler!` is in
//! the app manifest (`build.rs` `COMMANDS`) and granted in `capabilities/default.json`, and
//! nothing extra is. A new command that skips any of the three fails here.

mod contract_support;
use std::collections::BTreeSet;
use std::path::PathBuf;

fn manifest_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn build_rs_commands() -> BTreeSet<String> {
    let src = std::fs::read_to_string(manifest_dir().join("build.rs")).expect("build.rs");
    let start = src
        .find("const COMMANDS: &[&str] = &[")
        .expect("COMMANDS const");
    let body = &src[start..];
    let body = &body[body.find('[').unwrap() + 1..];
    let body = &body[body.find('[').unwrap() + 1..body.find("];").expect("end of COMMANDS")];
    body.split(',')
        .map(|s| s.trim().trim_matches('"').to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

fn capability_permissions() -> Vec<String> {
    let text = std::fs::read_to_string(manifest_dir().join("capabilities/default.json"))
        .expect("capabilities/default.json");
    let v: serde_json::Value = serde_json::from_str(&text).expect("capability json");
    v["permissions"]
        .as_array()
        .expect("permissions array")
        .iter()
        .map(|p| p.as_str().expect("string permission").to_string())
        .collect()
}

#[test]
fn handler_and_app_manifest_list_the_same_commands() {
    let handler: BTreeSet<String> = contract_support::rust_commands().into_iter().collect();
    let manifest = build_rs_commands();
    let missing: Vec<_> = handler.difference(&manifest).collect();
    let extra: Vec<_> = manifest.difference(&handler).collect();
    assert!(
        missing.is_empty() && extra.is_empty(),
        "registered but not in build.rs COMMANDS: {missing:?}\nin build.rs COMMANDS but not registered: {extra:?}"
    );
}

#[test]
fn the_capability_grants_exactly_the_app_commands() {
    let perms = capability_permissions();
    let granted: BTreeSet<String> = perms
        .iter()
        .filter_map(|p| p.strip_prefix("allow-"))
        .map(|p| p.replace('-', "_"))
        .collect();
    let manifest = build_rs_commands();
    let missing: Vec<_> = manifest.difference(&granted).collect();
    let extra: Vec<_> = granted.difference(&manifest).collect();
    assert!(
        missing.is_empty() && extra.is_empty(),
        "not granted: {missing:?}\ngranted but unknown: {extra:?}"
    );
}

/// The only core window permissions the custom title bar needs (min / max / close / drag).
const WINDOW_CHROME: [&str; 4] = [
    "core:window:allow-minimize",
    "core:window:allow-toggle-maximize",
    "core:window:allow-close",
    "core:window:allow-start-dragging",
];

#[test]
fn the_webview_gets_no_dialog_fs_or_shell_plugin_access() {
    for p in capability_permissions() {
        assert!(
            p == "core:default" || p.starts_with("allow-") || WINDOW_CHROME.contains(&p.as_str()),
            "unexpected capability permission {p}: native dialogs are opened by the backend"
        );
    }
}

/// Phones open the download page through the opener plugin's Rust API. The plugin must stay a
/// phone-only dependency (desktop spawns the OS opener itself), must not intercept web view links,
/// and the web view must get none of its permissions (checked above: only `allow-*` app commands).
#[test]
fn the_opener_plugin_is_phone_only_and_backend_only() {
    let cargo = std::fs::read_to_string(manifest_dir().join("Cargo.toml")).expect("Cargo.toml");
    let dep_at = cargo
        .find("tauri-plugin-opener")
        .expect("opener dependency");
    let table = cargo[..dep_at].rfind('[').expect("dependency table");
    assert!(
        cargo[table..dep_at].starts_with(
            r#"[target.'cfg(any(target_os = "android", target_os = "ios"))'.dependencies]"#
        ),
        "tauri-plugin-opener must be a phone-only dependency"
    );
    assert_eq!(cargo.matches("tauri-plugin-opener").count(), 1);
    let lib = std::fs::read_to_string(manifest_dir().join("src/lib.rs"))
        .expect("lib.rs")
        .replace("\r\n", "\n");
    assert!(lib.contains(".open_js_links_on_click(false)"));
    assert!(!lib.contains("tauri_plugin_opener::init()"));
    assert!(capability_permissions()
        .iter()
        .all(|p| !p.contains("opener")));
}

/// B4: the QR scanner is a phone-only plugin; only the phone capability grants it, and only the
/// four calls the scan screen makes (no app-settings jump, no vibration).
#[test]
fn the_barcode_scanner_is_phone_only_with_the_least_permissions() {
    let cargo = std::fs::read_to_string(manifest_dir().join("Cargo.toml")).expect("Cargo.toml");
    let dep_at = cargo
        .find("tauri-plugin-barcode-scanner")
        .expect("scanner dependency");
    let table = cargo[..dep_at].rfind('[').expect("dependency table");
    assert!(
        cargo[table..dep_at].starts_with(
            r#"[target.'cfg(any(target_os = "android", target_os = "ios"))'.dependencies]"#
        ),
        "tauri-plugin-barcode-scanner must be a phone-only dependency"
    );
    assert!(capability_permissions()
        .iter()
        .all(|p| !p.contains("barcode")));
    let text = std::fs::read_to_string(manifest_dir().join("capabilities/mobile.json"))
        .expect("capabilities/mobile.json");
    let v: serde_json::Value = serde_json::from_str(&text).expect("capability json");
    assert_eq!(v["platforms"], serde_json::json!(["iOS", "android"]));
    assert_eq!(v["windows"], serde_json::json!(["main"]));
    let scanner: Vec<&str> = v["permissions"]
        .as_array()
        .expect("permissions array")
        .iter()
        .filter_map(|p| p.as_str())
        .filter(|p| p.starts_with("barcode-scanner:"))
        .collect();
    assert_eq!(
        scanner,
        [
            "barcode-scanner:allow-check-permissions",
            "barcode-scanner:allow-request-permissions",
            "barcode-scanner:allow-scan",
            "barcode-scanner:allow-cancel"
        ]
    );
}

/// B-48 O13: the haptics plugin is phone-only; only the phone capability grants it, and only the selection tick and the
/// impact the UI plays (no free-form vibration, no notification patterns). The phone capability holds nothing else.
#[test]
fn the_haptics_plugin_is_phone_only_with_the_least_permissions() {
    let cargo = std::fs::read_to_string(manifest_dir().join("Cargo.toml")).expect("Cargo.toml");
    let dep_at = cargo
        .find("tauri-plugin-haptics")
        .expect("haptics dependency");
    let table = cargo[..dep_at].rfind('[').expect("dependency table");
    assert!(
        cargo[table..dep_at].starts_with(
            r#"[target.'cfg(any(target_os = "android", target_os = "ios"))'.dependencies]"#
        ),
        "tauri-plugin-haptics must be a phone-only dependency"
    );
    assert!(capability_permissions()
        .iter()
        .all(|p| !p.contains("haptics:")));
    let text = std::fs::read_to_string(manifest_dir().join("capabilities/mobile.json"))
        .expect("capabilities/mobile.json");
    let v: serde_json::Value = serde_json::from_str(&text).expect("capability json");
    let perms: Vec<&str> = v["permissions"]
        .as_array()
        .expect("permissions array")
        .iter()
        .filter_map(|p| p.as_str())
        .collect();
    let haptics: Vec<&str> = perms
        .iter()
        .copied()
        .filter(|p| p.starts_with("haptics:"))
        .collect();
    assert_eq!(
        haptics,
        [
            "haptics:allow-selection-feedback",
            "haptics:allow-impact-feedback"
        ]
    );
    assert!(perms
        .iter()
        .all(|p| p.starts_with("barcode-scanner:") || p.starts_with("haptics:")));
    let lib = std::fs::read_to_string(manifest_dir().join("src/lib.rs"))
        .expect("lib.rs")
        .replace("\r\n", "\n");
    let init = lib
        .find("tauri_plugin_haptics::init()")
        .expect("haptics plugin registered");
    assert!(lib[..init].trim_end().ends_with(
        r#"#[cfg(any(target_os = "android", target_os = "ios"))]
    let builder = builder.plugin("#
    ));
}

/// In-app updates (#25, UP2): the updater plugin is a desktop-only dependency, registered only by the backend
/// (`self_update_plugin::register`, behind `cfg(self_update)`), and no capability grants the web view any of its
/// permissions: only the `install_app_update` command drives it.
#[test]
fn the_updater_plugin_is_desktop_only_and_backend_only() {
    let cargo = std::fs::read_to_string(manifest_dir().join("Cargo.toml")).expect("Cargo.toml");
    let dep_at = cargo
        .find("tauri-plugin-updater =")
        .expect("updater dependency");
    // The table header is the last line starting with `[` (its entries hold `features = [...]` arrays).
    let table = cargo[..dep_at].rfind("\n[").expect("dependency table") + 1;
    assert!(
        cargo[table..dep_at].starts_with(
            r#"[target.'cfg(not(any(target_os = "android", target_os = "ios")))'.dependencies]"#
        ),
        "tauri-plugin-updater must be a desktop-only dependency"
    );
    let lib = std::fs::read_to_string(manifest_dir().join("src/lib.rs"))
        .expect("lib.rs")
        .replace("\r\n", "\n");
    assert!(
        !lib.contains("tauri_plugin_updater"),
        "the updater is registered in self_update_plugin.rs only"
    );
    let register = lib
        .find("self_update_plugin::register(app.handle());")
        .expect("updater registration");
    assert!(lib[..register].trim_end().ends_with("#[cfg(self_update)]"));
    for file in [
        "capabilities/default.json",
        "capabilities/mobile.json",
        "capabilities/splash.json",
    ] {
        let text = std::fs::read_to_string(manifest_dir().join(file)).expect(file);
        assert!(
            !text.contains("updater:"),
            "{file} grants an updater permission"
        );
    }
    assert!(capability_permissions().contains(&"allow-install-app-update".to_string()));
}

/// Desktop: the main window reopens where it was last closed. The window-state plugin is a desktop-only dependency,
/// registered on desktop only, driven from Rust (the web view gets none of its permissions), and the main window starts
/// centred for a first launch or a missing saved screen (`window_place`).
#[test]
fn the_window_state_plugin_is_desktop_only_and_backend_only() {
    let cargo = std::fs::read_to_string(manifest_dir().join("Cargo.toml")).expect("Cargo.toml");
    let dep_at = cargo
        .find("tauri-plugin-window-state")
        .expect("window-state dependency");
    let table = cargo[..dep_at].rfind("\n[").expect("dependency table");
    assert!(
        cargo[table + 1..dep_at].starts_with(
            r#"[target.'cfg(not(any(target_os = "android", target_os = "ios")))'.dependencies]"#
        ),
        "tauri-plugin-window-state must be a desktop-only dependency"
    );
    let lib = std::fs::read_to_string(manifest_dir().join("src/lib.rs"))
        .expect("lib.rs")
        .replace("\r\n", "\n");
    let at = lib
        .find("builder.plugin(window_place::plugin())")
        .expect("window-state plugin registered");
    assert!(lib[..at]
        .trim_end()
        .ends_with("#[cfg(desktop)]\n    let builder ="));
    for file in ["capabilities/default.json", "capabilities/mobile.json"] {
        let text = std::fs::read_to_string(manifest_dir().join(file)).expect(file);
        assert!(!text.contains("window-state"), "{file} grants window-state");
    }
    for file in ["tauri.conf.json", "tauri.macos.conf.json"] {
        let text = std::fs::read_to_string(manifest_dir().join(file)).expect(file);
        let v: serde_json::Value = serde_json::from_str(&text).expect("config json");
        let main = &v["app"]["windows"][0];
        assert_eq!(main["label"], "main", "{file}");
        assert_eq!(
            main["center"], true,
            "{file}: the main window starts centred"
        );
        assert_eq!(
            main["visible"], false,
            "{file}: startup reveals the main window"
        );
    }
}

/// #87: the composed sheet embeds its fonts as `data:` URLs (its own meta CSP allows `font-src data:`). The preview and
/// editor iframes are `srcdoc` documents, which inherit the app's CSP as well, so the app policy must allow them too.
#[test]
fn the_app_csp_lets_the_sheet_preview_load_its_embedded_fonts() {
    let text =
        std::fs::read_to_string(manifest_dir().join("tauri.conf.json")).expect("tauri.conf.json");
    let v: serde_json::Value = serde_json::from_str(&text).expect("config json");
    let csp = v["app"]["security"]["csp"].as_str().expect("a csp string");
    let font = csp
        .split(';')
        .map(str::trim)
        .find(|d| d.starts_with("font-src"))
        .expect("a font-src directive");
    let sources: Vec<&str> = font.split_whitespace().skip(1).collect();
    assert!(sources.contains(&"data:"), "{font}");
    assert!(sources.contains(&"'self'"), "{font}");
}
