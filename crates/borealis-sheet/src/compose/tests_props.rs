//! Property tests of the composer (spec §20): random valid layouts × characters, seeded and
//! bounded. Whatever the layout, every value of a placed block prints, no text leaves its
//! block, widgets never overlap, field names are unique (or mirrors of the same value), every
//! page is tagged and the output is byte-for-byte deterministic.

use super::tests::{block, compose_opts, data, options};
use super::*;
use crate::model_fixtures as fx;
use crate::model_types::{Edition, FeatureData};
use crate::pdf_form::FieldKind;
use crate::sheet_layout::{
    builtin_for, check_layout, LayoutEdition, LayoutPage, PageRole, PrintRule, CATALOGUE,
    GRID_COLUMNS, GRID_ROWS,
};
use serde_json::Map;
use std::collections::{BTreeMap, HashSet};

/// Layouts tried per character.
const LAYOUTS_PER_CHARACTER: u64 = 6;

/// A small deterministic generator (xorshift64*).
pub(super) struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// A number in `0..n` (`n` > 0).
    pub fn below(&mut self, n: u64) -> u64 {
        self.next() % n.max(1)
    }
}

const ROLES: [PageRole; 6] = [
    PageRole::Core,
    PageRole::Features,
    PageRole::Spells,
    PageRole::Inventory,
    PageRole::Story,
    PageRole::Other,
];

/// A random page: a header, then shelves of random blocks of random kinds and sizes (some too
/// small for their content on purpose).
fn random_page(rng: &mut Rng, n: usize) -> LayoutPage {
    let header_rows = if rng.below(2) == 0 { 3 } else { 5 };
    let mut blocks = vec![block(
        format!("p{n}-header"),
        "header",
        if header_rows == 3 { "slim" } else { "full" },
        (0, 0, GRID_COLUMNS, header_rows),
    )];
    let kinds: Vec<_> = CATALOGUE.iter().filter(|k| k.id != "header").collect();
    let mut y = header_rows;
    while y < GRID_ROWS {
        let h = (2 + rng.below(16) as u32).min(GRID_ROWS - y);
        let mut x = 0;
        while x < GRID_COLUMNS {
            let kind = kinds[rng.below(kinds.len() as u64) as usize];
            let arr = &kind.arrangements[rng.below(kind.arrangements.len() as u64) as usize];
            let want = u32::from(arr.w).saturating_sub(rng.below(3) as u32).max(2);
            let w = want.min(GRID_COLUMNS - x);
            if w < 2 {
                break;
            }
            let id = format!("p{n}-b{}", blocks.len());
            blocks.push(block(id, kind.id, arr.id, (x, y, w, h)));
            x += w;
        }
        y += h;
    }
    LayoutPage {
        id: format!("p{n}"),
        role: ROLES[rng.below(ROLES.len() as u64) as usize],
        print: if rng.below(3) == 0 {
            PrintRule::HasContent
        } else {
            PrintRule::Always
        },
        blocks,
        order: None,
        extra: Map::new(),
    }
}

/// A random valid layout.
pub(super) fn random_layout(seed: u64) -> Layout {
    let mut rng = Rng::new(seed);
    let mut layout = builtin_for("builtin:blank", LayoutEdition::Any).expect("blank");
    layout.id = format!("test:random-{seed}");
    let pages = 1 + rng.below(3) as usize;
    layout.pages = (1..=pages).map(|n| random_page(&mut rng, n)).collect();
    if rng.below(2) == 0 {
        layout.text.min = 5.5;
    }
    check_layout(&layout).expect("a generated layout is valid");
    layout
}

/// Every string the pages show: text, the actual text of labels, field values.
fn corpus(pages: &[PdfPage]) -> Vec<String> {
    let mut out = Vec::new();
    for p in pages {
        for op in &p.ops {
            match op {
                PageOp::Text { text, .. } => out.push(text.clone()),
                PageOp::Leaf {
                    actual: Some(t), ..
                } => out.push(t.clone()),
                PageOp::Field(f) => {
                    if let FieldKind::Text(t) = &f.kind {
                        out.push(t.value.clone());
                    }
                }
                _ => {}
            }
        }
    }
    out
}

/// Whether `name` shows: whole, or cut with an ellipsis at a word or letter boundary.
fn appears(name: &str, corpus: &[String]) -> bool {
    let name = name.trim();
    if name.is_empty() {
        return true;
    }
    corpus.iter().any(|s| {
        if s.contains(name) {
            return true;
        }
        s.split(" \u{b7} ").any(|part| {
            let stem = part.trim().trim_end_matches('\u{2026}').trim_end();
            part.trim().ends_with('\u{2026}') && stem.chars().count() >= 2 && name.starts_with(stem)
        })
    })
}

