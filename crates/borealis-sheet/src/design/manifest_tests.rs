//! The build-time manifest test (§9.3): every compiled-in manifest follows the rules, and each rule
//! rejects what it should. Plus the art library's integrity.

use super::catalogue::{designs, list_designs, parse_all, SOURCES};
use super::manifest::{contrast, parse_hex, problems, DesignKind, Manifest};
use super::pieces::library;
use crate::pdf_draw::Seg;

fn manifests() -> Vec<Manifest> {
    let (ok, errors) = parse_all();
    assert!(errors.is_empty(), "{errors:?}");
    ok
}

#[test]
fn every_manifest_is_valid() {
    let all = manifests();
    assert_eq!(problems(&all, library()), Vec::<String>::new());
    assert_eq!(all.len(), 26);
    assert_eq!(designs().len(), 26, "every design resolves");
}

#[test]
fn every_manifest_file_is_compiled_in() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("designs");
    let mut files: Vec<String> = std::fs::read_dir(dir)
        .expect("designs dir")
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|n| n.ends_with(".design.json"))
        .collect();
    files.sort();
    let mut ids: Vec<String> = manifests()
        .iter()
        .map(|m| format!("{}.design.json", m.id))
        .collect();
    ids.sort();
    assert_eq!(files, ids);
    assert_eq!(SOURCES.len(), files.len());
}

/// Class designs with no subclass expansion: homebrew subclasses vary, so they keep the class design.
const WITHOUT_EXPANSIONS: [&str; 1] = ["class.gunslinger"];

#[test]
fn twelve_srd_classes_each_with_one_expansion_and_the_gunslinger_with_none() {
    let all = manifests();
    let classes: Vec<&Manifest> = all.iter().filter(|m| m.kind == DesignKind::Class).collect();
    assert_eq!(classes.len(), 13);
    for c in classes {
        let exps = all
            .iter()
            .filter(|m| {
                m.kind == DesignKind::Expansion && m.extends.as_deref() == Some(c.id.as_str())
            })
            .count();
        let want = usize::from(!WITHOUT_EXPANSIONS.contains(&c.id.as_str()));
        assert_eq!(exps, want, "{}", c.id);
    }
}

#[test]
fn manifests_name_no_element_ids() {
    // S15: matching by name only; CS1: nothing but SRD names.
    for (name, src) in SOURCES {
        assert!(!src.contains("ID_") && !src.contains("Ids\""), "{name}");
    }
}

#[test]
fn every_accent_reaches_three_to_one_on_white() {
    for d in designs() {
        assert!(contrast(d.accent, [255; 3]) >= 3.0, "{}", d.id);
    }
}

fn wizard() -> serde_json::Value {
    serde_json::from_str(SOURCES.iter().find(|s| s.0 == "wizard").expect("wizard").1).expect("json")
}

fn evoker() -> serde_json::Value {
    serde_json::from_str(SOURCES.iter().find(|s| s.0 == "evoker").expect("evoker").1).expect("json")
}

/// Problems with the real manifests where one is replaced by `v`.
fn problems_with(v: serde_json::Value) -> Vec<String> {
    let changed: Manifest = match serde_json::from_value(v) {
        Ok(m) => m,
        Err(e) => return vec![format!("parse: {e}")],
    };
    let all: Vec<Manifest> = manifests()
        .into_iter()
        .map(|m| {
            if m.id == changed.id {
                changed.clone()
            } else {
                m
            }
        })
        .collect();
    problems(&all, library())
}

#[test]
fn an_expansion_overriding_anything_but_accent_sigil_ornament_fails() {
    let mut v = evoker();
    v["override"]["frame"] = "wizard.frame".into();
    assert!(problems_with(v).iter().any(|p| p.contains("not frame")));
    let mut v = evoker();
    v["art"] = serde_json::json!({ "band": "wizard.band" });
    assert!(!problems_with(v).is_empty());
    let mut v = evoker();
    v["ink"]["background"] = "wizard.background.ink".into();
    assert!(problems_with(v)
        .iter()
        .any(|p| p.contains("not background")));
    let mut v = evoker();
    v["extends"] = "class.artificer".into();
    assert!(problems_with(v)
        .iter()
        .any(|p| p.contains("not a class design")));
}

#[test]
fn a_class_design_must_define_all_nine_slots_both_colours_and_max_opacity() {
    for slot in [
        "frame",
        "corner",
        "band",
        "sigil",
        "mark",
        "ornament",
        "edges",
        "background",
        "texture",
    ] {
        let mut v = wizard();
        v["art"].as_object_mut().expect("art").remove(slot);
        assert!(problems_with(v).iter().any(|p| p.contains(slot)), "{slot}");
    }
    let mut v = wizard();
    v["colors"].as_object_mut().expect("colors").remove("wash");
    assert!(!problems_with(v).is_empty());
    let mut v = wizard();
    v.as_object_mut().expect("obj").remove("background");
    assert!(problems_with(v).iter().any(|p| p.contains("maxOpacity")));
    let mut v = wizard();
    v["art"]["frame"] = "wizard.nothing".into();
    assert!(problems_with(v)
        .iter()
        .any(|p| p.contains("not in the art library")));
}

