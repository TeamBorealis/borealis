//! Unit tests of the composer, and the parity of the built-in Borealis layouts with the
//! fixed-page renderer.

use super::*;
use crate::model_fixtures as fx;
use crate::model_types::SpellFactsMap;
use crate::pdf_form::FieldKind;
use crate::sheet_layout::{
    builtin_for, Block, LayoutEdition, LayoutPage, PageRole, PrintRule, BOREALIS_ID,
};
use crate::sheet_render::layout_options;
use crate::SheetOptions;
use serde_json::{json, Map};
use std::collections::{BTreeMap, BTreeSet};

pub(super) type Fixture = (
    borealis_character::Character,
    borealis_engine::CharacterSnapshot,
);

pub(super) fn data(pair: &Fixture) -> SheetData {
    crate::sheet_data(&pair.0, &pair.1, &SpellFactsMap::new())
}

pub(super) fn options() -> SheetOptions {
    SheetOptions::default()
}

pub(super) fn compose_opts(o: &SheetOptions) -> ComposeOptions {
    ComposeOptions {
        lopts: layout_options(o),
        pages: o.pages,
        include_unprepared: o.include_non_prepared_spells,
        legacy_spellcasting: o.legacy_spellcasting,
        art: None,
    }
}

pub(super) fn borealis(d: &SheetData) -> Layout {
    let ed = match d.edition {
        crate::model_types::Edition::Dnd2014 => LayoutEdition::Y2014,
        crate::model_types::Edition::Dnd2024 => LayoutEdition::Y2024,
    };
    builtin_for(BOREALIS_ID, ed).expect("built-in layout")
}

/// The composer's pages with footers.
pub(super) fn new_pages(d: &SheetData, o: &SheetOptions, layout: &Layout) -> Composed {
    let mut c = compose(d, layout, &compose_opts(o));
    let g = crate::layout::Grid::new(o.paper);
    crate::layout::footers(&mut c.pages, &g, d, o.theme == crate::SheetTheme::Ink);
    c
}

/// A field name without its page suffix (`@2`) or dedupe suffix (`.2`).
pub(super) fn base_name(name: &str) -> String {
    let n = name.split('@').next().unwrap_or(name);
    match n.rsplit_once('.') {
        Some((head, tail)) if tail.chars().all(|c| c.is_ascii_digit()) && name.contains('@') => {
            head.to_string()
        }
        _ => n.to_string(),
    }
}

/// What a set of pages shows: valued fields, field families and words.
#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
pub(super) struct Shown {
    /// Distinct values of each valued field, in page order.
    pub fields: BTreeMap<String, Vec<String>>,
    pub names: BTreeSet<String>,
    pub words: BTreeSet<String>,
}

/// Phrases of navigation notes, which differ between the renderers by design.
/// ("Features & gear (continued)" became "Features & traits (continued from page 2)").
const MARKER_WORDS: &[&str] = &[
    "continued",
    "page",
    "more",
    "full",
    "text",
    "printed",
    "moved",
    "here",
    "from",
    "next",
    "pages",
    "the",
    "gear",
    "details",
    "cont",
];

fn add_words(out: &mut BTreeSet<String>, text: &str) {
    for w in text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.chars().count() >= 3)
    {
        let w = w.to_lowercase();
        if !MARKER_WORDS.contains(&w.as_str()) {
            out.insert(w);
        }
    }
}

