//! The app side of a transfer: building the outgoing bundle and receiving into this device's
//! folders (plan, validate, apply, reload content).

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::Arc;

use borealis_bundle::{
    apply_plan, build_bundle, is_plain_key, plan_receive, scan_characters, scan_layouts,
    scan_packs, sweep_trash, trash_dir, ApplyReport, ApplyTargets, BuildRequest, Bundle,
    BundleMeta, CharacterSelection, ItemKind, Limits, Manifest, PackIndex, PackSelection, Plan,
    Usage,
};
use borealis_transfer::ReceiveHost;

use super::validate::AppValidator;
use super::{now_ms, StateRef, SyncEvents};
use crate::error::{ApiError, ApiResult};
use crate::state::AppState;
use crate::sync_dto::{LinkPackChoice, LinkSelection};

/// `<data>/sync`.
pub fn sync_dir(state: &AppState) -> PathBuf {
    state.paths.data.join("sync")
}

/// A bundle file ready to send (deleted when dropped).
pub struct OutgoingBundle {
    /// The temp file.
    pub file: tempfile::NamedTempFile,
    /// Its manifest.
    pub manifest: Manifest,
    /// Character display names by key.
    pub labels: BTreeMap<String, String>,
    /// What it was built from (to build it again without layouts for a peer that takes none).
    pub selection: LinkSelection,
    /// The device name in its meta.
    pub device_name: String,
}

impl OutgoingBundle {
    /// It carries user sheet layouts (#87).
    #[must_use]
    pub fn has_layouts(&self) -> bool {
        self.manifest
            .items
            .iter()
            .any(|i| i.kind == ItemKind::Layout)
    }
}

fn character_label(path: &std::path::Path) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    let v: serde_json::Value = serde_json::from_str(&text).ok()?;
    v.pointer("/meta/name")?.as_str().map(str::to_string)
}

/// What the selected characters have once built, and which packs are switched off (GitHub #136: a
/// pack that overrides a granted feature is one the character uses). A character that cannot be
/// read or built counts by its file alone.
fn usage_of(state: &AppState, character_ids: &[String]) -> Usage {
    let disabled_packs = state.content_prefs().disabled_packs;
    let hub = match state.hub() {
        Ok(hub) => hub,
        Err(e) => {
            tracing::warn!("packs are chosen from the character files alone: {e}");
            return Usage {
                disabled_packs,
                ..Usage::default()
            };
        }
    };
    let elements = character_ids
        .iter()
        .filter_map(|id| {
            let path = state.characters_dir().join(format!("{id}.json"));
            let mut character = borealis_character::Character::load(&path)
                .inspect_err(|e| tracing::warn!("cannot build {id} to find its packs: {e}"))
                .ok()?;
            let _ = crate::renamed_ids::migrate(&mut character.build, &hub.store);
            let snap = hub.derive(&character.build);
            let ids = snap.elements.iter().map(|e| e.element.id.clone()).collect();
            Some((id.clone(), ids))
        })
        .collect();
    Usage {
        elements,
        disabled_packs,
    }
}

