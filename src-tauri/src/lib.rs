//! Borealis Tauri shell: application state, services and the IPC command surface.
//!
//! Layout: `state` (content hub, sessions), `session`/`library`/`builder`/`app_api` (services as
//! `impl AppState`), `snapshot_map`/`extras`/`elements` (engine -> contract DTO mapping), `dto`/`dto_ext`
//! (contract types), `magic`/`equipment`/`sheet_api`/`compendium` (play services), `error` (typed `{code, message}` errors) and `commands` (Tauri wrappers).

pub mod added_picks;
#[cfg(ai_cli)]
pub mod ai_dto;
#[cfg(ai_cli)]
pub mod ai_host;
#[cfg(ai_cli)]
pub mod ai_jobs;
pub mod ai_override;
// S5 acceptance digest: debug builds only (never in a release binary).
#[cfg(debug_assertions)]
pub mod acceptance_digest;
#[cfg(ai_cli)]
pub mod ai_profile;
#[cfg(ai_cli)]
pub mod ai_service;
#[cfg(ai_cli)]
pub mod ai_setup;
pub mod app_api;
pub mod app_logs;
pub mod app_update;
pub mod app_update_debug;
pub mod attack_rows;
pub mod book_editions;
pub mod builder;
pub mod bundled_content;
pub mod caster_ids;
pub mod commands;
#[cfg(debug_assertions)]
pub mod commands_acceptance;
pub mod commands_added;
#[cfg(ai_cli)]
pub mod commands_ai;
#[cfg(ai_cli)]
pub mod commands_ai_setup;
pub mod commands_app_update;
pub mod commands_content;
pub mod commands_gear;
pub mod commands_homebrew;
pub mod commands_hp;
#[cfg(ai_cli)]
pub mod commands_import;
pub mod commands_pick;
pub mod commands_play;
#[cfg(ai_cli)]
pub mod commands_report;
pub mod commands_semantic;
pub mod commands_settings;
pub mod commands_sheet_layout;
#[cfg(feature = "device-link")]
pub mod commands_sync;
pub mod commands_system;
pub mod commands_tracker;
pub mod commands_vault;
pub mod companion;
pub mod companion_api;
pub mod companion_block;
pub mod companion_list;
pub mod companion_stat_lines;
pub mod compendium;
mod compendium_class;
mod compendium_monster;
mod element_grants;
mod element_links;
mod grant_requirements;
// The only module allowed `unsafe` (Windows console FFI); see src-tauri/Cargo.toml [lints].
pub mod base_items;
#[allow(unsafe_code)]
pub mod console_attach;
pub mod content_auto;
pub mod content_cache;
pub mod content_dto;
pub mod content_fetch_retry;
pub mod content_fetch_text;
pub mod content_fetch_tls;
pub mod content_fivetools_fetch;
pub mod content_fivetools_files;
pub mod content_fivetools_remote;
pub mod content_fivetools_url;
pub mod content_fivetools_zip;
pub mod content_import;
pub mod content_index;
pub mod content_index_aurora;
pub mod content_index_sources;
pub(crate) mod content_overrides;
pub mod content_packs;
pub mod content_prefs;
pub mod content_preview;
pub mod content_report;
pub mod data_dirs;
pub mod derive_cache;
#[cfg(feature = "device-link")]
pub mod device_sync;
pub mod dialog_folder;
pub mod distribution;
#[cfg(ai_cli)]
pub mod drive;
pub mod dto;
pub mod dto_ext;
pub mod elements;
pub mod equipment;
pub mod error;
pub mod extras;
pub mod folder_access;
// iOS: files that start the app reach the open-with queue (one scene delegate method wrapped, see the module).
#[cfg(target_os = "ios")]
#[allow(unsafe_code)]
mod ios_launch_urls;
// Mac App Store build only: NSURL security-scoped bookmarks (two Foundation calls objc2 marks unsafe).
#[cfg(target_os = "ios")]
#[allow(unsafe_code)]
mod folder_access_ios;
#[cfg(all(target_os = "macos", feature = "mas"))]
#[allow(unsafe_code)]
mod folder_access_mac;
pub mod gear_facts;
pub mod gear_info;
pub mod homebrew_api;
pub mod homebrew_check_gate;
pub mod homebrew_checks;
pub mod homebrew_creator;
pub mod homebrew_draft_api;
pub mod homebrew_drafts;
pub mod homebrew_dto;
pub mod homebrew_expert;
pub mod homebrew_files;
pub mod homebrew_kept_lists;
pub mod homebrew_overrides;
pub mod homebrew_packs;
pub mod homebrew_refs;
pub mod homebrew_transfer;
pub mod homebrew_trial;
mod homebrew_trial_build;
mod homebrew_trial_place;
mod homebrew_trial_view;
pub mod homebrew_undo;
pub mod hp_api;
pub mod ids;
#[cfg(ai_cli)]
pub mod import_bug_report;
pub mod import_check;
#[cfg(ai_cli)]
pub mod import_drafts;
#[cfg(ai_cli)]
pub mod import_dto;
#[cfg(ai_cli)]
pub mod import_notes;
#[cfg(ai_cli)]
pub mod import_review;
#[cfg(ai_cli)]
pub mod import_service;
#[cfg(ai_cli)]
pub mod import_sources;
pub mod item_categories;
pub mod levels_api;
pub mod library;
pub mod links;
pub mod load_timing;
pub mod magic;
pub mod manage;
pub mod mcp_mode;
pub mod native_share;
pub mod no_backup;
pub mod origin_details;
pub mod picked_files;
pub mod picked_paths;
pub mod play_api;
pub mod play_dto;
pub mod play_rolls;
pub mod portrait_library;
pub mod renamed_ids;
pub mod sanitize;
pub mod search_api;
pub mod search_service;
pub mod secondary_content;
pub mod self_update;
#[cfg(self_update)]
pub mod self_update_plugin;
pub mod semantic_api;
#[cfg(all(desktop, feature = "llama"))]
pub mod semantic_backend;
pub mod semantic_device;
pub mod semantic_service;
pub mod session;
pub mod settings;
pub mod settings_dto;
pub mod sheet_api;
pub mod sheet_compose;
pub mod sheet_design_api;
pub mod sheet_layout_api;
pub mod sheet_layout_state;
pub mod sheet_layout_store;
pub mod sheet_print;
pub mod sheet_save;
pub mod snapshot_map;
pub mod start_over;
pub mod startup;
pub mod startup_boot;
pub mod state;
pub mod sync_dto;
pub mod tracker_api;
pub mod vault;
#[cfg(target_os = "android")]
pub mod vault_android;
pub mod vector_service;
pub mod vector_status;
pub mod version_rows;
pub mod webview_args;
#[cfg(desktop)]
pub mod window_place;
pub mod zip_read;

