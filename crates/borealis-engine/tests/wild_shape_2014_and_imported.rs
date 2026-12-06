//! GitHub #98: the Wild Shape menu for the 2014 SRD druid (SRD 5.1 Beast Shapes: CR 1/4 with no
//! flying or swimming speed at level 2, CR 1/2 with no flying speed at 4, CR 1 at 8; any beast
//! the druid has seen; 2 uses per short rest; half the druid level in hours; no temporary hit
//! points) and for imported Aurora druids, whose Wild Shape feature carries no `beast_forms` rule:
//! a 2014 one that replaces the bundled feature (same id) and a 2024 one beside the bundled SRD
//! 5.2.1 feature. The XML is a synthetic fixture (invented text), converted as an import is.

use borealis_content::{ContentFile, ContentStoreBuilder, PackOrigin, Ruleset};
use borealis_engine::commands::{self, slot_key};
use borealis_engine::snapshot::CharacterSnapshot;
use borealis_engine::state::{CharacterState, Choice};
use borealis_engine::wild_shape::WildShapeSnapshot;
use borealis_engine::Engine;
use borealis_migrate::{convert_xml, Document};
use std::path::Path;
use std::sync::OnceLock;

const DRUID_2014: &str = "ID_WOTC_PHB_CLASS_DRUID";
const DRUID_2024: &str = "ID_2024_CLASS_DRUID";
const AURORA_DRUID_2024: &str = "ID_T_98_AURORA_CLASS_DRUID";
const WILD_SHAPE_2014: &str = "ID_WOTC_PHB_CLASS_FEATURE_DRUID_WILDSHAPE";
const WILD_SHAPE_AURORA_2024: &str = "ID_WOTC_PHB24_CLASS_FEATURE_DRUID_WILD_SHAPE";

fn converted(xml: &str, name: &str, ruleset: Ruleset) -> ContentFile {
    let conv = convert_xml(xml, name);
    let Some(Document::Content(mut file)) = conv.document else {
        panic!("converted: {:?}", conv.issues)
    };
    file.ruleset = Some(ruleset);
    file
}

/// An Aurora-style 2014 Wild Shape feature under the id the bundled SRD 5.1 feature uses.
fn aurora_2014() -> ContentFile {
    let xml = format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<elements>
  <element name="Wildshape" type="Class Feature" source="Test Handbook" id="{WILD_SHAPE_2014}">
    <description><p>Synthetic beast shapes.</p></description>
    <sheet action="Action" usage="2/Short Rest">
      <description level="2">Synthetic: become a beast for {{{{druid wildshape:hours}}}} hours.</description>
    </sheet>
    <rules>
      <stat name="druid wildshape:hours" value="level:druid:half" />
    </rules>
  </element>
</elements>"#
    );
    converted(&xml, "aurora-2014.xml", Ruleset::Dnd2014)
}

/// An Aurora-style 2024 druid class whose Wild Shape is Aurora's own 2024 feature id.
fn aurora_2024() -> ContentFile {
    let xml = format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<elements>
  <element name="Druid" type="Class" source="Test Handbook 2024" id="{AURORA_DRUID_2024}">
    <description><p>Synthetic.</p></description>
    <setters><set name="hd">d8</set></setters>
    <rules>
      <grant type="Class Feature" id="{WILD_SHAPE_AURORA_2024}" level="2" />
    </rules>
  </element>
  <element name="Wild Shape" type="Class Feature" source="Test Handbook 2024" id="{WILD_SHAPE_AURORA_2024}">
    <description><p>Synthetic shape-shifting.</p></description>
    <sheet action="Bonus Action" usage="2/Short Rest">
      <description>Synthetic: become a known beast form.</description>
    </sheet>
  </element>
</elements>"#
    );
    converted(&xml, "aurora-2024.xml", Ruleset::Dnd2024)
}

