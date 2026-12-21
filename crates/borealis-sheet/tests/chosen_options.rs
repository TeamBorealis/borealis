//! Chosen Option elements are character features (1.6.1 triage): the invocations a warlock picks
//! and the metamagic a sorcerer picks are `Option` elements in the SRD 5.2.1 content (and in
//! 2024 imports), and the sheet listed only class, subclass, species, feat and background
//! features, so they were on no layout and in no PDF.
//!
//! An Option the content grants outright (Cunning Strike's Poison, Monk's Focus's Flurry of
//! Blows) is described by the feature that grants it, and a character-wide option (Feats,
//! Multiclassing) is a setting, not a feature: neither is listed.

use borealis_character::Character;
use borealis_content::{ContentStoreBuilder, Ruleset};
use borealis_engine::commands;
use borealis_engine::state::CharacterState;
use borealis_engine::{CharacterSnapshot, Choice, Engine};
use borealis_sheet::model_types::FeatureGroup;
use borealis_sheet::sheet_layout::{
    builtin_for, parse_layout, Layout, LayoutEdition, BOREALIS_ID, CLASSIC_ID,
};
use borealis_sheet::{
    render_html_composed, render_pdf_composed, sheet_data, CardKinds, SheetContent, SheetEdition,
    SheetLook, SheetOptions,
};
use std::path::Path;

const COMPACT_ID: &str = "builtin:compact";
const BLANK_ID: &str = "builtin:blank";

const INVOCATIONS: [(&str, &str); 3] = [
    (
        "Eldritch Invocation (Warlock 1)",
        "ID_2024_OPTION_ELDRITCH_INVOCATION_ELDRITCH_MIND",
    ),
    (
        "Eldritch Invocation (Warlock 2)",
        "ID_2024_OPTION_ELDRITCH_INVOCATION_PACT_OF_THE_BLADE",
    ),
    (
        "Eldritch Invocation (Warlock 2)",
        "ID_2024_OPTION_ELDRITCH_INVOCATION_MISTY_VISIONS",
    ),
];
const INVOCATION_NAMES: [&str; 3] = ["Eldritch Mind", "Pact of the Blade", "Misty Visions"];

const METAMAGIC: [&str; 2] = [
    "ID_2024_OPTION_METAMAGIC_QUICKENED_SPELL",
    "ID_2024_OPTION_METAMAGIC_TWINNED_SPELL",
];
const METAMAGIC_NAMES: [&str; 2] = ["Quickened Spell", "Twinned Spell"];

fn engine() -> Engine {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let store = ContentStoreBuilder::new()
        .add_pack_dir(&root.join("core"))
        .and_then(|b| b.add_pack_dir(&root.join("srd-5.2.1")))
        .expect("bundled packs load")
        .build();
    Engine::new(&store)
}

/// Fill the open slot of type `ty` that offers `id`; `name` narrows it to one slot name.
fn pick(e: &Engine, s: &CharacterState, ty: &str, name: Option<&str>, id: &str) -> CharacterState {
    let snap = e.derive(s);
    let key = snap
        .slots
        .iter()
        .find(|x| {
            x.ty == ty
                && x.chosen.is_none()
                && name.is_none_or(|n| x.name == n)
                && x.options.iter().any(|o| o.id == id)
        })
        .map(|x| x.key.clone())
        .unwrap_or_else(|| panic!("no open {ty} slot offering {id}"));
    commands::select(e, s, &key, Choice::Element(id.into()))
        .unwrap_or_else(|err| panic!("{id}: {err}"))
        .state
}

fn level_2(e: &Engine, class: &str) -> CharacterState {
    let mut s = commands::new_character(e, Ruleset::Dnd2024);
    s.abilities.base = [8, 14, 13, 10, 12, 15];
    s = pick(e, &s, "Class", None, class);
    commands::level_up_main(e, &s, None).unwrap().state
}

/// A level 2 warlock with three invocations.
fn warlock() -> (Character, CharacterSnapshot) {
    let e = engine();
    let mut s = level_2(&e, "ID_2024_CLASS_WARLOCK");
    for (slot, id) in INVOCATIONS {
        s = pick(&e, &s, "Option", Some(slot), id);
    }
    let snap = e.derive(&s);
    let mut c = Character::new("Vell Ashgrove");
    c.build = s;
    (c, snap)
}

/// A level 2 sorcerer with two Metamagic options.
fn sorcerer() -> (Character, CharacterSnapshot) {
    let e = engine();
    let mut s = level_2(&e, "ID_2024_CLASS_SORCERER");
    for id in METAMAGIC {
        s = pick(&e, &s, "Option", Some("Metamagic (Sorcerer 2)"), id);
    }
    let snap = e.derive(&s);
    let mut c = Character::new("Isra Venn");
    c.build = s;
    (c, snap)
}

/// A level 2 rogue: Cunning Strike grants its options outright.
fn rogue() -> (Character, CharacterSnapshot) {
    let e = engine();
    let s = level_2(&e, "ID_2024_CLASS_ROGUE");
    let s = (3..=5).fold(s, |s, _| {
        commands::level_up_main(&e, &s, None).unwrap().state
    });
    let snap = e.derive(&s);
    let mut c = Character::new("Tam Reed");
    c.build = s;
    (c, snap)
}