use state::{AppState, LoadStep};
use std::path::PathBuf;
use tauri::{AppHandle, Manager};

/// Resolve where the bundled content lives (bundled resources, or the source tree in dev builds).
///
/// Android resources are APK assets, not files: the packs are extracted into the app data folder
/// (re-extracted when the app version or the bundled bytes change). A failure is logged and
/// returned as the diagnostic; the caller then runs with an empty content store.
#[cfg(target_os = "android")]
fn content_root(app: &AppHandle) -> (PathBuf, Option<String>) {
    let target = match app.path().app_data_dir() {
        Ok(d) => d.join("bundled-content"),
        Err(e) => return (PathBuf::new(), Some(format!("no app data folder: {e}"))),
    };
    // Element packs plus the rules-text packs that only search reads.
    let packs: Vec<&str> = state::BUNDLED_PACKS
        .iter()
        .chain(search_service::RULES_TEXT_PACKS.iter())
        .copied()
        .collect();
    let outcome = bundled_content::sync(
        &bundled_content::ApkAssets,
        "content",
        &packs,
        &target,
        env!("CARGO_PKG_VERSION"),
    );
    match outcome {
        Ok(o) => {
            tracing::info!("bundled content: {o:?}");
            (target, None)
        }
        Err(e) => {
            tracing::error!("bundled content could not be extracted: {e}");
            (
                target,
                Some(format!("Bundled content could not be extracted: {e}")),
            )
        }
    }
}