/// Build the bundle for `selection` into `<data>/sync/outgoing`, with every user sheet layout when `with_layouts`
/// (#87, S9: an app from before #87 refuses a bundle with layouts in it, an unknown item kind).
///
/// # Errors
/// `invalid_argument` for unknown or unsafe ids, `io_error`.
pub fn build_outgoing(
    state: &AppState,
    selection: &LinkSelection,
    device_name: &str,
    with_layouts: bool,
) -> ApiResult<OutgoingBundle> {
    if let Some(bad) = selection.character_ids.iter().find(|id| !is_plain_key(id)) {
        return Err(ApiError::invalid(format!(
            "\"{bad}\" is not a character id."
        )));
    }
    if selection.character_ids.is_empty() && selection.packs != LinkPackChoice::All {
        return Err(ApiError::invalid("Choose at least one character to send."));
    }
    let dir = sync_dir(state).join("outgoing");
    std::fs::create_dir_all(&dir).map_err(|e| ApiError::io("prepare the transfer", e))?;
    let file = tempfile::Builder::new()
        .prefix("send-")
        .suffix(".borealis")
        .tempfile_in(&dir)
        .map_err(|e| ApiError::io("prepare the transfer", e))?;
    let characters_dir = state.characters_dir();
    let library_dir = state.paths.library();
    let layouts_dir = crate::sheet_layout_store::layouts_dir(&state.paths.data);
    let req = BuildRequest {
        characters_dir: &characters_dir,
        library_dir: &library_dir,
        settings_file: None,
        meta: BundleMeta {
            app_version: env!("CARGO_PKG_VERSION").to_string(),
            source_device: device_name.to_string(),
            created_ms: now_ms(),
        },
        characters: CharacterSelection::Keys(selection.character_ids.clone()),
        packs: match selection.packs {
            LinkPackChoice::Required => PackSelection::Required,
            LinkPackChoice::All => PackSelection::All,
            LinkPackChoice::None => PackSelection::None,
        },
        layouts_dir: with_layouts.then_some(layouts_dir.as_path()),
        bundled_index: PackIndex::new(),
        usage: usage_of(state, &selection.character_ids),
        limits: Limits::default(),
    };
    let out = file
        .reopen()
        .map_err(|e| ApiError::io("prepare the transfer", e))?;
    let (_, manifest, _) = build_bundle(out, &req)
        .map_err(|e| ApiError::invalid(format!("Cannot prepare the transfer: {e}")))?;
    let mut labels: BTreeMap<String, String> = selection
        .character_ids
        .iter()
        .filter_map(|id| {
            let label = character_label(&characters_dir.join(format!("{id}.json")))?;
            Some((id.clone(), label))
        })
        .collect();
    if manifest.items.iter().any(|i| i.kind == ItemKind::Layout) {
        labels.extend(
            crate::sheet_layout_store::list(&layouts_dir)
                .into_iter()
                .map(|l| (l.layout.id, l.layout.name)),
        );
        labels.retain(|k, _| manifest.items.iter().any(|i| &i.key == k));
    }
    Ok(OutgoingBundle {
        file,
        manifest,
        labels,
        selection: selection.clone(),
        device_name: device_name.to_string(),
    })
}

/// Receives into the app's folders.
pub struct AppReceiver {
    /// The app state.
    pub state: Arc<dyn StateRef>,
    /// Where content reload events go.
    pub events: Arc<dyn SyncEvents>,
}

impl AppReceiver {
    fn targets(state: &AppState) -> ApplyTargets {
        let sync = sync_dir(state);
        ApplyTargets {
            characters_dir: state.characters_dir(),
            library_dir: state.paths.library(),
            trash_dir: trash_dir(&state.paths.data),
            staging_dir: sync.join("staging"),
            layouts_dir: crate::sheet_layout_store::layouts_dir(&state.paths.data),
        }
    }
}

impl ReceiveHost for AppReceiver {
    fn plan(&self, manifest: &Manifest) -> Result<Plan, String> {
        let state = self.state.state();
        let t = Self::targets(state);
        let mut local = scan_characters(&t.characters_dir).map_err(|e| e.to_string())?;
        local.extend(scan_packs(&t.library_dir, &Limits::default()).map_err(|e| e.to_string())?);
        local.extend(scan_layouts(&t.layouts_dir).map_err(|e| e.to_string())?);
        let installed: BTreeSet<String> = state
            .hub()
            .map(|h| h.store.packs().iter().map(|p| p.id.clone()).collect())
            .unwrap_or_default();
        Ok(plan_receive(manifest, &local, &installed))
    }

    fn apply(
        &self,
        bundle: &mut Bundle<std::fs::File>,
        plan: &Plan,
    ) -> Result<ApplyReport, String> {
        let state = self.state.state();
        let t = Self::targets(state);
        let _ = sweep_trash(&t.trash_dir, now_ms());
        let report = {
            let _guard = state.content_lock().map_err(|e| e.message)?;
            apply_plan(bundle, plan, &t, &AppValidator)
                .map_err(|e| borealis_transfer::plain_reason(&e))?
        };
        for (_, id) in report
            .replaced
            .iter()
            .filter(|(k, _)| *k == borealis_bundle::ItemKind::Character)
        {
            if let Err(e) = state.reload_if_open(id) {
                tracing::warn!("device sync: open character not reloaded: {}", e.message);
            }
        }
        let packs_changed = report
            .added
            .iter()
            .chain(&report.replaced)
            .any(|(k, _)| *k == borealis_bundle::ItemKind::Pack);
        if packs_changed {
            let prefs = state.content_prefs();
            if let Err(e) = state.reload_content(&prefs, self.events.content(), "device-sync") {
                tracing::warn!("device sync: content reload failed: {}", e.message);
            }
        }
        Ok(report)
    }

    fn incoming_dir(&self) -> PathBuf {
        sync_dir(self.state.state()).join("incoming")
    }
}