fn layout(id: &str) -> Layout {
    builtin_for(id, LayoutEdition::Y2024).expect("built-in layout")
}

/// Blank prints only a header: the player adds blocks. This is Blank with a features block.
fn blank_with_features() -> Layout {
    let mut json: serde_json::Value =
        serde_json::to_value(layout(BLANK_ID)).expect("layout serialises");
    json["id"] = "test:blank-features".into();
    json["pages"][0]["blocks"]
        .as_array_mut()
        .expect("blocks")
        .push(serde_json::json!({
            "id": "p1-features", "kind": "features",
            "x": 0, "y": 5, "w": 12, "h": 40, "arrangement": "full"
        }));
    parse_layout(json.to_string().as_bytes())
        .expect("layout loads")
        .layout
}

fn layouts() -> Vec<(&'static str, Layout)> {
    vec![
        ("Borealis", layout(BOREALIS_ID)),
        ("Compact", layout(COMPACT_ID)),
        ("Classic", layout(CLASSIC_ID)),
        ("Blank", blank_with_features()),
    ]
}

fn options() -> SheetOptions {
    SheetOptions {
        edition: SheetEdition::Y2024,
        form_fillable: false,
        ..SheetOptions::default()
    }
}

fn pdf_text(pdf: &[u8]) -> String {
    let doc = lopdf::Document::load_mem(pdf).expect("parses");
    let pages: Vec<u32> = doc.get_pages().keys().copied().collect();
    doc.extract_text(&pages).expect("pdf text")
}

fn class_features(c: &Character, snap: &CharacterSnapshot) -> Vec<String> {
    sheet_data(c, snap, &Default::default())
        .features
        .iter()
        .filter(|f| f.group == FeatureGroup::Class)
        .map(|f| f.name.clone())
        .collect()
}

#[test]
fn chosen_invocations_and_metamagic_are_class_features() {
    let (c, snap) = warlock();
    let listed = class_features(&c, &snap);
    for name in INVOCATION_NAMES {
        assert!(
            listed.iter().any(|n| n == name),
            "{name} missing: {listed:?}"
        );
    }
    let (c, snap) = sorcerer();
    let listed = class_features(&c, &snap);
    for name in METAMAGIC_NAMES {
        assert!(
            listed.iter().any(|n| n == name),
            "{name} missing: {listed:?}"
        );
    }
}

#[test]
fn a_chosen_option_follows_the_feature_that_offers_it() {
    let (c, snap) = warlock();
    let d = sheet_data(&c, &snap, &Default::default());
    let at = |name: &str| {
        d.features
            .iter()
            .position(|f| f.name == name)
            .unwrap_or_else(|| panic!("{name} listed"))
    };
    let offered_by = at("Eldritch Invocations");
    for name in INVOCATION_NAMES {
        assert!(at(name) > offered_by, "{name} before Eldritch Invocations");
    }
    let f = &d.features[at("Eldritch Mind")];
    assert!(f.text.contains("Concentration"), "own text: {:?}", f.text);
}

#[test]
fn granted_options_and_character_options_are_not_listed() {
    let (c, snap) = rogue();
    let names: Vec<String> = sheet_data(&c, &snap, &Default::default())
        .features
        .into_iter()
        .map(|f| f.name)
        .collect();
    assert!(names.iter().any(|n| n == "Cunning Strike"), "{names:?}");
    for name in [
        "Poison",
        "Trip",
        "Withdraw",
        "Feats",
        "Multiclassing",
        "Average Hit Points",
    ] {
        assert!(!names.iter().any(|n| n == name), "{name} listed: {names:?}");
    }
}

#[test]
fn every_layout_prints_the_chosen_options_in_preview_and_pdf() {
    let look = SheetLook::default();
    let content = SheetContent::default();
    for (who, (c, snap), names) in [
        ("warlock", warlock(), &INVOCATION_NAMES[..]),
        ("sorcerer", sorcerer(), &METAMAGIC_NAMES[..]),
    ] {
        for (layout_name, l) in layouts() {
            let html =
                render_html_composed(&c, &snap, &options(), &content, &l, &look).expect("preview");
            let pdf = render_pdf_composed(&c, &snap, &options(), &content, &l, &look).expect("pdf");
            let text = pdf_text(&pdf);
            for name in names {
                assert!(
                    html.contains(name),
                    "{who}, {layout_name}: {name} not in the preview"
                );
                assert!(
                    text.contains(name),
                    "{who}, {layout_name}: {name} not in the PDF"
                );
            }
        }
    }
}

#[test]
fn feature_cards_include_the_chosen_options() {
    let (c, snap) = warlock();
    let o = SheetOptions {
        cards: CardKinds {
            feature: true,
            ..CardKinds::default()
        },
        ..options()
    };
    let text = pdf_text(&borealis_sheet::render_pdf(&c, &snap, &o).expect("pdf"));
    let cards = text.matches("Eldritch Mind").count();
    let plain = pdf_text(&borealis_sheet::render_pdf(&c, &snap, &options()).expect("pdf"))
        .matches("Eldritch Mind")
        .count();
    assert!(
        cards > plain,
        "no card for Eldritch Mind ({cards} vs {plain})"
    );
}