/// Resolve where the bundled content lives (bundled resources, or the source tree in dev builds).
#[cfg(not(target_os = "android"))]
fn content_root(app: &AppHandle) -> (PathBuf, Option<String>) {
    let bundled = app
        .path()
        .resource_dir()
        .map(|d| d.join("content"))
        .unwrap_or_default();
    if bundled.join("core").join("pack.json").is_file() {
        return (bundled, None);
    }
    #[cfg(debug_assertions)]
    {
        let dev = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../content");
        if dev.join("core").join("pack.json").is_file() {
            return (dev, None);
        }
    }
    (bundled, None)
}

/// Build the app state; if bundled content cannot be loaded, log it and start with an empty store
/// carrying the diagnostic (surfaced as a warning) instead of aborting the launch.
fn build_state(
    paths: state::AppPaths,
    extract_error: Option<String>,
    on_step: &mut dyn FnMut(LoadStep),
) -> Result<AppState, String> {
    match AppState::new_with_progress(paths.clone(), on_step) {
        Ok(state) => Ok(state),
        Err(e) => {
            let reason = extract_error.unwrap_or(e.message);
            tracing::error!("starting without content: {reason}");
            AppState::new_degraded(paths, &reason).map_err(|e| e.message)
        }
    }
}

/// Resolve the bundled AI profile assets (resources, or the crate's copy in dev builds).
#[cfg(ai_cli)]
fn profile_assets(app: &AppHandle) -> PathBuf {
    let bundled = app
        .path()
        .resource_dir()
        .map(|d| d.join("ai-profile"))
        .unwrap_or_default();
    if bundled.join("claude").is_dir() {
        return bundled;
    }
    if cfg!(debug_assertions) {
        return borealis_ai::profile::default_assets_dir();
    }
    bundled
}

/// Desktop startup: install/verify/repair the Borealis AI profile and enable it for all sessions.
#[cfg(ai_cli)]
fn setup_ai_profile(app: &AppHandle, state: &AppState, ai: &ai_service::AiService) {
    let (Ok(dir), Ok(exe)) = (
        app.path().app_data_dir().map(|d| d.join("ai-profile")),
        std::env::current_exe(),
    ) else {
        return;
    };
    let outcome = ai_profile::ensure_profile(&profile_assets(app), &dir, env!("CARGO_PKG_VERSION"))
        .map_err(|e| e.to_string());
    match &outcome {
        Ok(ai_profile::ProfileOutcome::Repaired(files)) => {
            tracing::warn!("AI profile was modified and has been restored: {files:?}");
        }
        Ok(o) => tracing::info!("AI profile: {o:?}"),
        Err(e) => tracing::error!("AI profile unavailable: {e}"),
    }
    ai.setup.set_profile_outcome(&outcome);
    if outcome.is_ok() {
        ai.set_profile(ai_profile::ProfileBase {
            dir,
            exe,
            content_dirs: vec![state.paths.content_root.clone(), state.paths.library()],
        });
    }
}

