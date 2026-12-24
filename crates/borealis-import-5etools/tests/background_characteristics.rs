//! A 5etools-format background's Suggested Characteristics tables become `List` selects whose
//! picks fill the Personality fields as an Aurora background's do (the sheet's Personality block):
//! two personality traits one per line, then the ideal, bond and flaw. Invented data only
//! (source `ZZZ`, nothing from a book).

mod support;

use borealis_content::{ContentStore, ContentStoreBuilder, Ruleset};
use borealis_engine::characteristics::{background_characteristics, Characteristics};
use borealis_engine::commands::{self, slot_key};
use borealis_engine::{CharacterState, Choice, Engine};
use borealis_import_5etools::{import_folder, ImportOptions};
use serde_json::json;
use support::core_pack;

const BACKGROUND: &str = "ID_5ET_ZZZ_BACKGROUND_LAMPLIGHTER";

fn store(tmp: &std::path::Path) -> ContentStore {
    let data = tmp.join("data");
    std::fs::create_dir_all(&data).unwrap();
    let file = json!({"background": [
        {"name": "Lamplighter", "source": "ZZZ", "skillProficiencies": [{"insight": true}],
         "entries": [
            {"type": "entries", "name": "Suggested Characteristics", "entries": [
                {"type": "table", "colLabels": ["d4", "Personality Trait"],
                 "rows": [[1, "I hum while I work."], [2, "I count everything."], [3, "I rise early."]]},
                {"type": "table", "colLabels": ["d4", "Ideal"], "rows": [[1, "Light. Everyone deserves to see."]]},
                {"type": "table", "colLabels": ["d4", "Bond"], "rows": [[1, "My old ladder."]]},
                {"type": "table", "colLabels": ["d4", "Flaw"], "rows": [[1, "I fear the dark."]]}
            ]}
         ]}
    ]});
    std::fs::write(data.join("backgrounds.json"), file.to_string()).unwrap();
    let result = import_folder(&data, &ImportOptions::default()).expect("invented data imports");
    let content = core_pack().join("..");
    let mut builder = ContentStoreBuilder::new();
    for pack in ["core", "srd-5.1"] {
        builder = builder
            .add_pack_dir(&content.join(pack))
            .expect("bundled pack");
    }
    for pack in &result.packs {
        let dir = pack.write_to(&tmp.join("packs")).expect("write pack");
        builder = builder.add_pack_dir(&dir).expect("imported pack loads");
    }
    builder.build()
}

fn select(
    e: &Engine,
    s: &CharacterState,
    owner: &str,
    rule: &str,
    n: u32,
    c: Choice,
) -> CharacterState {
    let key = slot_key(&e.derive(s), owner, rule, n).unwrap_or_else(|| panic!("no {rule} {n}"));
    commands::select(e, s, &key, c)
        .unwrap_or_else(|err| panic!("{rule}: {err}"))
        .state
}

#[test]
fn list_picks_fill_the_characteristics() {
    let tmp = tempfile::tempdir().unwrap();
    let store = store(tmp.path());
    let e = Engine::new(&store);
    let mut s = commands::new_character(&e, Ruleset::Dnd2014);
    s = select(
        &e,
        &s,
        "ID_LEVEL_1",
        "Background",
        1,
        Choice::Element(BACKGROUND.into()),
    );
    assert_eq!(
        background_characteristics(&e.derive(&s)),
        Characteristics::default()
    );
    for (rule, n, item) in [
        ("Personality Trait", 1, 3),
        ("Personality Trait", 2, 1),
        ("Ideal", 1, 1),
        ("Bond", 1, 1),
        ("Flaw", 1, 1),
    ] {
        s = select(&e, &s, BACKGROUND, rule, n, Choice::ListItem(item));
    }
    assert_eq!(
        background_characteristics(&e.derive(&s)),
        Characteristics {
            traits: "I rise early.\nI hum while I work.".into(),
            ideals: "Light. Everyone deserves to see.".into(),
            bonds: "My old ladder.".into(),
            flaws: "I fear the dark.".into(),
        }
    );
}
