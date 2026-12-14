//! Saved characters as sheet input: the two characters of the 1.6 showcase run (Brannoc Ironvale,
//! a 2014 Fighter 3, and Seraphine Vale, a 2024 Wizard 5 / Fighter 1), loaded from their character
//! files and derived with the bundled SRD packs, with the spell facts the app passes.

use crate::model_types::{SheetData, SpellFactsMap};
use borealis_character::Character;
use borealis_content::{ContentStore, ContentStoreBuilder};
use borealis_engine::{CharacterSnapshot, Engine};
use std::path::Path;

pub(crate) const BRANNOC: &str = include_str!("../tests/data/brannoc-ironvale-2014.json");
pub(crate) const SERAPHINE: &str = include_str!("../tests/data/seraphine-vale-2024.json");

/// The element packs the app bundles and loads together (src-tauri `state::BUNDLED_PACKS`).
const APP_PACKS: [&str; 5] = [
    "core",
    "srd-5.1",
    "srd-5.2.1",
    "srd-5.1-monsters",
    "srd-5.2.1-monsters",
];

/// The app's content store: every bundled element pack at once, both editions.
pub(crate) fn app_store() -> ContentStore {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    APP_PACKS
        .iter()
        .try_fold(ContentStoreBuilder::new(), |b, p| {
            b.add_pack_dir(&root.join(p))
        })
        .expect("bundled packs load")
        .build()
}

/// `c` derived with `st`, and the spell facts of its spells (what the app passes the sheet).
pub(crate) fn derived(c: &Character, st: &ContentStore) -> (CharacterSnapshot, SpellFactsMap) {
    let snap = Engine::new(st).derive(&c.build);
    let mut facts = SpellFactsMap::new();
    for sp in snap.spellcasting.iter().flat_map(|x| &x.spells) {
        if let Some(el) = st.element(&sp.id) {
            facts.insert(sp.id.clone(), crate::spell_facts(el));
        }
    }
    (snap, facts)
}

/// The sheet model of `c` as the app builds it (derived with `st`, with spell facts).
pub(crate) fn sheet_of(c: &Character, st: &ContentStore) -> SheetData {
    let (snap, facts) = derived(c, st);
    crate::sheet_data(c, &snap, &facts)
}

/// A saved character file, its snapshot and spell facts.
pub(crate) fn loaded(text: &str) -> (Character, CharacterSnapshot, SpellFactsMap) {
    let c = Character::from_json_str(text).expect("character file loads");
    let (snap, facts) = derived(&c, &app_store());
    (c, snap, facts)
}

fn load(text: &str) -> SheetData {
    let (c, snap, facts) = loaded(text);
    crate::sheet_data(&c, &snap, &facts)
}

/// Brannoc Ironvale: Hill Dwarf Champion Fighter 3 (2014), chain mail, shield, longsword.
pub(crate) fn brannoc_2014() -> SheetData {
    load(BRANNOC)
}

/// Seraphine Vale: High Elf Evoker Wizard 5 / Fighter 1 (2024), Magic Initiate, weapon masteries.
pub(crate) fn seraphine_2024() -> SheetData {
    load(SERAPHINE)
}