/// The bundled packs (with their monsters) and, when given, imported files.
fn engine_with(imports: Vec<(&str, ContentFile)>) -> Engine {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let mut b = ContentStoreBuilder::new();
    for pack in [
        "core",
        "srd-5.1",
        "srd-5.1-monsters",
        "srd-5.2.1",
        "srd-5.2.1-monsters",
    ] {
        b = b.add_pack_dir(&root.join(pack)).expect("bundled pack");
    }
    for (name, file) in imports {
        b = b.add_file(name, PackOrigin::Custom, file);
    }
    Engine::new(&b.build())
}

fn bundled() -> &'static Engine {
    static E: OnceLock<Engine> = OnceLock::new();
    E.get_or_init(|| engine_with(Vec::new()))
}

fn imported() -> &'static Engine {
    static E: OnceLock<Engine> = OnceLock::new();
    E.get_or_init(|| {
        engine_with(vec![
            ("aurora-2014.json", aurora_2014()),
            ("aurora-2024.json", aurora_2024()),
        ])
    })
}

/// A character of `class` (by id) at `level`.
fn druid(e: &Engine, ruleset: Ruleset, class: &str, level: u32) -> CharacterState {
    let s = commands::new_character(e, ruleset);
    let key = slot_key(&e.derive(&s), "ID_LEVEL_1", "Class", 1).expect("class slot");
    let mut s = commands::select(e, &s, &key, Choice::Element(class.into()))
        .unwrap_or_else(|err| panic!("{class}: {err}"))
        .state;
    while s.level() < level {
        s = commands::level_up_main(e, &s, None)
            .expect("level up")
            .state;
    }
    s
}

fn wild_shape(e: &Engine, ruleset: Ruleset, class: &str, level: u32) -> WildShapeSnapshot {
    let snap = e.derive(&druid(e, ruleset, class, level));
    snap.wild_shape
        .unwrap_or_else(|| panic!("{class} level {level} has Wild Shape"))
}

fn names(ws: &WildShapeSnapshot) -> Vec<&str> {
    ws.options.iter().map(|o| o.name.as_str()).collect()
}

fn pools(snap: &CharacterSnapshot, name: &str) -> Vec<(i32, Option<i32>)> {
    snap.resources
        .iter()
        .filter(|r| r.name == name)
        .map(|r| (r.max, r.short_rest_regain))
        .collect()
}

/// SRD 5.1 limits at levels 2, 4 and 8: CR, flying and swimming.
fn assert_2014_limits(e: &Engine) {
    let ws = wild_shape(e, Ruleset::Dnd2014, DRUID_2014, 2);
    assert_eq!(ws.max_cr, "1/4");
    assert!(!ws.fly_allowed && !ws.swim_allowed);
    let at2 = names(&ws);
    assert!(at2.contains(&"Wolf"), "Wolf (CR 1/4, walks): {at2:?}");
    for barred in ["Giant Frog", "Crab", "Eagle", "Crocodile"] {
        assert!(!at2.contains(&barred), "{barred} is barred at level 2");
    }
    assert!(ws.options.iter().all(|o| !o.flying && !o.swimming));

    let ws = wild_shape(e, Ruleset::Dnd2014, DRUID_2014, 4);
    assert_eq!(ws.max_cr, "1/2");
    assert!(!ws.fly_allowed && ws.swim_allowed);
    let at4 = names(&ws);
    for allowed in ["Wolf", "Giant Frog", "Crocodile", "Reef Shark"] {
        assert!(at4.contains(&allowed), "{allowed} at level 4: {at4:?}");
    }
    for barred in ["Eagle", "Brown Bear"] {
        assert!(!at4.contains(&barred), "{barred} is barred at level 4");
    }

    let ws = wild_shape(e, Ruleset::Dnd2014, DRUID_2014, 8);
    assert_eq!(ws.max_cr, "1");
    assert!(ws.fly_allowed && ws.swim_allowed);
    let at8 = names(&ws);
    for allowed in ["Giant Eagle", "Brown Bear", "Crocodile", "Eagle"] {
        assert!(at8.contains(&allowed), "{allowed} at level 8: {at8:?}");
    }
}

