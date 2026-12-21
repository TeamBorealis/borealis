//! Model, catalogue, grid maths and built-in layout tests (spec §5, §6, §8, §10, §20 "Unit").

use std::collections::HashSet;

use super::*;
use crate::Paper;

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.01
}

#[test]
fn letter_grid_matches_the_spec_table() {
    let g = GridGeometry::for_paper(Paper::Letter);
    assert!(close(g.col_pitch, 44.5), "pitch {}", g.col_pitch);
    assert!(close(g.column_width(), 38.5));
    assert!(close(g.row_pitch, 12.0));
    let all = g.cell_rect(0, 0, 12, 58);
    assert!(close(all.x, 42.0) && close(all.y, 40.0));
    assert!(close(all.x + all.w, 570.0), "end {}", all.x + all.w);
    assert!(close(all.y + all.h, 736.0 - GUTTER_PT));
    let b = g.cell_rect(4, 5, 8, 6);
    assert!(close(b.x, 42.0 + 4.0 * 44.5) && close(b.w, 8.0 * 44.5 - 6.0));
    assert!(close(b.y, 40.0 + 60.0) && close(b.h, 66.0));
}

#[test]
fn a4_grid_has_narrower_taller_cells() {
    let g = GridGeometry::for_paper(Paper::A4);
    assert!((g.col_pitch - 43.1).abs() < 0.05, "pitch {}", g.col_pitch);
    assert!((g.column_width() - 37.1).abs() < 0.05);
    assert!(close(g.row_pitch, 13.0));
    let all = g.cell_rect(0, 0, 12, 58);
    assert!(close(all.x + all.w, 553.0) && close(all.y + all.h, 794.0 - GUTTER_PT));
    let letter = GridGeometry::for_paper(Paper::Letter);
    assert!(g.column_width() < letter.column_width() && g.row_pitch > letter.row_pitch);
}

#[test]
fn cell_at_finds_the_cell_under_a_point_and_nothing_outside() {
    let g = GridGeometry::for_paper(Paper::Letter);
    assert_eq!(g.cell_at(42.0, 40.0), Some((0, 0)));
    assert_eq!(
        g.cell_at(42.0 + 44.5 * 5.0 + 1.0, 40.0 + 12.0 * 7.0 + 1.0),
        Some((5, 7))
    );
    assert_eq!(g.cell_at(569.9, 735.9), Some((11, 57)));
    assert_eq!(g.cell_at(41.0, 100.0), None);
    assert_eq!(g.cell_at(300.0, 737.0), None);
}

#[test]
fn catalogue_ids_are_unique_and_sizes_respect_floor_and_grid() {
    let mut kinds = HashSet::new();
    for k in CATALOGUE {
        assert!(kinds.insert(k.id), "duplicate kind {}", k.id);
        assert!(!k.arrangements.is_empty(), "{} has no arrangement", k.id);
        let mut arrs = HashSet::new();
        for a in k.arrangements {
            assert!(
                arrs.insert(a.id),
                "{}: duplicate arrangement {}",
                k.id,
                a.id
            );
            let (w, h) = (u32::from(a.w), u32::from(a.h));
            assert!(
                w >= BLOCK_FLOOR && h >= BLOCK_FLOOR,
                "{}/{} under the floor",
                k.id,
                a.id
            );
            assert!(
                w <= GRID_COLUMNS && h <= GRID_ROWS,
                "{}/{} outside the grid",
                k.id,
                a.id
            );
        }
        assert_eq!(block_kind(k.id), Some(k));
    }
    assert_eq!(block_kind("crystal-ball"), None);
}

#[test]
fn core_kinds_are_the_spec_list() {
    let core: HashSet<&str> = CATALOGUE.iter().filter(|k| k.core).map(|k| k.id).collect();
    let spec: HashSet<&str> = [
        "header",
        "abilities",
        "skills",
        "vitals",
        "attacks",
        "features",
        "spells",
        "slots",
        "equipment",
    ]
    .into_iter()
    .collect();
    assert_eq!(core, spec);
}

#[test]
fn the_twelve_classic_arrangements_exist() {
    let with_classic: HashSet<&str> = CATALOGUE
        .iter()
        .filter(|k| k.arrangements.iter().any(Arrangement::is_classic))
        .map(|k| k.id)
        .collect();
    let spec: HashSet<&str> = [
        "header",
        "abilities",
        "stats",
        "saves",
        "skills",
        "passives",
        "vitals",
        "attacks",
        "equipment",
        "personality",
        "slots",
        "spells",
    ]
    .into_iter()
    .collect();
    assert_eq!(with_classic, spec);
    // A Classic arrangement is never a kind's default.
    assert!(CATALOGUE
        .iter()
        .all(|k| !k.default_arrangement().is_classic()));
}

#[test]
fn frames_parse_their_own_ids_only() {
    for f in [Frame::Open, Frame::Card, Frame::Line, Frame::Classic] {
        assert_eq!(Frame::parse(f.id()), Some(f));
    }
    assert_eq!(Frame::parse("scroll"), None);
}

