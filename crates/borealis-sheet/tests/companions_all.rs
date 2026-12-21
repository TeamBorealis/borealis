//! GitHub #109: the sheet prints every companion the character has, the granted one first
//! (user decisions, 2026-12-21):
//! - stacked: each companion's stat block with its own picture, one after another in the
//!   Companion block; a stat block is never split across pages, and the block continues onto
//!   extra pages when they do not fit;
//! - Borealis 2014/2024 keep their companion page; Classic gets a black-and-white Companion
//!   page at its end and Compact a second page, each only when the character has a companion;
//!   Blank stays empty (Companion is in Add block).

mod common;

use borealis_character::{Character, Portrait};
use borealis_engine::CharacterSnapshot;
use borealis_sheet::sheet_layout::{builtin_for, Layout, LayoutEdition, BOREALIS_ID, CLASSIC_ID};
use borealis_sheet::{
    render_pdf_composed, CompanionEntry, CompanionSheet, CompanionSkillLine, PrintedCompanion,
    SheetContent, SheetEdition, SheetLook, SheetOptions,
};
use lopdf::Document;

const COMPACT_ID: &str = "builtin:compact";
const BLANK_ID: &str = "builtin:blank";

/// A companion whose every line carries its `tag`, so a page's text shows whose block it holds.
fn creature(tag: &str, entries: usize) -> CompanionSheet {
    let entry = |kind: &str, i: usize| CompanionEntry {
        name: format!("{tag}{kind}{i}"),
        text: format!("{tag} does something useful on its turn, so that the text wraps. ")
            .repeat(4),
    };
    CompanionSheet {
        creature: format!("{tag} Beast"),
        name: format!("{tag}name"),
        build: "Medium beast, unaligned".into(),
        armor_class: "13".into(),
        hit_points: "11".into(),
        initiative: 2,
        proficiency: 2,
        challenge: "1/4".into(),
        speed: 40,
        other_speeds: [0, 30, 0, 0],
        abilities: [12, 15, 12, 3, 12, 6],
        skills: vec![CompanionSkillLine {
            name: "Perception".into(),
            ability: "WIS".into(),
            bonus: 3,
        }],
        passive_perception: 13,
        saves: Vec::new(),
        defenses: Vec::new(),
        senses: "Darkvision 60 ft.".into(),
        languages: format!("{tag}speech"),
        traits: (0..entries).map(|i| entry("trait", i)).collect(),
        actions: (0..entries).map(|i| entry("act", i)).collect(),
        reactions: Vec::new(),
    }
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn base64(data: &[u8]) -> String {
    let mut out = String::new();
    for ch in data.chunks(3) {
        let n = ch
            .iter()
            .enumerate()
            .fold(0u32, |a, (i, b)| a | (u32::from(*b) << (16 - 8 * i)));
        for i in 0..4 {
            out.push(if i <= ch.len() {
                char::from(B64[((n >> (18 - 6 * i)) & 63) as usize])
            } else {
                '='
            });
        }
    }
    out
}

/// A small PNG of one colour, generated here.
fn png(shade: u8) -> Portrait {
    let (w, h) = (20u32, 24u32);
    let mut out = Vec::new();
    let mut enc = png::Encoder::new(&mut out, w, h);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    let mut writer = enc.write_header().unwrap();
    writer
        .write_image_data(&vec![shade; (w * h * 3) as usize])
        .unwrap();
    drop(writer);
    Portrait {
        file_name: "companion.png".into(),
        data_base64: base64(&out),
    }
}

fn companion(tag: &str, entries: usize, picture: Option<u8>) -> PrintedCompanion {
    PrintedCompanion {
        sheet: Some(creature(tag, entries)),
        portrait: picture.map(png),
    }
}

fn content(companions: Vec<PrintedCompanion>) -> SheetContent {
    SheetContent {
        companions,
        ..SheetContent::default()
    }
}

fn options(y2024: bool) -> SheetOptions {
    SheetOptions {
        edition: if y2024 {
            SheetEdition::Y2024
        } else {
            SheetEdition::Y2014
        },
        form_fillable: false,
        ..SheetOptions::default()
    }
}

fn layout(id: &str, y2024: bool) -> Layout {
    let ed = if y2024 {
        LayoutEdition::Y2024
    } else {
        LayoutEdition::Y2014
    };
    builtin_for(id, ed).expect("built-in layout")
}

/// Each page's text.
fn pages(pdf: &[u8]) -> Vec<String> {
    let doc = Document::load_mem(pdf).expect("parses");
    doc.get_pages()
        .keys()
        .map(|p| doc.extract_text(&[*p]).unwrap_or_default())
        .collect()
}

fn render(
    hero: &(Character, CharacterSnapshot),
    y2024: bool,
    id: &str,
    companions: Vec<PrintedCompanion>,
) -> Vec<String> {
    let pdf = render_pdf_composed(
        &hero.0,
        &hero.1,
        &options(y2024),
        &content(companions),
        &layout(id, y2024),
        &SheetLook::default(),
    )
    .expect("pdf");
    pages(&pdf)
}

/// The pages that print any line of the companion tagged `tag`.
fn pages_of(pages: &[String], tag: &str) -> Vec<usize> {
    (0..pages.len())
        .filter(|&i| pages[i].contains(tag))
        .collect()
}

#[test]
fn every_companion_prints_the_granted_one_first_in_every_designed_layout() {
    for (y2024, hero) in [
        (false, common::wizard_2014()),
        (true, common::wizard_2024()),
    ] {
        for id in [BOREALIS_ID, CLASSIC_ID, COMPACT_ID] {
            let all = render(
                &hero,
                y2024,
                id,
                vec![companion("Zqa", 1, None), companion("Zqb", 1, None)],
            );
            let text = all.join("\n");
            let (a, b) = (text.find("Zqa Beast"), text.find("Zqb Beast"));
            assert!(a.is_some() && b.is_some(), "{id} {y2024}: both companions");
            assert!(a < b, "{id} {y2024}: the granted companion first");
            for want in ["Zqatrait0", "Zqaact0", "Zqbtrait0", "Zqbact0", "Zqbspeech"] {
                assert!(text.contains(want), "{id} {y2024}: missing {want}");
            }
        }
    }
}

#[test]
fn a_stat_block_is_never_split_across_pages() {
    let hero = common::wizard_2024();
    // Five stat blocks of this size do not fit one page: the block continues on another page, and
    // each stat block prints whole on one page.
    let tags = ["Zqa", "Zqb", "Zqc", "Zqd", "Zqe"];
    for id in [BOREALIS_ID, CLASSIC_ID, COMPACT_ID] {
        let all = render(
            &hero,
            true,
            id,
            tags.iter().map(|t| companion(t, 3, None)).collect(),
        );
        let mut seen = Vec::new();
        for tag in tags {
            let on = pages_of(&all, tag);
            assert_eq!(on.len(), 1, "{id}: {tag} split over pages {on:?}");
            seen.push(on[0]);
        }
        assert!(
            seen.windows(2).all(|w| w[0] <= w[1]),
            "{id}: in order {seen:?}"
        );
        assert!(
            seen.first() < seen.last(),
            "{id}: continues on another page"
        );
    }
}

#[test]
fn a_stat_block_longer_than_a_page_still_prints_every_entry() {
    let hero = common::wizard_2024();
    let all = render(
        &hero,
        true,
        BOREALIS_ID,
        vec![companion("Zqa", 1, None), companion("Zqlong", 16, None)],
    )
    .join("\n");
    for i in 0..16 {
        assert!(
            all.contains(&format!("Zqlongtrait{i}")),
            "trait {i} dropped"
        );
        assert!(all.contains(&format!("Zqlongact{i}")), "action {i} dropped");
    }
}

#[test]
fn compact_and_classic_add_a_companion_page_only_with_a_companion() {
    for (y2024, hero) in [
        (false, common::wizard_2014()),
        (true, common::wizard_2024()),
    ] {
        for id in [COMPACT_ID, CLASSIC_ID] {
            let none = render(&hero, y2024, id, Vec::new());
            let one = render(&hero, y2024, id, vec![companion("Zqa", 1, None)]);
            assert_eq!(one.len(), none.len() + 1, "{id} {y2024}: one more page");
            assert!(!none.join("\n").contains("Passive Perception 13"), "{id}");
            // the new page holds the stat block (a continuation page of the spells may follow it)
            // (Classic captions its frame with the creature's name in capitals)
            let on = pages_of(&one, "Zqaspeech");
            assert_eq!(on.len(), 1, "{id} {y2024}: on one page {on:?}");
            assert!(on[0] > 0, "{id} {y2024}: not on the first page");
            // A portrait with no stat block adds no page.
            let picture_only = PrintedCompanion {
                sheet: None,
                portrait: Some(png(90)),
            };
            assert_eq!(
                render(&hero, y2024, id, vec![picture_only]).len(),
                none.len(),
                "{id} {y2024}: a picture alone adds no page"
            );
        }
    }
}

#[test]
fn blank_prints_no_companion() {
    let hero = common::wizard_2024();
    let none = render(&hero, true, BLANK_ID, Vec::new());
    let all = render(&hero, true, BLANK_ID, vec![companion("Zqa", 1, None)]);
    assert_eq!(all.len(), none.len());
    assert!(!all.join("\n").contains("Zqa Beast"));
}

#[test]
fn each_companion_prints_its_own_picture() {
    let hero = common::wizard_2024();
    let pdf = render_pdf_composed(
        &hero.0,
        &hero.1,
        &options(true),
        &content(vec![
            companion("Zqa", 1, Some(40)),
            companion("Zqb", 1, None),
            companion("Zqc", 1, Some(200)),
        ]),
        &layout(BOREALIS_ID, true),
        &SheetLook::default(),
    )
    .expect("pdf");
    let doc = Document::load_mem(&pdf).expect("parses");
    let images = doc
        .objects
        .values()
        .filter_map(|o| o.as_stream().ok())
        .filter(|s| {
            s.dict
                .get(b"Subtype")
                .and_then(lopdf::Object::as_name)
                .is_ok_and(|n| n == b"Image")
        })
        .count();
    assert_eq!(images, 2, "two pictures, one per companion that has one");
}

/// How long one render may take before the test calls it a hang.
const RENDER_LIMIT: std::time::Duration = std::time::Duration::from_secs(240);

#[test]
fn a_stat_block_taller_than_a_continuation_column_still_prints() {
    // A stat block that reaches the continuation pages and is taller than their column, behind
    // the "(continued from page N)" heading, goes in and splits: it never loops page after page.
    for (y2024, hero) in [
        (false, common::wizard_2014()),
        (true, common::wizard_2024()),
    ] {
        for id in [BOREALIS_ID, CLASSIC_ID, COMPACT_ID] {
            for entries in [7, 12] {
                let (tx, rx) = std::sync::mpsc::channel();
                let hero = hero.clone();
                std::thread::spawn(move || {
                    // the first one splits into the block's last column, so the tall one goes on
                    // to the continuation pages
                    let list = vec![
                        companion("Zqa", entries, None),
                        companion("Zqtall", entries, Some(40)),
                        companion("Zqend", 1, None),
                    ];
                    let _ = tx.send(render(&hero, y2024, id, list).join("\n"));
                });
                let all = rx
                    .recv_timeout(RENDER_LIMIT)
                    .unwrap_or_else(|_| panic!("{id} {y2024} {entries}: the render never ends"));
                for i in 0..entries {
                    assert!(
                        all.contains(&format!("Zqtalltrait{i}")),
                        "{id} {entries}: trait {i}"
                    );
                    assert!(
                        all.contains(&format!("Zqtallact{i}")),
                        "{id} {entries}: action {i}"
                    );
                }
                assert!(
                    all.contains("Zqendspeech"),
                    "{id} {y2024} {entries}: the last one"
                );
            }
        }
    }
}