#[test]
fn a_pale_accent_fails() {
    let mut v = wizard();
    v["colors"]["accent"] = "#C8C8C8".into();
    assert!(problems_with(v).iter().any(|p| p.contains("3:1")));
    let mut v = evoker();
    v["override"]["accent"] = "#F0D060".into();
    assert!(problems_with(v).iter().any(|p| p.contains("3:1")));
}

#[test]
fn element_ids_and_unknown_keys_do_not_parse() {
    let mut v = wizard();
    v["match"]["classIds"] = serde_json::json!(["ID_SOMETHING"]);
    assert!(problems_with(v)[0].starts_with("parse"));
    let mut v = wizard();
    v["script"] = "x".into();
    assert!(problems_with(v)[0].starts_with("parse"));
}

#[test]
fn hex_colours_parse() {
    assert_eq!(parse_hex("#34508A"), Some([0x34, 0x50, 0x8A]));
    assert_eq!(parse_hex("34508A"), None);
    assert_eq!(parse_hex("#3450"), None);
}

#[test]
fn pickers_list_general_then_each_class_with_its_expansion() {
    let list = list_designs();
    assert_eq!(list.len(), 26);
    assert_eq!(list[0].id, "general");
    assert_eq!(list[1].id, "class.barbarian");
    assert_eq!(list[2].id, "expansion.barbarian.berserker");
    assert_eq!(list[2].class_id.as_deref(), Some("class.barbarian"));
    assert_eq!(
        list.last().map(|d| d.id.as_str()),
        Some("expansion.wizard.evoker")
    );
    // Classes in name order: the Gunslinger (no expansions) sits between Fighter's Champion and Monk.
    let at = |id: &str| list.iter().position(|d| d.id == id).expect(id);
    assert_eq!(at("class.gunslinger"), at("expansion.fighter.champion") + 1);
    assert_eq!(at("class.monk"), at("class.gunslinger") + 1);
    let json = serde_json::to_string(&list[2]).expect("json");
    assert!(json.contains("\"kind\":\"expansion\"") && json.contains("\"classId\""));
}

#[test]
fn art_library_decodes_and_is_well_formed() {
    let lib = library();
    let names: Vec<&str> = lib.names().collect();
    assert!(names.len() > 300, "{}", names.len());
    for name in names {
        let p = lib.get(name).expect("piece");
        assert!(
            p.width > 0.0 && p.height > 0.0 && p.nominal_scale > 0.0,
            "{name}"
        );
        for it in &p.items {
            assert!(matches!(it.segs.first(), Some(Seg::Move(..))), "{name}");
            assert!(it.alpha > 0.0 && it.alpha <= 1.0, "{name}");
            for s in it.segs.iter() {
                let ok = match *s {
                    Seg::Move(x, y) | Seg::Line(x, y) => x.is_finite() && y.is_finite(),
                    Seg::Cubic(a, b, c, d, x, y) => {
                        [a, b, c, d, x, y].iter().all(|v| v.is_finite())
                    }
                    Seg::Close => true,
                };
                assert!(ok, "{name}");
            }
            if let Some(w) = it.stroke {
                // Page-sized pieces are drawn at 1 pt/unit; fixed pieces at their nominal scale.
                assert!(
                    w * p.nominal_scale >= 0.29,
                    "{name}: {w} units at {}",
                    p.nominal_scale
                );
            }
        }
    }
}

#[test]
fn edge_details_appear_from_the_corners_inward() {
    let lib = library();
    for d in designs().iter().filter(|d| d.kind != DesignKind::Expansion) {
        for ink in [false, true] {
            for paper in ["letter", "a4"] {
                let base = d.slots(ink).edges.clone().expect("edges");
                let p = lib.get(&format!("{base}.{paper}")).expect("edges piece");
                let (w, h) = (p.width, p.height);
                let dist = |g: usize| {
                    let pts: Vec<(f32, f32)> = p
                        .items
                        .iter()
                        .filter(|i| usize::from(i.group) == g)
                        .flat_map(|i| i.segs.iter())
                        .filter_map(|s| match *s {
                            Seg::Move(x, y) | Seg::Line(x, y) | Seg::Cubic(_, _, _, _, x, y) => {
                                Some((x, y))
                            }
                            Seg::Close => None,
                        })
                        .collect();
                    // The detail's centre: the middle of its bounding box.
                    let (x0, y0, x1, y1) = pts.iter().fold(
                        (
                            f32::INFINITY,
                            f32::INFINITY,
                            f32::NEG_INFINITY,
                            f32::NEG_INFINITY,
                        ),
                        |b, q| (b.0.min(q.0), b.1.min(q.1), b.2.max(q.0), b.3.max(q.1)),
                    );
                    let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
                    [(0.0, 0.0), (w, 0.0), (0.0, h), (w, h)]
                        .iter()
                        .map(|(x, y)| ((cx - x) * (cx - x) + (cy - y) * (cy - y)).sqrt())
                        .fold(f32::INFINITY, f32::min)
                };
                let n = p.groups();
                assert!(n >= 8, "{} {paper}: {n} edge details", d.id);
                for g in 1..n {
                    assert!(
                        dist(g) + 4.0 >= dist(g - 1),
                        "{} {paper} ink={ink}: rank {g}",
                        d.id
                    );
                }
            }
        }
    }
}