#[test]
fn every_builtin_loads_without_any_problem() {
    let all = builtin_layouts();
    assert_eq!(all.len(), 5, "a built-in failed to load");
    let mut ids = HashSet::new();
    for l in &all {
        assert!(ids.insert(l.id.clone()), "duplicate built-in id {}", l.id);
        assert!(is_builtin_id(&l.id));
        assert_eq!(check_layout(l), Ok(vec![]), "{} has problems", l.id);
        for (pi, page) in l.pages.iter().enumerate() {
            assert!(
                page.blocks.iter().any(|b| b.kind == "header"),
                "{} page {} has no header",
                l.id,
                pi + 1
            );
            for b in &page.blocks {
                let kind = b
                    .catalogue_kind()
                    .unwrap_or_else(|| panic!("{}: unknown kind {}", l.id, b.kind));
                if let Some(a) = &b.arrangement {
                    assert!(
                        kind.arrangement(a).is_some(),
                        "{}: {} has no arrangement {a}",
                        l.id,
                        b.kind
                    );
                }
                if let Some(f) = &b.frame {
                    assert!(Frame::parse(f).is_some(), "{}: unknown frame {f}", l.id);
                }
            }
        }
    }
}

#[test]
fn borealis_resolves_per_edition_and_classic_is_classic() {
    let y14 = builtin_for(BOREALIS_ID, LayoutEdition::Y2014).map(|l| l.id);
    let y24 = builtin_for(BOREALIS_ID, LayoutEdition::Y2024).map(|l| l.id);
    assert_eq!(y14.as_deref(), Some("builtin:borealis-2014"));
    assert_eq!(y24.as_deref(), Some("builtin:borealis-2024"));
    let classic = builtin_for(CLASSIC_ID, LayoutEdition::Any).expect("classic");
    assert!(is_classic(&classic));
    // character, details, spells, and the companion page (#109: printed only with a companion)
    assert_eq!(classic.pages.len(), 4);
    let last = classic.pages.last().expect("pages");
    assert_eq!(last.print, PrintRule::HasContent);
    assert!(last.blocks.iter().any(|b| b.kind == "companion"));
    assert!(builtin_layouts()
        .iter()
        .filter(|l| l.id != CLASSIC_ID)
        .all(|l| !is_classic(l)));
    assert!(builtin_for("builtin:nope", LayoutEdition::Any).is_none());
}

#[test]
fn only_the_blank_builtin_leaves_out_core_kinds() {
    let names = |l: &Layout| -> Vec<&str> { core_kinds_left_out(l).iter().map(|k| k.id).collect() };
    for l in builtin_layouts() {
        let out = names(&l);
        if l.id == "builtin:blank" {
            assert!(
                out.contains(&"slots") && !out.contains(&"header"),
                "{out:?}"
            );
        } else {
            // the Borealis layouts print the slots in their full spell table
            assert!(out.is_empty(), "{}: {out:?}", l.id);
        }
    }
    // a spell list by level shows no slots
    let mut by_level = builtin_for(BOREALIS_ID, LayoutEdition::Y2024).expect("borealis");
    for b in by_level.pages.iter_mut().flat_map(|p| &mut p.blocks) {
        if b.kind == "spells" {
            b.arrangement = Some("by-level".into());
        }
    }
    assert_eq!(names(&by_level), ["slots"]);
}

#[test]
fn borealis_pages_are_edition_paired_and_compact_is_one_page() {
    let y24 = builtin_for(BOREALIS_ID, LayoutEdition::Y2024).expect("2024");
    let y14 = builtin_for(BOREALIS_ID, LayoutEdition::Y2014).expect("2014");
    assert_eq!(y24.edition, LayoutEdition::Y2024);
    assert_eq!(y14.edition, LayoutEdition::Y2014);
    let roles = |l: &Layout| l.pages.iter().map(|p| p.role).collect::<Vec<_>>();
    assert_eq!(
        roles(&y24),
        [
            PageRole::Core,
            PageRole::Features,
            PageRole::Spells,
            PageRole::Story,
            PageRole::Story
        ]
    );
    assert_eq!(
        roles(&y14),
        [
            PageRole::Core,
            PageRole::Features,
            PageRole::Spells,
            PageRole::Inventory,
            PageRole::Story
        ]
    );
    // The companion stat block has its own page, printed only for a character with one.
    for l in [&y24, &y14] {
        let last = l.pages.last().expect("pages");
        assert_eq!(last.print, PrintRule::HasContent);
        assert!(last.blocks.iter().any(|b| b.kind == "companion"));
    }
    let compact = builtin_for("builtin:compact", LayoutEdition::Any).expect("compact");
    // one page, and a second only for a character with a companion (#109)
    assert_eq!(compact.pages.len(), 2);
    assert_eq!(compact.pages[1].print, PrintRule::HasContent);
    assert!(compact.pages[1]
        .blocks
        .iter()
        .all(|b| matches!(b.kind.as_str(), "header" | "companion")));
    assert!(close(compact.text.min, 5.8));
}

#[test]
fn every_builtin_round_trips_through_json() {
    for l in builtin_layouts() {
        let again = parse_layout(l.to_json().as_bytes()).expect("reload").layout;
        assert_eq!(again, l, "{} changed in a round trip", l.id);
        assert!(l.to_json().ends_with("}\n"));
    }
}