/// The values a placed block of `kind` must print (previews point at a full block instead).
fn values_of(d: &SheetData, kind: &str, include_unprepared: bool) -> Vec<String> {
    match kind {
        "attacks" => d.combat.attacks.iter().map(|a| a.name.clone()).collect(),
        "uses" => d.limited_uses.iter().map(|u| u.name.clone()).collect(),
        "features" => d.features.iter().map(FeatureData::shown_name).collect(),
        "equipment" => d.gear.items.iter().map(|i| i.name.clone()).collect(),
        "spells" => d
            .spellcasting
            .casters
            .iter()
            .flat_map(|c| crate::layout::page_spells::listed_rows(c, include_unprepared))
            .map(|(_, r)| r.name.clone())
            .collect(),
        _ => Vec::new(),
    }
}

/// Problems of one composition.
pub(super) fn check(name: &str, d: &SheetData, layout: &Layout, o: &ComposeOptions) -> Vec<String> {
    let mut problems = Vec::new();
    let a = compose(d, layout, o);
    let b = compose(d, layout, o);
    let bytes = |c: Composed| crate::layout::write(c.pages, Vec::new(), d, &o.lopts);
    let (pa, pb) = (a.pages.clone(), b.pages.clone());
    if bytes(a.clone()) != bytes(b) {
        problems.push(format!("{name}: two runs differ"));
    }
    let printed: HashSet<&str> = a.blocks.iter().map(|r| r.block_id.as_str()).collect();
    let corpus = corpus(&pa);
    let placed_kinds: HashSet<&str> = layout
        .pages
        .iter()
        .flat_map(|p| &p.blocks)
        .filter(|b| printed.contains(b.id.as_str()))
        .filter(|b| b.options.get("preview").and_then(|v| v.as_bool()) != Some(true))
        .map(|b| b.kind.as_str())
        .collect();
    for kind in &placed_kinds {
        for v in values_of(d, kind, o.include_unprepared) {
            if !appears(&v, &corpus) {
                problems.push(format!("{name}: {kind} value {v:?} does not print"));
            }
        }
    }
    for r in &a.blocks {
        for w in r.warnings.iter().filter(|w| w.contains("outside")) {
            problems.push(format!("{name}: block {} {w}", r.block_id));
        }
    }
    problems.extend(widget_problems(name, &pa));
    problems.extend(tag_problems(name, pb));
    problems
}

/// The fields of a page with the block (top-level group) each belongs to; chrome outside any
/// block is left out.
fn fields_by_block(p: &PdfPage) -> Vec<(usize, &crate::pdf_form::FormField)> {
    let (mut depth, mut block) = (0usize, 0usize);
    let mut out = Vec::new();
    for op in &p.ops {
        match op {
            PageOp::Group(_) => {
                if depth == 0 {
                    block += 1;
                }
                depth += 1;
            }
            PageOp::GroupEnd => depth = depth.saturating_sub(1),
            PageOp::Field(f) if depth > 0 => out.push((block, f)),
            _ => {}
        }
    }
    out
}

/// Widgets of different blocks never overlap, and a field name repeated on the sheet (a mirror)
/// always carries the same value.
fn widget_problems(name: &str, pages: &[PdfPage]) -> Vec<String> {
    let mut out = Vec::new();
    let mut values: BTreeMap<String, HashSet<String>> = BTreeMap::new();
    for (i, p) in pages.iter().enumerate() {
        let fields = fields_by_block(p);
        for (_, f) in &fields {
            let v = match &f.kind {
                FieldKind::Text(t) => t.value.clone(),
                FieldKind::Check(c) => c.checked.to_string(),
            };
            values.entry(f.name.clone()).or_default().insert(v);
        }
        for (n, (bf, f)) in fields.iter().enumerate() {
            for (bg, g) in &fields[n + 1..] {
                let ox = (f.x + f.w).min(g.x + g.w) - f.x.max(g.x);
                let oy = (f.y + f.h).min(g.y + g.h) - f.y.max(g.y);
                if bf != bg && ox > 0.5 && oy > 0.5 {
                    out.push(format!(
                        "{name}: page {} widgets {} and {} of two blocks overlap",
                        i + 1,
                        f.name,
                        g.name
                    ));
                }
            }
        }
    }
    for (field, vals) in values {
        if vals.len() > 1 {
            out.push(format!(
                "{name}: field {field} appears with different values"
            ));
        }
    }
    out
}