#[test]
fn the_2014_srd_druid_has_wild_shape_from_level_2_with_the_beast_shapes_limits() {
    let e = bundled();
    let snap = e.derive(&druid(e, Ruleset::Dnd2014, DRUID_2014, 1));
    assert!(snap.wild_shape.is_none(), "no Wild Shape at level 1");
    assert_2014_limits(e);

    let s = druid(e, Ruleset::Dnd2014, DRUID_2014, 4);
    let snap = e.derive(&s);
    let ws = snap.wild_shape.clone().expect("wild shape");
    assert_eq!(ws.source, "Wild Shape");
    assert_eq!((ws.druid_level, ws.duration_hours, ws.temp_hp), (4, 2, 0));
    assert!(ws.unlimited_forms, "any beast the druid has seen");
    assert_eq!(ws.max_forms as usize, ws.options.len());
    assert_eq!(
        pools(&snap, "Wild Shape"),
        [(2, Some(2))],
        "2 uses per short rest"
    );

    // any number of seen beasts: more than the 2024 table would ever allow
    let all: Vec<String> = ws.options.iter().map(|o| o.id.clone()).collect();
    assert!(all.len() > 8, "{} options", all.len());
    let s = commands::set_wild_shape_forms(e, &s, &all)
        .expect("every option may be known")
        .state;
    assert_eq!(e.derive(&s).wild_shape.unwrap().known.len(), all.len());
}

#[test]
fn an_imported_aurora_2014_druid_feature_keeps_the_wild_shape_menu() {
    let e = imported();
    assert_2014_limits(e);
    let snap = e.derive(&druid(e, Ruleset::Dnd2014, DRUID_2014, 2));
    let ws = snap.wild_shape.clone().expect("wild shape");
    assert_eq!(
        ws.source, "Wildshape",
        "the imported feature is the one in use"
    );
    assert_eq!((ws.duration_hours, ws.temp_hp), (1, 0));
    assert!(ws.unlimited_forms);
    assert_eq!(
        pools(&snap, "Wildshape"),
        [(2, Some(2))],
        "its own sheet usage"
    );
}

#[test]
fn an_imported_aurora_2024_druid_gets_the_bundled_2024_wild_shape() {
    let e = imported();
    let ours = wild_shape(bundled(), Ruleset::Dnd2024, DRUID_2024, 4);
    let s = druid(e, Ruleset::Dnd2024, AURORA_DRUID_2024, 1);
    assert!(
        e.derive(&s).wild_shape.is_none(),
        "no Wild Shape at level 1"
    );

    let s = druid(e, Ruleset::Dnd2024, AURORA_DRUID_2024, 4);
    let snap = e.derive(&s);
    let ws = snap.wild_shape.clone().expect("wild shape");
    assert_eq!(
        (ws.max_forms, ws.max_cr.as_str(), ws.fly_allowed),
        (6, "1/2", false)
    );
    assert!(!ws.unlimited_forms && ws.swim_allowed);
    assert_eq!((ws.duration_hours, ws.temp_hp), (2, 4));
    assert_eq!(
        names(&ws),
        names(&ours),
        "the same forms as the bundled druid"
    );
    // the bundled resource, read from the bundled class table, and no second pool from the sheet
    assert_eq!(pools(&snap, "Wild Shape"), [(2, Some(1))]);
    let wolf = ws.options.iter().find(|o| o.name == "Wolf").expect("wolf");
    let s = commands::set_wild_shape_forms(e, &s, std::slice::from_ref(&wolf.id))
        .expect("learn")
        .state;
    assert_eq!(e.derive(&s).wild_shape.unwrap().known.len(), 1);
}

#[test]
fn the_2024_srd_druid_is_unchanged_beside_imported_druids() {
    for e in [bundled(), imported()] {
        let ws = wild_shape(e, Ruleset::Dnd2024, DRUID_2024, 2);
        assert_eq!(
            (ws.max_forms, ws.max_cr.as_str(), ws.fly_allowed),
            (4, "1/4", false)
        );
        assert!(!ws.unlimited_forms && ws.swim_allowed);
        assert_eq!((ws.duration_hours, ws.temp_hp), (1, 2));
        assert!(
            ws.options.iter().any(|o| o.swimming),
            "swimming forms stay allowed"
        );
    }
}