const WITH_UNKNOWN_KEYS: &str = r#"{
  "format": "borealis.sheet-layout", "version": 1, "id": "u1", "name": "Mine",
  "futureLayoutKey": {"a": [1, 2]},
  "text": {"base": 8, "min": 6, "futureText": true},
  "pages": [{
    "id": "p1", "role": "core", "futurePageKey": "x",
    "blocks": [
      {"id": "a", "kind": "skills", "x": 0, "y": 0, "w": 6, "h": 11, "arrangement": "two-columns",
       "options": {"sort": "ability", "future": 3}, "fit": {"shrink": true, "min": 6.5, "futureFit": 1},
       "frame": "line", "title": null, "whenEmpty": "blank", "futureBlockKey": [true]},
      {"id": "b", "kind": "hologram", "x": 6, "y": 0, "w": 2, "h": 2, "arrangement": "spinning"},
      {"id": "c", "kind": "notes", "x": 8, "y": 0, "w": 4, "h": 3, "title": "Session notes"}
    ]
  }]
}"#;

#[test]
fn unknown_keys_and_kinds_survive_a_round_trip() {
    let first = parse_layout(WITH_UNKNOWN_KEYS.as_bytes()).expect("loads");
    assert!(first.problems.is_empty(), "{:?}", first.problems);
    let json = first.layout.to_json();
    for key in [
        "futureLayoutKey",
        "futureText",
        "futurePageKey",
        "futureFit",
        "futureBlockKey",
        "hologram",
        "spinning",
    ] {
        assert!(json.contains(key), "{key} was dropped:\n{json}");
    }
    let second = parse_layout(json.as_bytes()).expect("reloads").layout;
    assert_eq!(second, first.layout);
}

#[test]
fn title_distinguishes_absent_hidden_and_custom() {
    let l = parse_layout(WITH_UNKNOWN_KEYS.as_bytes())
        .expect("loads")
        .layout;
    let blocks = &l.pages[0].blocks;
    assert_eq!(blocks[0].title, Some(None));
    assert_eq!(blocks[0].effective_title(), None);
    assert_eq!(blocks[2].effective_title(), Some("Session notes"));
    let json = l.to_json();
    assert!(json.contains("\"title\": null"), "{json}");
    let mut plain = blocks[2].clone();
    plain.title = None;
    assert_eq!(plain.effective_title(), Some("Notes"));
}

#[test]
fn effective_values_fall_back_to_the_kind_defaults() {
    let l = parse_layout(WITH_UNKNOWN_KEYS.as_bytes())
        .expect("loads")
        .layout;
    let [skills, unknown, notes] = &l.pages[0].blocks[..] else {
        panic!("three blocks")
    };
    assert_eq!(skills.effective_arrangement(), Some("two-columns"));
    assert_eq!(skills.effective_frame(), Frame::Line);
    assert_eq!(unknown.catalogue_kind(), None);
    assert_eq!(unknown.effective_arrangement(), None);
    assert_eq!(notes.effective_arrangement(), Some("lines"));
    let mut odd = notes.clone();
    odd.arrangement = Some("future".into());
    odd.frame = Some("scroll".into());
    assert_eq!(odd.effective_arrangement(), Some("lines"));
    assert_eq!(odd.effective_frame(), Frame::Open);
}

#[test]
fn the_catalogue_json_has_the_editor_shape_and_every_comfortable_size() {
    let v: serde_json::Value = serde_json::from_str(&catalogue_json()).expect("json");
    let kinds = v["kinds"].as_array().expect("kinds");
    assert_eq!(kinds.len(), CATALOGUE.len());
    for (k, j) in CATALOGUE.iter().zip(kinds) {
        assert_eq!(j["id"], k.id);
        assert_eq!(j["group"], group_id(k.group));
        assert_eq!(j["fit"], fit_id(k.fit));
        assert_eq!(j["frame"], k.frame.id());
        assert_eq!(j["title"].as_str(), k.title);
        let arr = j["arrangements"].as_array().expect("arrangements");
        assert_eq!(arr.len(), k.arrangements.len(), "{}", k.id);
        for (a, ja) in k.arrangements.iter().zip(arr) {
            assert_eq!(ja["id"], a.id);
            assert_eq!(ja["name"], a.name);
            assert_eq!(ja["w"], a.w);
            assert_eq!(ja["h"], a.h);
            assert_eq!(ja["classic"], a.is_classic());
        }
    }
    let g = &v["grid"];
    assert_eq!(g["columns"], GRID_COLUMNS);
    assert_eq!(g["rows"], GRID_ROWS);
    assert_eq!(g["floor"], BLOCK_FLOOR);
    assert_eq!(g["textFloor"], 5.5);
    assert_eq!(g["textWarn"], 6.0);
    assert_eq!(g["baseRange"], serde_json::json!([6.0, 10.0]));
    assert_eq!(g["minRange"], serde_json::json!([5.5, 8.0]));
    assert!(catalogue_json().ends_with("}\n"));
}