/// Build and run the Tauri application.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // x86_64 Windows / Linux (B-49): llama.cpp's CPU backend modules are in the install folder.
    #[cfg(all(desktop, feature = "llama"))]
    semantic_backend::install();
    // Windows and Linux "Open with" / double-click pass the file as an argument (Linux desktop entry
    // `Exec=borealis %F`); macOS and iOS use RunEvent::Opened; Android's activity parks the file in
    // Kotlin (`native_share::take_opened_files`). The UI drains the queue on mount and when nudged;
    // non-content arguments are ignored by `push_opened_file`.
    #[cfg(any(windows, target_os = "linux"))]
    for arg in std::env::args_os().skip(1) {
        content_preview::push_opened_file(std::path::Path::new(&arg));
    }
    let builder = tauri::Builder::default();
    // Opt-in import bug reports: previews wait here until the user presses Send.
    #[cfg(ai_cli)]
    let builder = builder.manage(std::sync::Arc::new(
        import_bug_report::ReportOutbox::default(),
    ));
    // Phones: `open_download_page` and `open_link` hand a fixed page to the system browser
    // through the opener plugin's Rust API. No capability grants the web view an opener
    // permission, and link interception is off.
    #[cfg(any(target_os = "android", target_os = "ios"))]
    let builder = builder.plugin(
        tauri_plugin_opener::Builder::new()
            .open_js_links_on_click(false)
            .build(),
    );
    // Phones: QR scanner for Send to device / Receive from device (windowed mode under our own scan screen).
    #[cfg(any(target_os = "android", target_os = "ios"))]
    let builder = builder.plugin(tauri_plugin_barcode_scanner::init());
    // Phones (B-48 O13): light haptics on choose, level up, rest and delete. The web view may call only the selection and
    // impact feedback commands (capabilities/mobile.json) and asks `haptics_enabled` first.
    #[cfg(any(target_os = "android", target_os = "ios"))]
    let builder = builder.plugin(tauri_plugin_haptics::init());
    // Android: the in-app Kotlin plugin behind "Share logs" and opened files (see `native_share`).
    #[cfg(target_os = "android")]
    let builder = builder.plugin(native_share::init());
    // Android (B-221): the in-app Kotlin plugin behind the Obsidian vault's document tree (see `vault_android`).
    #[cfg(target_os = "android")]
    let builder = builder.plugin(vault_android::init());
    // Desktop: the main window reopens where it was last closed (`window_place`).
    #[cfg(desktop)]
    let builder = builder.plugin(window_place::plugin());
    let app = builder
        .plugin(tauri_plugin_dialog::init())
        // Semantic search device facts: tier RAM, battery / thermal / background state (S3.1).
        .plugin(semantic_device::init())
        .on_window_event(|window, event| {
            startup_boot::on_window_event(window, event);
            semantic_device::on_window_event(window, event);
            commands_vault::on_window_event(window, event);
            #[cfg(desktop)]
            picked_files::on_window_event(window, event);
        })
        .setup(|app| {
            // In-app updates (#25, UP2): the updater is registered only for a direct install that can replace itself.
            #[cfg(self_update)]
            self_update_plugin::register(app.handle());
            // Before the splash opens: the hidden main window takes its saved place.
            #[cfg(desktop)]
            window_place::restore_main(app.handle());
            Ok(startup_boot::install(app)?)
        })
        // AI commands carry `#[cfg(ai_cli)]` on their own line: phones and the Mac App Store build have no AI
        // integration (build.rs). The contract test reads this list as text and skips attribute lines, so it
        // still sees every command.
        .invoke_handler(tauri::generate_handler![
            commands::app_version,
            commands::get_settings,
            commands::save_settings,
            commands::list_characters,
            commands::create_character,
            commands::load_character,
            commands::get_snapshot,
            commands::save_character,
            commands::save_character_as,
            commands::close_character,
            commands::delete_character,
            commands::duplicate_character,
            commands::update_character_meta,
            commands::set_portrait,
            commands::import_character,
            commands::recheck_missing_content,
            commands::export_character,
            commands::get_slot_options,
            commands::apply_selection,
            commands::clear_selection,
            commands::switch_version,
            commands::set_xp,
            commands::level_up,
            commands::level_down,
            commands::add_multiclass,
            commands::split_multiclass,
            commands::set_class_levels,
            commands::set_hp_roll,
            commands::set_ability_method,
            commands::set_base_score,
            commands::roll_abilities,
            commands::assign_standard_array,
            commands::reset_abilities,
            commands::set_character_options,
            commands::get_ruleset_profile,
            commands::list_character_options,
            commands::class_counts_by_edition,
            commands::start_over_in_edition,
            commands_gear::replace_spell,
            commands_gear::set_spell_prepared,
            commands_gear::explain_stat,
            commands_gear::search_items,
            commands_gear::list_item_categories,
            commands_gear::list_base_items,
            commands_gear::add_item,
            commands_gear::remove_item,
            commands_gear::equip_item,
            commands_gear::unequip_item,
            commands_gear::set_item_requirements_override,
            commands_added::list_added_pick_options,
            commands_added::add_pick,
            commands_added::remove_pick,
            commands_gear::add_to_attacks,
            commands_gear::set_attuned,
            commands_gear::set_rolled_max,
            commands_gear::reroll_max,
            commands_gear::store_item,
            commands_gear::move_item,
            commands_gear::reorder_items,
            commands_gear::update_item_details,
            commands_gear::extract_pack,
            commands_gear::adjust_coins,
            commands_gear::set_coins,
            commands_gear::convert_coins,
            commands_gear::set_storage_names,
            commands_gear::render_sheet,
            commands_gear::export_sheet,
            commands_gear::share_sheet,
            commands_sheet_layout::layout_catalogue,
            commands_sheet_layout::list_layouts,
            commands_sheet_layout::read_layout,
            commands_sheet_layout::save_layout,
            commands_sheet_layout::import_layout,
            commands_sheet_layout::export_layout,
            commands_sheet_layout::share_layout,
            commands_sheet_layout::delete_layout,
            commands_sheet_layout::set_default_layout,
            commands_sheet_layout::set_classic,
            commands_sheet_layout::list_designs,
            commands_sheet_layout::set_character_design,
            commands_sheet_layout::set_character_art,
            commands_sheet_layout::design_info,
            commands_sheet_layout::compose_preview,
            commands_sheet_layout::adapt_swap,
            commands_sheet_layout::better_arrangement,
            commands_sheet_layout::nearest_neighbour,
            commands_gear::search_compendium,
            commands_gear::get_element,
            commands_gear::compendium_facets,
            commands_gear::search,
            commands_gear::search_index_status,
            commands_gear::get_search_passage,
            commands_gear::search,
            commands_gear::search_index_status,
            commands_gear::get_search_passage,
            commands_content::update_details,
            commands_content::upsert_attack,
            commands_content::remove_attack,
            commands_content::move_attack,
            commands_content::update_companion,
            commands_content::add_companion,
            commands_content::remove_companion,
            commands_content::preview_source_restrictions,
            commands_content::set_source_restrictions,
            commands_content::set_allow_cross_edition,
            commands_content::get_compatibility_report,
            commands_content::list_packs,
            commands_content::import_pack,
            commands_content::preview_import_pack,
            commands_content::install_import_preview,
            commands_content::cancel_import_preview,
            commands_content::take_opened_files,
            commands_content::set_pack_enabled,
            commands_content::remove_pack,
            commands_content::list_sources,
            commands_content::set_source_edition,
            commands_content::list_indexes,
            commands_content::add_index,
            commands_content::remove_index,
            commands_content::update_indexes,
            commands_content::clear_downloaded_content,
            commands_content::scan_5etools_folder,
            commands_content::stage_5etools_zip,
            commands_content::stage_5etools_files,
            commands_content::stage_5etools_url,
            commands_content::list_5etools_urls,
            commands_content::remove_5etools_url,
            commands_content::update_5etools_url,
            commands_content::import_5etools,
            #[cfg(feature = "device-link")]
            commands_sync::link_start_send,
            #[cfg(feature = "device-link")]
            commands_sync::link_start_receive,
            #[cfg(feature = "device-link")]
            commands_sync::link_connect,
            #[cfg(feature = "device-link")]
            commands_sync::link_status,
            #[cfg(feature = "device-link")]
            commands_sync::link_accept,
            #[cfg(feature = "device-link")]
            commands_sync::link_decline,
            #[cfg(feature = "device-link")]
            commands_sync::link_cancel,
            #[cfg(feature = "device-link")]
            commands_sync::link_devices,
            #[cfg(feature = "device-link")]
            commands_sync::link_forget_device,
            #[cfg(feature = "device-link")]
            commands_sync::bundle_export,
            #[cfg(feature = "device-link")]
            commands_sync::bundle_share,
            #[cfg(feature = "device-link")]
            commands_sync::bundle_open,
            #[cfg(feature = "device-link")]
            commands_sync::bundle_accept,
            #[cfg(feature = "device-link")]
            commands_sync::bundle_discard,
            #[cfg(feature = "device-link")]
            commands_sync::take_opened_bundles,
            #[cfg(ai_cli)]
            commands_ai::ai_status,
            #[cfg(ai_cli)]
            commands_ai::ai_start_task,
            #[cfg(ai_cli)]
            commands_ai::ai_cancel_task,
            #[cfg(ai_cli)]
            commands_ai::ai_host_enable,
            #[cfg(ai_cli)]
            commands_ai::ai_host_disable,
            #[cfg(ai_cli)]
            commands_ai::ai_host_status,
            #[cfg(ai_cli)]
            commands_ai::ai_host_begin_pairing,
            #[cfg(ai_cli)]
            commands_ai::ai_host_revoke,
            #[cfg(ai_cli)]
            commands_ai_setup::ai_setup_status,
            #[cfg(ai_cli)]
            commands_ai_setup::ai_setup_confirm_install,
            #[cfg(ai_cli)]
            commands_ai_setup::ai_setup_install,
            #[cfg(ai_cli)]
            commands_ai_setup::ai_setup_login,
            #[cfg(ai_cli)]
            commands_ai_setup::ai_setup_complete,
            #[cfg(ai_cli)]
            commands_import::import_start,
            #[cfg(ai_cli)]
            commands_import::import_get_draft,
            #[cfg(ai_cli)]
            commands_import::import_choose_parent,
            #[cfg(ai_cli)]
            commands_import::import_revise,
            #[cfg(ai_cli)]
            commands_import::import_update_element,
            #[cfg(ai_cli)]
            commands_import::import_relocate_element,
            #[cfg(ai_cli)]
            commands_import::import_regenerate_element,
            #[cfg(ai_cli)]
            commands_import::import_accept_element,
            #[cfg(ai_cli)]
            commands_import::import_set_text_only,
            #[cfg(ai_cli)]
            commands_import::import_finalize,
            #[cfg(ai_cli)]
            commands_import::import_discard,
            #[cfg(ai_cli)]
            commands_import::ai_validate_homebrew,
            #[cfg(ai_cli)]
            commands_import::ai_add_homebrew_to_pack,
            #[cfg(ai_cli)]
            commands_report::import_report_preview,
            #[cfg(ai_cli)]
            commands_report::import_report_send,
            commands_homebrew::homebrew_kinds,
            commands_homebrew::homebrew_block_catalog,
            commands_homebrew::homebrew_stat_catalog,
            commands_homebrew::homebrew_create_pack,
            commands_homebrew::homebrew_update_pack,
            commands_homebrew::homebrew_list_elements,
            commands_homebrew::homebrew_new_draft,
            commands_homebrew::homebrew_open_draft,
            commands_homebrew::homebrew_new_override,
            commands_homebrew::homebrew_revert_override,
            commands_homebrew::homebrew_update_draft,
            commands_homebrew::homebrew_check_draft,
            commands_homebrew::homebrew_save_draft,
            commands_homebrew::homebrew_discard_draft,
            commands_homebrew::homebrew_list_drafts,
            commands_homebrew::homebrew_delete_elements,
            commands_homebrew::homebrew_child_use,
            commands_homebrew::homebrew_duplicate_element,
            commands_homebrew::homebrew_bulk_edit,
            commands_homebrew::homebrew_reference_options,
            commands_homebrew::homebrew_where_used,
            commands_homebrew::homebrew_spell_list,
            commands_homebrew::homebrew_set_spell_list,
            commands_homebrew::homebrew_keep_spell_list_checks,
            commands_homebrew::homebrew_kept_spell_list_checks,
            commands_homebrew::homebrew_undo,
            commands_homebrew::homebrew_trial_start,
            commands_homebrew::homebrew_trial_update,
            commands_homebrew::homebrew_trial_end,
            commands_homebrew::homebrew_trial_options,
            commands_homebrew::homebrew_export_pack,
            commands_play::preview_convert_to_2024,
            commands_play::apply_convert_to_2024,
            commands_play::spend_resource,
            commands_play::restore_resource,
            commands_play::short_rest,
            commands_play::long_rest,
            commands_play::set_toggle,
            commands_play::set_condition,
            commands_play::set_exhaustion,
            commands_play::set_heroic_inspiration,
            commands_play::choose_weapon_masteries,
            commands_play::set_wild_shape_forms,
            commands_play::choose_equipment_package,
            commands_tracker::spend_spell_slot,
            commands_tracker::restore_spell_slot,
            commands_tracker::set_concentration,
            commands_tracker::add_tracker,
            commands_tracker::update_tracker,
            commands_tracker::remove_tracker,
            commands_tracker::spend_tracker,
            commands_tracker::restore_tracker,
            commands_hp::take_damage,
            commands_hp::regain_hit_points,
            commands_hp::set_temp_hit_points,
            commands_hp::spend_hit_die,
            commands_hp::restore_hit_die,
            commands_pick::pick_path,
            commands_pick::take_picked_files,
            #[cfg(ai_cli)]
            commands_pick::set_ai_override,
            commands_settings::get_data_dirs,
            commands_settings::set_documents_dir,
            commands_settings::set_portrait_library_dir,
            commands_settings::list_portrait_library,
            commands_settings::portrait_library_image,
            commands_settings::set_vault_dir,
            commands_vault::vault_tree,
            commands_vault::vault_read,
            commands_vault::vault_save,
            commands_vault::vault_create_note,
            commands_vault::set_character_note,
            commands_vault::vault_create_character_note,
            commands_vault::vault_delete,
            commands_vault::vault_rename_preview,
            commands_vault::vault_rename,
            commands_vault::vault_resolve,
            commands_vault::vault_backlinks,
            commands_vault::vault_tags,
            commands_vault::vault_search,
            commands_vault::vault_image,
            commands_vault::vault_link_text,
            commands_vault::vault_attach,
            commands_vault::vault_watch,
            commands_vault::vault_open_url,
            commands_settings::set_secondary_content_dir,
            commands_settings::unlink_secondary_content_dir,
            commands_settings::restore_default_settings,
            commands_settings::clear_caches,
            commands_settings::content_update_status,
            commands_semantic::semantic_status,
            commands_semantic::semantic_download_start,
            commands_semantic::semantic_download_pause,
            commands_semantic::semantic_download_cancel,
            commands_semantic::semantic_delete_model,
            commands_semantic::semantic_model_license,
            commands_app_update::app_update_status,
            commands_app_update::check_app_update,
            commands_app_update::install_app_update,
            commands_app_update::open_download_page,
            commands_app_update::open_link,
            commands_system::open_app_folder,
            commands_system::get_recent_logs,
            commands_system::share_logs,
            commands_system::restart_app,
            commands_system::haptics_enabled,
            #[cfg(debug_assertions)]
            commands_acceptance::acceptance_digest,
        ])
        .build({
            let mut context = tauri::generate_context!();
            webview_args::apply_env(&mut context);
            context
        })
        .expect("error while building Borealis");
    // iOS: queue the files that start the app (tao 0.37 drops them; `ios_launch_urls`).
    #[cfg(target_os = "ios")]
    ios_launch_urls::install();
    app.run(|app, event| {
        #[cfg(any(target_os = "macos", target_os = "ios"))]
        if let tauri::RunEvent::Opened { urls } = &event {
            commands_content::handle_opened(app, urls);
        }
        let _ = (app, event);
    });
}

#[cfg(test)]
mod open_with_manifests;

#[cfg(test)]
mod tests {
    #[test]
    fn app_version_is_semver_like() {
        assert_eq!(super::commands::app_version().split('.').count(), 3);
    }
}