fn tag_problems(name: &str, mut pages: Vec<PdfPage>) -> Vec<String> {
    let mut out = Vec::new();
    for (i, p) in pages.iter().enumerate() {
        let (mut groups, mut marks) = (0i32, 0i32);
        for op in &p.ops {
            match op {
                PageOp::Group(_) => groups += 1,
                PageOp::GroupEnd => groups -= 1,
                PageOp::Leaf { .. } | PageOp::BeginArtifact | PageOp::BeginTag { .. } => marks += 1,
                PageOp::EndMarked => marks -= 1,
                _ => {}
            }
            if groups < 0 || marks < 0 {
                out.push(format!(
                    "{name}: page {} closes a group it did not open",
                    i + 1
                ));
                break;
            }
        }
        if groups != 0 || marks != 0 {
            out.push(format!(
                "{name}: page {} leaves {groups} groups / {marks} marks open",
                i + 1
            ));
        }
    }
    let _ = crate::layout::tag_pages(&mut pages, crate::pdf::FormMode::Fillable);
    for (i, p) in pages.iter().enumerate() {
        if p.struct_parents.is_none() {
            out.push(format!("{name}: page {} is not tagged", i + 1));
        }
    }
    out
}

fn characters() -> Vec<(&'static str, SheetData)> {
    let mut busy = data(&fx::busy_caster_2014());
    busy = fx::with_sample_extras(busy);
    let attack = busy.combat.attacks.first().cloned();
    if let Some(a) = attack {
        for i in 0..12 {
            let mut extra = a.clone();
            extra.name = format!("Spare blade {i}");
            busy.combat.attacks.push(extra);
        }
    }
    vec![
        ("busy caster", busy),
        ("empty", data(&fx::empty_2024())),
        ("wizard 2024", data(&fx::wizard_2024())),
    ]
}

#[test]
fn random_layouts_print_everything_cleanly() {
    let o = compose_opts(&options());
    let mut problems = Vec::new();
    for (name, d) in characters() {
        for seed in 0..LAYOUTS_PER_CHARACTER {
            let layout = random_layout(seed + 100 * u64::from(d.edition == Edition::Dnd2024));
            let label = format!("{name} / seed {seed}");
            problems.extend(check(&label, &d, &layout, &o));
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn builtin_layouts_print_everything_cleanly() {
    let o = compose_opts(&options());
    let mut problems = Vec::new();
    for (name, d) in characters() {
        for layout in crate::sheet_layout::builtin_layouts() {
            if crate::sheet_layout::is_classic(&layout) {
                continue;
            }
            let label = format!("{name} / {}", layout.id);
            problems.extend(check(&label, &d, &layout, &o));
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
#[ignore = "diagnostic"]
fn explore_seed() {
    let seed: u64 = std::env::var("SEED")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let who: usize = std::env::var("WHO")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let (name, d) = characters().swap_remove(who);
    let layout = random_layout(seed + 100 * u64::from(d.edition == Edition::Dnd2024));
    for p in &layout.pages {
        println!("{} {:?} {:?}", p.id, p.role, p.print);
        for b in &p.blocks {
            println!(
                "  {} {} {:?} {},{},{},{}",
                b.id, b.kind, b.arrangement, b.x, b.y, b.w, b.h
            );
        }
    }
    let c = compose(&d, &layout, &compose_opts(&options()));
    let want = std::env::var("BLOCK").unwrap_or_default();
    for r in c
        .blocks
        .iter()
        .filter(|r| want.split(',').any(|w| w == r.block_id))
    {
        println!("{r:?}");
        let rect = super::geom::Bounds::rect(r.rect.x, r.rect.y, r.rect.w, r.rect.h);
        for op in &c.pages[r.page - 1].ops {
            if let PageOp::Text { text, .. } = op {
                if let Some(b) = super::geom::op_bounds(op) {
                    if !b.within(&rect)
                        && b.x0 < rect.x1
                        && b.x1 > rect.x0
                        && b.y0 < rect.y1 + 20.0
                        && b.y1 > rect.y0 - 20.0
                    {
                        println!("  escapes: {text:?} {b:?}");
                    }
                }
            }
        }
    }
    let field = std::env::var("FIELD").unwrap_or_default();
    for (i, p) in c.pages.iter().enumerate() {
        for (b, f) in fields_by_block(p) {
            if f.name == field {
                println!(
                    "page {} block {b} {:?} {:?}",
                    i + 1,
                    (f.x, f.y, f.w, f.h),
                    f.kind
                );
            }
        }
    }
    if let Ok(needle) = std::env::var("NEEDLE") {
        for (i, p) in c.pages.iter().enumerate() {
            for t in corpus(std::slice::from_ref(p)) {
                if t.contains(&needle) {
                    println!("page {} shows {t:?}", i + 1);
                }
            }
        }
    }
    println!("{name}");
}