pub(super) fn shown(pages: &[PdfPage]) -> Shown {
    let mut out = Shown::default();
    for p in pages {
        // Open marked-content: Some(text) for a leaf with its actual text (its glyph ops skipped).
        let mut stack: Vec<Option<bool>> = Vec::new();
        let mut run = String::new();
        for op in &p.ops {
            match op {
                PageOp::Leaf { actual, .. } => {
                    if let Some(t) = actual {
                        add_words(&mut out.words, t);
                    }
                    stack.push(Some(actual.is_some()));
                }
                PageOp::BeginArtifact => stack.push(None),
                PageOp::EndMarked => {
                    add_words(&mut out.words, &run);
                    run.clear();
                    stack.pop();
                }
                PageOp::Text { text, .. } => {
                    let skip = stack.contains(&Some(true));
                    let artifact = stack.iter().any(Option::is_none);
                    if !skip && !artifact {
                        add_words(&mut out.words, text);
                    }
                }
                // The page-1 previews show as many rows as their box holds (the full lists are
                // on their own pages), so they are not compared.
                PageOp::Field(f) if f.name.starts_with("summary.") => {}
                PageOp::Field(f) => {
                    let name = base_name(&f.name);
                    if let FieldKind::Text(t) = &f.kind {
                        if !t.value.trim().is_empty() {
                            let v = out.fields.entry(name.clone()).or_default();
                            let value = t.value.trim().to_string();
                            if !v.contains(&value) {
                                v.push(value);
                            }
                            if !t.value.ends_with('\u{2026}') {
                                add_words(&mut out.words, &t.value);
                            }
                        }
                    }
                    out.names.insert(name);
                }
                _ => {}
            }
        }
    }
    merge_dedupe_suffixes(&mut out);
    out
}

/// Fold `name.N` (an id made unique on one page) into `name` when that field exists too.
fn merge_dedupe_suffixes(s: &mut Shown) {
    let names: Vec<String> = s.names.iter().cloned().collect();
    for n in names {
        let Some((head, tail)) = n.rsplit_once('.') else {
            continue;
        };
        if !tail.chars().all(|c| c.is_ascii_digit()) || !s.names.contains(head) {
            continue;
        }
        s.names.remove(&n);
        if let Some(vals) = s.fields.remove(&n) {
            let into = s.fields.entry(head.to_string()).or_default();
            into.extend(vals);
        }
    }
}

/// The words of a field's values (a summary repeats words of the full text it stands for).
fn word_set(values: &[String]) -> BTreeSet<String> {
    values
        .iter()
        .flat_map(|v| v.split(|c: char| !c.is_alphanumeric()))
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect()
}

fn squash(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Values match: the same words (a text split across pages), or a value cut with an ellipsis
/// matching the start of the other.
fn same_values(a: &[String], b: &[String]) -> bool {
    if a.len() == 1 && b.len() == 1 {
        return same_value(&a[0], &b[0]);
    }
    word_set(a) == word_set(b)
}

fn same_value(a: &str, b: &str) -> bool {
    let (a, b) = (squash(a), squash(b));
    let stem = |s: &str| s.trim_end_matches('\u{2026}').to_string();
    if a.ends_with('\u{2026}') || b.ends_with('\u{2026}') {
        let (sa, sb) = (stem(&a), stem(&b));
        return sa.starts_with(&sb) || sb.starts_with(&sa);
    }
    a == b
}

/// Differences between what the old renderer and the composer show, both ways.
pub(super) fn differences(old: &Shown, new: &Shown) -> Vec<String> {
    let mut out = Vec::new();
    for (k, v) in &old.fields {
        match new.fields.get(k) {
            Some(nv) if same_values(v, nv) => {}
            Some(nv) => out.push(format!("field {k}: {v:?} became {nv:?}")),
            None => out.push(format!("field {k} = {v:?} missing")),
        }
    }
    for k in new.fields.keys().filter(|k| !old.fields.contains_key(*k)) {
        out.push(format!("extra valued field {k}"));
    }
    for n in old.names.difference(&new.names) {
        out.push(format!("field name {n} missing"));
    }
    for n in new.names.difference(&old.names) {
        out.push(format!("extra field name {n}"));
    }
    for w in old.words.difference(&new.words) {
        out.push(format!("word {w:?} missing"));
    }
    // The composer never cuts a value (spec §7 rule 11): the words of a value today's renderer
    // cut with an ellipsis may show only on the composed sheet.
    let uncut: BTreeSet<String> = old
        .fields
        .iter()
        .filter(|(_, v)| v.iter().any(|s| s.ends_with('\u{2026}')))
        .filter_map(|(k, _)| new.fields.get(k))
        .flat_map(|v| word_set(v))
        .collect();
    for w in new.words.difference(&old.words) {
        if !uncut.contains(w) {
            out.push(format!("extra word {w:?}"));
        }
    }
    out
}

/// The sheet models the parity test covers.
pub(super) fn fixtures() -> Vec<(&'static str, SheetData)> {
    fixtures_from(|pair| pair)
}

/// The fixtures as 1.5's fixed pages saw them: those printed no `<sheet usage>` or `action` tag
/// (#129 added it in 1.6.1), so the parity guard compares feature text without it.
fn untagged_fixtures() -> Vec<(&'static str, SheetData)> {
    fixtures_from(without_usage_tags)
}

fn without_usage_tags((character, snap): Fixture) -> Fixture {
    let features = snap
        .features
        .into_iter()
        .map(|f| borealis_engine::snapshot::FeatureDetail {
            sheet_usage: None,
            sheet_action: None,
            ..f
        })
        .collect();
    let snap = borealis_engine::CharacterSnapshot { features, ..snap };
    (character, snap)
}

fn fixtures_from(prepare: impl Fn(Fixture) -> Fixture) -> Vec<(&'static str, SheetData)> {
    let model = |pair: Fixture| data(&prepare(pair));
    vec![
        ("wizard_2014", model(fx::wizard_2014())),
        ("wizard_2024", model(fx::wizard_2024())),
        ("fighter_wizard_2014", model(fx::fighter_wizard_2014())),
        ("cleric_wizard_2014", model(fx::cleric_wizard_2014())),
        ("cleric_2014", model(fx::cleric_2014())),
        (
            "feat_fighter_2024",
            model(fx::feat_fighter_2024("ID_2024_FEAT_GRAPPLER")),
        ),
        (
            "cleric_2014_extras",
            fx::with_sample_extras(model(fx::cleric_2014())),
        ),
        (
            "wizard_2024_extras",
            fx::with_sample_extras(model(fx::wizard_2024())),
        ),
    ]
}

/// Whether a difference is allowed: an empty write-in area the composer prints where today's
/// renderer dropped it with an otherwise blank page, and the attack table's column labels.
fn allowed(diff: &str) -> bool {
    diff.starts_with("extra field name story.")
        // The composed attack table heads its Range and Mastery columns apart (spec §6); the
        // fixed pages' "Range, properties, mastery" and their floating "mastery" are gone.
        || diff == "word \"mastery\" missing"
        || diff == "word \"properties\" missing"
}

/// What 1.5's fixed pages printed, per fixture and paper (`parity_1_5.json`, recorded from the
/// fixed pages just before they were retired at the 1.6 freeze). It holds 1.5's pages, fields and
/// words with one deliberate 1.6 change the fixed pages had taken by then: attack ranges in one
/// unit ("120 feet" is "120 ft.", a melee weapon's "5 ft." reach is not printed).
fn references() -> BTreeMap<String, Reference> {
    serde_json::from_str(include_str!("parity_1_5.json")).expect("parity reference")
}

/// The built-in Borealis layouts print what 1.5's fixed pages printed: the same pages, the same
/// field ids and values, the same words (navigation notes and the page-1 previews aside).
#[test]
fn borealis_layouts_match_the_fixed_pages() {
    let refs = references();
    let mut failures = Vec::new();
    for (name, d) in untagged_fixtures() {
        for paper in [crate::Paper::Letter, crate::Paper::A4] {
            let o = SheetOptions { paper, ..options() };
            let old = &refs[&format!("{name} {paper:?}")];
            let new = new_pages(&d, &o, &borealis(&d));
            if old.pages != new.pages.len() {
                failures.push(format!(
                    "{name} {paper:?}: {} pages, the composer prints {}",
                    old.pages,
                    new.pages.len()
                ));
            }
            for diff in differences(&old.shown, &shown(&new.pages)) {
                if !allowed(&diff) {
                    failures.push(format!("{name} {paper:?}: {diff}"));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// What 1.5's fixed pages printed for one fixture and paper: the parity guard's reference.
#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub(super) struct Reference {
    pub pages: usize,
    pub shown: Shown,
}

/// Prints what differs per fixture; run with `--ignored --nocapture` while tuning layouts.
#[test]
#[ignore = "diagnostic"]
fn explore_parity() {
    let refs = references();
    for (name, d) in untagged_fixtures() {
        for paper in [crate::Paper::Letter, crate::Paper::A4] {
            let o = SheetOptions { paper, ..options() };
            let old = &refs[&format!("{name} {paper:?}")];
            let new = new_pages(&d, &o, &borealis(&d));
            println!(
                "== {name} {paper:?}: 1.5 {} pages, now {} pages",
                old.pages,
                new.pages.len()
            );
            for b in &new.blocks {
                println!(
                    "   {:<16} p{} {:>5.1}pt placed {:>3} over {:>3} cont {:?} whole {:?} {:?}",
                    b.block_id,
                    b.page,
                    b.fitted_size,
                    b.placed,
                    b.overflow,
                    b.continues_on,
                    b.printed_whole_on,
                    b.warnings
                );
            }
            for diff in differences(&old.shown, &shown(&new.pages)) {
                println!("   {diff}");
            }
        }
    }
}

/// Prints the box every whole block of the Borealis layouts draws in; run while tuning.
#[test]
#[ignore = "diagnostic"]
fn explore_whole_bounds() {
    use super::items::Scratch;
    for (name, d) in fixtures() {
        let o = options();
        let layout = borealis(&d);
        let co = compose_opts(&o);
        let env = Env {
            d: &d,
            layout: &layout,
            o: &co,
            geo: GridGeometry::for_paper(o.paper),
            slots_placed: false,
        };
        let plan = plan::plan(&env);
        println!("== {name}");
        for p in &plan.pages {
            for b in &p.blocks {
                let list = content::whole_units(&env, b);
                if list.is_empty() {
                    let mut q = content::flow_queue(&env, b, 1.0, b.rect.w, b.rect.h);
                    let mut s = Scratch::new(&env, 1.0);
                    let mut dx = s.dx(&env);
                    let p = pour::pour(&mut dx, &mut q, (0.0, 0.0, b.rect.w), 1.0e5, true);
                    println!(
                        "   {:<16} rect {:.1}x{:.1} flow needs {:.1}",
                        b.id, b.rect.w, b.rect.h, p.y
                    );
                    continue;
                }
                let mut s = Scratch::new(&env, 1.0);
                let used = {
                    let mut dx = s.dx(&env);
                    page::draw_units(&mut dx, &list, (0.0, 0.0, b.rect.w), b.rect.h)
                };
                let bb = geom::bounds(&s.c.ops);
                println!(
                    "   {:<16} rect {:.1}x{:.1} used {used:.1} bounds {bb:?}",
                    b.id, b.rect.w, b.rect.h
                );
            }
        }
    }
}

/// A block on whole cells.
pub(super) fn block(
    id: String,
    kind: &str,
    arrangement: &str,
    (x, y, w, h): (u32, u32, u32, u32),
) -> Block {
    Block {
        id,
        kind: kind.to_string(),
        x: i64::from(x),
        y: i64::from(y),
        w: i64::from(w),
        h: i64::from(h),
        arrangement: Some(arrangement.to_string()),
        options: Map::new(),
        fit: None,
        frame: None,
        title: None,
        when_empty: None,
        extra: Map::new(),
    }
}

pub(super) fn page(id: &str, role: PageRole, print: PrintRule, blocks: Vec<Block>) -> LayoutPage {
    LayoutPage {
        id: id.to_string(),
        role,
        print,
        blocks,
        order: None,
        extra: Map::new(),
    }
}

pub(super) fn header(page: &str) -> Block {
    block(format!("{page}-header"), "header", "slim", (0, 0, 12, 3))
}

/// A layout of `pages` (the blank layout's settings).
pub(super) fn layout_of(pages: Vec<LayoutPage>) -> Layout {
    let mut l = builtin_for("builtin:blank", LayoutEdition::Any).expect("blank");
    l.id = "test:layout".to_string();
    l.pages = pages;
    l
}

pub(super) fn texts(pages: &[PdfPage]) -> Vec<String> {
    pages
        .iter()
        .flat_map(|p| &p.ops)
        .filter_map(|op| match op {
            PageOp::Text { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

pub(super) fn report<'a>(c: &'a Composed, id: &str) -> &'a BlockReport {
    c.blocks.iter().find(|b| b.block_id == id).expect("report")
}

pub(super) fn compose_with(d: &SheetData, l: &Layout) -> Composed {
    compose(d, l, &compose_opts(&options()))
}

#[test]
fn reading_order_follows_the_explicit_order_then_position() {
    let mut p = page(
        "p1",
        PageRole::Core,
        PrintRule::Always,
        vec![
            block("c".into(), "notes", "lines", (6, 10, 6, 4)),
            block("a".into(), "notes", "lines", (0, 10, 6, 4)),
            block("b".into(), "notes", "lines", (0, 3, 12, 4)),
        ],
    );
    let ids = |p: &LayoutPage| -> Vec<String> {
        plan::reading_order(p)
            .iter()
            .map(|b| b.id.clone())
            .collect()
    };
    assert_eq!(ids(&p), ["b", "a", "c"]);
    p.order = Some(vec!["c".into(), "missing".into()]);
    assert_eq!(ids(&p), ["c", "b", "a"]);
}

#[test]
fn flow_blocks_of_one_kind_and_filter_chain_and_previews_point_ahead() {
    let d = data(&fx::cleric_2014());
    let mut names = block("names".into(), "features", "names", (0, 3, 12, 4));
    names.options.insert("preview".into(), json!(true));
    let l = layout_of(vec![
        page(
            "p1",
            PageRole::Core,
            PrintRule::Always,
            vec![
                header("p1"),
                names,
                block("f1".into(), "features", "full", (0, 7, 6, 10)),
                block("t1".into(), "story", "text", (6, 7, 6, 10)),
            ],
        ),
        page(
            "p2",
            PageRole::Features,
            PrintRule::Always,
            vec![
                header("p2"),
                block("f2".into(), "features", "full", (0, 3, 12, 55)),
                block("t2".into(), "story", "text", (0, 3, 1, 1)),
            ],
        ),
    ]);
    let mut t2 = l.pages[1].blocks[2].clone();
    t2.options.insert("source".into(), json!("allies"));
    let mut l = l;
    l.pages[1].blocks[2] = t2;
    let co = compose_opts(&options());
    let env = Env {
        d: &d,
        layout: &l,
        o: &co,
        geo: GridGeometry::for_paper(co.lopts.paper),
        slots_placed: false,
    };
    let plan = plan::plan(&env);
    let spec = |p: usize, id: &str| plan.pages[p].blocks.iter().find(|b| b.id == id).unwrap();
    assert!(spec(0, "names").preview);
    assert_eq!(spec(0, "f1").chain, spec(1, "f2").chain);
    assert!(spec(0, "f1").chain.is_some());
    assert_ne!(
        spec(0, "t1").chain,
        spec(1, "t2").chain,
        "other source, other chain"
    );
    assert_eq!(
        plan::preview_target(&plan, (0, 1)),
        Some((0, 2)),
        "the preview points at the first full block"
    );
}

#[test]
fn a_cut_chain_says_where_it_continues_and_the_continuation_says_where_from() {
    let d = data(&fx::cleric_2014());
    let l = layout_of(vec![page(
        "p1",
        PageRole::Core,
        PrintRule::Always,
        vec![
            header("p1"),
            block("f".into(), "features", "full", (0, 3, 6, 12)),
        ],
    )]);
    let c = compose_with(&d, &l);
    let r = report(&c, "f");
    assert!(c.pages.len() >= 2, "the features continue");
    assert_eq!(r.continues_on, Some(2));
    assert!(r.overflow > 0 && r.placed > 0);
    let p1 = texts(&c.pages[..1]);
    assert!(p1.iter().any(|t| t == "continued on page 2"), "{p1:?}");
    let p2 = texts(&c.pages[1..2]);
    assert!(
        p2.iter().any(|t| t.contains("(continued from page 1)")),
        "{p2:?}"
    );
    assert_eq!(c.kinds[1], PageKind::Continuation(0));
}

#[test]
fn a_whole_block_that_does_not_fit_prints_in_full_with_a_stub() {
    let d = data(&fx::wizard_2024());
    let l = layout_of(vec![page(
        "p1",
        PageRole::Core,
        PrintRule::Always,
        vec![
            header("p1"),
            block("ab".into(), "abilities", "nested", (0, 3, 3, 4)),
        ],
    )]);
    let c = compose_with(&d, &l);
    let r = report(&c, "ab");
    assert_eq!(r.printed_whole_on, Some(2));
    assert_eq!(r.placed, 0);
    let p1 = texts(&c.pages[..1]);
    assert!(
        p1.iter().any(|t| t.ends_with("printed in full on page 2")),
        "{p1:?}"
    );
    let fields_p2 = c.pages[1]
        .ops
        .iter()
        .filter(|op| matches!(op, PageOp::Field(f) if f.name.starts_with("abil.")))
        .count();
    assert!(fields_p2 >= 12, "the ability scores print on page 2");
}

#[test]
fn whole_blocks_shrink_before_they_move() {
    let d = data(&fx::wizard_2024());
    let mut senses = block("s".into(), "conditions", "grid", (0, 3, 8, 5));
    senses.fit = Some(crate::sheet_layout::BlockTextFit {
        shrink: Some(true),
        min: Some(5.5),
        base: None,
        extra: Map::new(),
    });
    let l = layout_of(vec![page(
        "p1",
        PageRole::Core,
        PrintRule::Always,
        vec![header("p1"), senses],
    )]);
    let c = compose_with(&d, &l);
    let r = report(&c, "s");
    assert!(r.printed_whole_on.is_none(), "{r:?}");
    assert!(r.fitted_size < 7.4 && r.fitted_size >= 5.5, "{r:?}");
}

#[test]
fn a_flow_chain_shrinks_to_fit_and_warns_below_six_points() {
    let d = data(&fx::cleric_2014());
    let features = |shrink: bool| {
        let mut f = block("f".into(), "features", "full", (0, 3, 12, 25));
        f.fit = Some(crate::sheet_layout::BlockTextFit {
            shrink: Some(shrink),
            min: Some(5.5),
            base: None,
            extra: Map::new(),
        });
        let l = layout_of(vec![page(
            "p1",
            PageRole::Core,
            PrintRule::Always,
            vec![header("p1"), f],
        )]);
        compose_with(&d, &l)
    };
    let fixed = features(false);
    assert!(
        report(&fixed, "f").overflow > 0,
        "the features need more room"
    );
    assert!((report(&fixed, "f").fitted_size - 7.4).abs() < 0.01);
    let c = features(true);
    let r = report(&c, "f");
    assert!(r.fitted_size < 7.4 && r.fitted_size >= 5.5, "{r:?}");
    // Either everything fits at the found size, or the search reached the floor.
    assert!(
        r.overflow == 0 || (r.fitted_size - 5.5).abs() < 0.01,
        "{r:?}"
    );
    if r.overflow == 0 {
        assert_eq!(c.pages.len(), 1);
    }
    let warned = r.warnings.iter().any(|w| w.contains("hard to read"));
    assert_eq!(
        warned,
        r.fitted_size < crate::sheet_layout::TEXT_WARN_PT,
        "{r:?}"
    );
}

#[test]
fn pages_that_print_with_content_are_skipped_when_empty() {
    let d = data(&fx::empty_2024());
    let l = layout_of(vec![
        page("p1", PageRole::Core, PrintRule::Always, vec![header("p1")]),
        page(
            "p2",
            PageRole::Spells,
            PrintRule::HasContent,
            vec![
                header("p2"),
                block("sp".into(), "spells", "full", (0, 3, 12, 55)),
            ],
        ),
    ]);
    let c = compose_with(&d, &l);
    assert_eq!(c.pages.len(), 1);
    assert!(c.blocks.iter().all(|b| b.block_id != "sp"));
}

#[test]
fn a_kind_that_is_not_placed_does_not_print() {
    let d = data(&fx::cleric_2014());
    let l = layout_of(vec![page(
        "p1",
        PageRole::Core,
        PrintRule::Always,
        vec![
            header("p1"),
            block("n".into(), "notes", "lines", (0, 3, 12, 10)),
        ],
    )]);
    let c = compose_with(&d, &l);
    let all = texts(&c.pages).join(" ");
    let mace = c.pages.iter().flat_map(|p| &p.ops).any(|op| {
        matches!(op, PageOp::Field(f) if matches!(&f.kind, FieldKind::Text(t) if t.value.contains("Mace")))
    });
    assert!(!mace && !all.contains("Mace"));
    assert!(
        c.not_on_sheet
            .iter()
            .any(|k| k == "Attacks" || k.contains("Weapons")),
        "{:?}",
        c.not_on_sheet
    );
}

#[test]
fn unknown_kinds_print_blank() {
    let d = data(&fx::cleric_2014());
    let mut l = layout_of(vec![page(
        "p1",
        PageRole::Core,
        PrintRule::Always,
        vec![
            header("p1"),
            block("x".into(), "notes", "lines", (0, 3, 12, 10)),
        ],
    )]);
    l.pages[0].blocks[1].kind = "hologram".to_string();
    let c = compose_with(&d, &l);
    let r = report(&c, "x");
    assert_eq!((r.placed, r.overflow), (0, 0));
    assert_eq!(c.pages.len(), 1);
}

/// Caps labels (the actual text of `Lbl` and `TH` leaves) of `pages`, with the tops of their
/// letters.
fn labels(pages: &[PdfPage]) -> Vec<(String, Vec<f32>)> {
    let mut out = Vec::new();
    for p in pages {
        let mut cur: Option<(String, Vec<f32>)> = None;
        for op in &p.ops {
            match op {
                PageOp::Leaf {
                    tag,
                    actual: Some(t),
                } if *tag == "Lbl" || *tag == "TH" => {
                    cur = Some((t.clone(), Vec::new()));
                }
                PageOp::Text { y, .. } => {
                    if let Some((_, ys)) = cur.as_mut() {
                        ys.push(*y);
                    }
                }
                PageOp::EndMarked => {
                    if let Some(l) = cur.take() {
                        out.push(l);
                    }
                }
                _ => {}
            }
        }
    }
    out
}

#[test]
fn labels_stay_on_one_line_in_every_builtin_layout_and_narrow_blocks() {
    let d = data(&fx::fighter_wizard_2014());
    let narrow = layout_of(vec![page(
        "p1",
        PageRole::Core,
        PrintRule::Always,
        vec![
            header("p1"),
            block("a".into(), "attacks", "compact", (0, 3, 3, 12)),
            block("ab".into(), "abilities", "row", (3, 3, 9, 6)),
            block("ab2".into(), "abilities", "grid", (3, 9, 4, 12)),
        ],
    )]);
    let mut layouts = crate::sheet_layout::builtin_layouts();
    layouts.push(narrow);
    for l in layouts
        .iter()
        .filter(|l| !crate::sheet_layout::is_classic(l))
    {
        let c = compose_with(&d, l);
        for (label, ys) in labels(&c.pages) {
            let first = ys.first().copied().unwrap_or_default();
            assert!(
                ys.iter().all(|y| (y - first).abs() < 0.01),
                "{}: label {label:?} breaks onto two lines",
                l.id
            );
        }
    }
}

#[test]
fn every_label_the_composer_shortens_has_a_short_form_that_fits_whole_words() {
    for (label, short) in labels::LABELS {
        assert!(!short.is_empty() && short.len() <= label.len(), "{label}");
        assert!(!short.contains(' ') || label.contains(' '), "{label}");
    }
    let size = crate::layout::grid::LABEL_SIZE;
    let full =
        crate::layout::grid::tracked_width(crate::fonts::Style::SansBold, "DAMAGE & TYPE", size);
    assert_eq!(
        labels::fit_label("DAMAGE & TYPE", size, full + 1.0),
        "DAMAGE & TYPE"
    );
    assert_eq!(labels::fit_label("DAMAGE & TYPE", size, full - 1.0), "DMG");
    let tiny = labels::fit_label("DAMAGE & TYPE", size, 6.0);
    assert!(
        tiny.ends_with('\u{2026}') || tiny.is_empty() || tiny == "DMG",
        "{tiny}"
    );
}

#[test]
fn composing_is_deterministic_and_two_passes_agree() {
    let d = data(&fx::cleric_wizard_2014());
    let l = borealis(&d);
    let a = compose_with(&d, &l);
    let b = compose_with(&d, &l);
    assert_eq!(format!("{:?}", a.pages), format!("{:?}", b.pages));
    assert_eq!(a.blocks, b.blocks);
}
