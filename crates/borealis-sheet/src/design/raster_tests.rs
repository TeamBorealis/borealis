//! Raster checks of every design (spec §9.4, §9.9, §20 "Print", "Art amount"): coverage per slider
//! range, readability at 100, continuity of the slider, the per-layer coverage table behind the
//! ink-use hint, and a structure snapshot of every design's art.
//!
//! Pages are written with the crate's own PDF writer and rasterised with poppler's `pdftoppm`, as
//! `tests/golden_raster.rs` does; like it, these skip when `pdftoppm` is missing (CI has it).
//! Update the coverage table and the snapshot with `BOREALIS_UPDATE_GOLDEN=1`.

use std::path::{Path as FsPath, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::catalogue::designs;
use super::ink_use::{coverage_key, sample_art_ops, MEASURED};
use super::manifest::{contrast, luminance, DesignKind};
use super::page_art::{ability_sigil, heading_mark, ornament, page_art, sigil};
use super::ResolvedDesign;
use crate::art::{self, ArtId, ArtSet};
use crate::pdf::{write_document, FormMode, PageOp, PdfDocument, PdfPage};
use crate::Paper;

const COVERAGE_DPI: u32 = 36;
const CONTRAST_DPI: u32 = 72;
const CONTINUITY_DPI: u32 = 36;
/// §9.4 caps: (up to amount, colour %, ink %).
const CAPS: [(u8, f64, f64); 4] = [
    (0, 0.0, 0.0),
    (45, 4.0, 4.0),
    (70, 7.0, 6.0),
    (100, 15.0, 9.0),
];
/// Body text colour (colour mode ink).
const INK_TEXT: [u8; 3] = [0x1F, 0x27, 0x2B];
/// Largest page change between two slider values 1 apart (mean absolute pixel change, % of the
/// page). The art itself changes smoothly (every op's alpha and weight, `amount_tests`); poppler
/// snaps stroke widths to whole pixels, which gives isolated raster steps of up to about 0.4% at
/// 36 dpi. A layer appearing at once (the frame is about 0.8%, a background about 5%) still fails.
const CONTINUITY_MAX: f64 = 0.5;
/// Tolerance of the checked-in coverage table (percentage points).
const TABLE_TOLERANCE: f32 = 0.05;
const THREADS: usize = 6;

struct Raster {
    w: usize,
    h: usize,
    rgb: Vec<u8>,
}

impl Raster {
    fn px(&self, x: usize, y: usize) -> [u8; 3] {
        let i = (y * self.w + x) * 3;
        [self.rgb[i], self.rgb[i + 1], self.rgb[i + 2]]
    }

    /// Density-weighted coverage, % of the page: mean over pixels and channels of (255 - v) / 255.
    fn coverage(&self) -> f64 {
        let sum: u64 = self.rgb.iter().map(|&v| u64::from(255 - v)).sum();
        100.0 * sum as f64 / (255.0 * self.rgb.len() as f64)
    }
}

fn available() -> bool {
    Command::new("pdftoppm").arg("-v").output().is_ok()
}

fn decode(bytes: &[u8]) -> Raster {
    let mut dec = png::Decoder::new(std::io::Cursor::new(bytes));
    dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut r = dec.read_info().expect("png header");
    let mut buf = vec![0; r.output_buffer_size().expect("png size")];
    let info = r.next_frame(&mut buf).expect("png frame");
    let n = info.color_type.samples();
    let rgb = buf[..info.buffer_size()]
        .chunks(n)
        .flat_map(|p| {
            if n >= 3 {
                [p[0], p[1], p[2]]
            } else {
                [p[0]; 3]
            }
        })
        .collect();
    Raster {
        w: info.width as usize,
        h: info.height as usize,
        rgb,
    }
}

fn scratch() -> PathBuf {
    static N: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "borealis-design-raster-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).expect("scratch dir");
    dir
}

/// Write `pages` as one PDF and rasterise every page at `dpi`.
fn render(paper: Paper, pages: Vec<Vec<PageOp>>, dpi: u32) -> Vec<Raster> {
    let (page_w, page_h) = paper.points();
    let doc = PdfDocument {
        page_w,
        page_h,
        pages: pages
            .into_iter()
            .map(|ops| PdfPage {
                ops,
                struct_parents: None,
            })
            .collect(),
        images: Vec::new(),
        title: "design raster".into(),
        lang: None,
        mode: FormMode::Flatten,
        structure: None,
    };
    let dir = scratch();
    let pdf = dir.join("art.pdf");
    std::fs::write(&pdf, write_document(&doc)).expect("write pdf");
    let st = Command::new("pdftoppm")
        .args(["-png", "-r", &dpi.to_string()])
        .arg(&pdf)
        .arg(dir.join("p"))
        .status()
        .expect("pdftoppm runs");
    assert!(st.success(), "pdftoppm failed");
    let mut pngs: Vec<PathBuf> = std::fs::read_dir(&dir)
        .expect("read scratch")
        .filter_map(|e| Some(e.ok()?.path()))
        .filter(|p| p.extension().is_some_and(|e| e == "png"))
        .collect();
    pngs.sort();
    let out = pngs
        .iter()
        .map(|p| decode(&std::fs::read(p).expect("png")))
        .collect();
    let _ = std::fs::remove_dir_all(&dir);
    out
}

/// Run `f` over `items` on a few threads, keeping order.
fn par_map<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let chunk = items.len().div_ceil(THREADS).max(1);
    std::thread::scope(|s| {
        let handles: Vec<_> = items
            .chunks(chunk)
            .map(|c| s.spawn(|| c.iter().map(&f).collect::<Vec<R>>()))
            .collect();
        handles
            .into_iter()
            .flat_map(|h| h.join().expect("worker"))
            .collect()
    })
}

/// The approved sample page's blocks (art README; preview "Borealis preset, page 1"): the header,
/// then card columns and open blocks, as `(x, y, w, h, open)`.
fn sample_blocks(paper: Paper) -> Vec<(f32, f32, f32, f32, bool)> {
    let (w, _) = paper.points();
    let (gx, gy, gut) = (42.0, 40.0, 6.0);
    let cp = (w - 84.0 + 6.0) / 12.0;
    let rp = if paper == Paper::A4 { 13.0 } else { 12.0 };
    let r = |x: f32, y: f32, bw: f32, bh: f32, open: bool| {
        (gx + x * cp, gy + y * rp, bw * cp - gut, bh * rp - gut, open)
    };
    vec![
        r(0.0, 0.0, 12.0, 5.0, false),
        r(0.0, 5.0, 4.0, 53.0, false),
        r(4.0, 5.0, 8.0, 6.0, false),
        r(4.0, 11.0, 8.0, 4.0, false),
        r(4.0, 15.0, 8.0, 8.0, true),
        r(4.0, 23.0, 8.0, 5.0, true),
        r(4.0, 28.0, 8.0, 6.0, true),
        r(4.0, 34.0, 8.0, 6.0, true),
        r(4.0, 40.0, 8.0, 7.0, true),
        r(4.0, 47.0, 8.0, 11.0, true),
    ]
}

/// The sample page's art at `amount`: background, veils behind every block, page layers, header
/// sigil and ornament, ability sigils, heading marks. No text or rules (they print the same at
/// every amount and are not counted, §9.4).
fn sample_page(paper: Paper, d: &ResolvedDesign, amount: u8, ink: bool) -> Vec<PageOp> {
    let blocks = sample_blocks(paper);
    let (w, _) = paper.points();
    let art = page_art(paper, d, amount, ink);
    let mut ops = art.under.clone();
    ops.extend(blocks.iter().filter_map(|b| art.veil(b.0, b.1, b.2, b.3)));
    ops.extend(art.over);
    let hd = blocks[0];
    ops.extend(sigil(d, amount, ink, (hd.0, hd.1 + 2.0), 36.0));
    let ow = super::page_art::ornament_size(d, ink).map_or(60.0, |s| s.width) * 0.6;
    ops.extend(ornament(d, amount, ink, ((w - ow) / 2.0, 76.0), 0.6));
    let col = blocks[1];
    for (k, key) in ["str", "dex", "con", "int", "wis", "cha"]
        .iter()
        .enumerate()
    {
        ops.extend(ability_sigil(
            d,
            amount,
            ink,
            key,
            (col.0 + 4.0, col.1 + 4.0 + 86.0 * k as f32),
            0.2,
        ));
    }
    for b in blocks.iter().filter(|b| b.4) {
        ops.extend(heading_mark(d, amount, ink, (b.0 + 3.25, b.1 + 4.85)));
    }
    ops
}

/// Every base design (general and classes), or every design.
fn all_designs(expansions: bool) -> Vec<&'static ResolvedDesign> {
    designs()
        .iter()
        .filter(|d| expansions || d.kind != DesignKind::Expansion)
        .collect()
}

fn modes() -> [(Paper, bool); 4] {
    [
        (Paper::Letter, false),
        (Paper::Letter, true),
        (Paper::A4, false),
        (Paper::A4, true),
    ]
}

#[test]
fn coverage_stays_under_each_ranges_cap() {
    if !available() {
        eprintln!("pdftoppm not found: skipping");
        return;
    }
    const AMOUNTS: [u8; 9] = [0, 1, 25, 45, 46, 55, 70, 85, 100];
    let jobs: Vec<(&ResolvedDesign, Paper, bool)> = all_designs(true)
        .into_iter()
        .flat_map(|d| modes().map(|(p, i)| (d, p, i)))
        .collect();
    let fails: Vec<String> = par_map(&jobs, |&(d, paper, ink)| {
        let pages = AMOUNTS
            .iter()
            .map(|&v| sample_page(paper, d, v, ink))
            .collect();
        let r = render(paper, pages, COVERAGE_DPI);
        AMOUNTS
            .iter()
            .zip(&r)
            .filter_map(|(&v, r)| {
                let cap = CAPS
                    .iter()
                    .find(|c| v <= c.0)
                    .map(|c| if ink { c.2 } else { c.1 })
                    .unwrap_or(0.0);
                let cov = r.coverage();
                (cov > cap + 1e-9)
                    .then(|| format!("{} {paper:?} ink={ink} at {v}: {cov:.2}% > {cap}%", d.id))
            })
            .collect::<Vec<_>>()
    })
    .into_iter()
    .flatten()
    .collect();
    assert!(fails.is_empty(), "{fails:#?}");
}

/// Darkest pixel of `r` where `keep(x_pt, y_pt)`.
fn darkest(r: &Raster, k: f32, keep: impl Fn(f32, f32) -> bool) -> [u8; 3] {
    let mut best = [255u8; 3];
    for y in 0..r.h {
        for x in 0..r.w {
            if keep((x as f32 + 0.5) / k, (y as f32 + 0.5) / k) {
                let p = r.px(x, y);
                if luminance(p) < luminance(best) {
                    best = p;
                }
            }
        }
    }
    best
}

#[test]
fn text_stays_readable_at_100() {
    // §9.9 as amended by S15: under text <= 1.15:1, margins <= 1.6:1, body text >= 7:1.
    if !available() {
        eprintln!("pdftoppm not found: skipping");
        return;
    }
    let jobs: Vec<(&ResolvedDesign, Paper, bool)> = all_designs(true)
        .into_iter()
        .flat_map(|d| modes().map(|(p, i)| (d, p, i)))
        .collect();
    let fails: Vec<String> = par_map(&jobs, |&(d, paper, ink)| {
        let (w, h) = paper.points();
        let art = page_art(paper, d, 100, ink);
        let blocks = sample_blocks(paper);
        let mut ops = art.under.clone();
        ops.extend(blocks.iter().filter_map(|b| art.veil(b.0, b.1, b.2, b.3)));
        let r = &render(paper, vec![ops], CONTRAST_DPI)[0];
        let k = CONTRAST_DPI as f32 / 72.0;
        let inside = |b: &(f32, f32, f32, f32, bool), x: f32, y: f32, m: f32| {
            x >= b.0 - m && x <= b.0 + b.2 + m && y >= b.1 - m && y <= b.1 + b.3 + m
        };
        let under = darkest(r, k, |x, y| blocks.iter().any(|b| inside(b, x, y, -1.0)));
        let ci = super::page_art::CLIP_IN;
        let margin = darkest(r, k, |x, y| {
            x >= ci
                && y >= ci
                && x < w - ci
                && y < h - ci
                && !blocks.iter().any(|b| inside(b, x, y, 0.5))
        });
        let white = [255; 3];
        let mut out = Vec::new();
        let (cu, cm, ct) = (
            contrast(under, white),
            contrast(margin, white),
            contrast(under, INK_TEXT),
        );
        if cu > 1.15 {
            out.push(format!(
                "{} {paper:?} ink={ink}: under text {cu:.3}:1",
                d.id
            ));
        }
        if cm > 1.6 {
            out.push(format!("{} {paper:?} ink={ink}: margins {cm:.3}:1", d.id));
        }
        if ct < 7.0 {
            out.push(format!("{} {paper:?} ink={ink}: body text {ct:.1}:1", d.id));
        }
        out
    })
    .into_iter()
    .flatten()
    .collect();
    assert!(fails.is_empty(), "{fails:#?}");
}

#[test]
fn the_slider_never_jumps() {
    // Between any two values 1 apart the page changes by less than a small threshold (§20).
    if !available() {
        eprintln!("pdftoppm not found: skipping");
        return;
    }
    let jobs: Vec<(&ResolvedDesign, bool)> = all_designs(false)
        .into_iter()
        .flat_map(|d| [(d, false), (d, true)])
        .collect();
    let fails: Vec<String> = par_map(&jobs, |&(d, ink)| {
        let pages = (0..=100u8)
            .map(|v| sample_page(Paper::Letter, d, v, ink))
            .collect();
        let r = render(Paper::Letter, pages, CONTINUITY_DPI);
        assert_eq!(r.len(), 101);
        let mut out = Vec::new();
        assert_eq!(r[0].coverage(), 0.0, "{}: amount 0 prints nothing", d.id);
        for v in 1..r.len() {
            let (a, b) = (&r[v - 1], &r[v]);
            let diff: u64 = a
                .rgb
                .iter()
                .zip(&b.rgb)
                .map(|(p, q)| u64::from(p.abs_diff(*q)))
                .sum();
            let pct = 100.0 * diff as f64 / (255.0 * a.rgb.len() as f64);
            if pct > CONTINUITY_MAX {
                out.push(format!(
                    "{} ink={ink}: {} -> {v} changes {pct:.3}%",
                    d.id,
                    v - 1
                ));
            }
        }
        out
    })
    .into_iter()
    .flatten()
    .collect();
    assert!(fails.is_empty(), "{fails:#?}");
}

/// Which measured layer an op belongs to (structure ops belong to every layer).
fn layer_of(op: &PageOp, ink: bool) -> Option<&'static str> {
    let set = if ink { ArtSet::Ink } else { ArtSet::Colour };
    match op {
        PageOp::DesignArt(p) => {
            let name = p.form.key.split('|').next().unwrap_or_default();
            let slot = if name.starts_with("ability.") {
                "sigil"
            } else {
                name.split('.').nth(1).unwrap_or_default()
            };
            Some(match slot {
                "frame" => "frame",
                "corner" => "corners",
                "band" => "band",
                "edges" => "edges",
                "background" => "background",
                "texture" => "texture",
                "sigil" => "sigils",
                "ornament" => "divider",
                _ => "marks",
            })
        }
        PageOp::Art { piece, .. } => {
            let is = |id| std::ptr::eq(*piece, art::piece(set, id));
            Some(if is(ArtId::FrameLetter) || is(ArtId::FrameA4) {
                "frame"
            } else if is(ArtId::Corner) {
                "corners"
            } else if is(ArtId::BorealisRibbon) {
                "band"
            } else if is(ArtId::Divider) {
                "divider"
            } else {
                "sigils"
            })
        }
        PageOp::Path { .. } => Some("marks"),
        _ => None,
    }
}

fn table_path() -> PathBuf {
    FsPath::new(env!("CARGO_MANIFEST_DIR")).join("src/design/coverage.json")
}

#[test]
fn coverage_table_is_current() {
    // The ink-use hint's per-layer coverage at full strength (no veils), per design x paper x mode.
    if !available() {
        eprintln!("pdftoppm not found: skipping");
        return;
    }
    let jobs: Vec<(&ResolvedDesign, Paper, bool)> = all_designs(true)
        .into_iter()
        .flat_map(|d| modes().map(|(p, i)| (d, p, i)))
        .collect();
    let rows: Vec<(String, std::collections::BTreeMap<String, f32>)> =
        par_map(&jobs, |&(d, paper, ink)| {
            let ops = sample_art_ops(paper, d, 100, ink);
            let pages = MEASURED
                .iter()
                .map(|(name, _)| {
                    ops.iter()
                        .filter(|o| layer_of(o, ink).is_none_or(|l| l == *name))
                        .cloned()
                        .collect()
                })
                .collect();
            let r = render(paper, pages, COVERAGE_DPI);
            let row = MEASURED
                .iter()
                .zip(&r)
                .map(|((name, _), r)| {
                    (
                        name.to_string(),
                        (r.coverage() as f32 * 1000.0).round() / 1000.0,
                    )
                })
                .collect();
            (coverage_key(&d.id, paper, ink), row)
        });
    let measured: std::collections::BTreeMap<_, _> = rows.into_iter().collect();
    if std::env::var("BOREALIS_UPDATE_GOLDEN").is_ok_and(|v| v == "1") {
        let json = serde_json::to_string_pretty(&measured).expect("json");
        std::fs::write(table_path(), json + "\n").expect("write table");
        return;
    }
    let stored: std::collections::BTreeMap<String, std::collections::BTreeMap<String, f32>> =
        serde_json::from_str(include_str!("coverage.json")).expect("table parses");
    assert_eq!(
        stored.keys().collect::<Vec<_>>(),
        measured.keys().collect::<Vec<_>>(),
        "regenerate the table"
    );
    for (k, row) in &measured {
        for (layer, v) in row {
            let s = stored[k].get(layer).copied().unwrap_or(-1.0);
            assert!(
                (s - v).abs() <= TABLE_TOLERANCE,
                "{k} {layer}: stored {s}, measured {v}"
            );
        }
    }
}

fn fnv(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// One line per op: what is drawn, where, at what alpha, and a hash of the drawing.
fn snapshot_lines(ops: &[PageOp]) -> Vec<String> {
    ops.iter()
        .filter_map(|op| match op {
            PageOp::DesignArt(p) => Some(format!(
                "  form {} paths={} at=({:.2},{:.2}) s=({:.3},{:.3}) alpha={:.3} clip={} tile={} #{:016x}",
                p.form.key.split('|').next().unwrap_or_default(),
                p.form.paths.len(),
                p.x,
                p.y,
                p.sx,
                p.sy,
                p.alpha,
                p.form.clip.is_some(),
                p.form.tile.is_some(),
                fnv(&p.form.content())
            )),
            PageOp::Art { piece, x, y, sx, sy } => Some(format!(
                "  today's piece {}x{} paths={} at=({x:.2},{y:.2}) s=({sx:.3},{sy:.3})",
                piece.width,
                piece.height,
                piece.paths.len()
            )),
            PageOp::Path { paint, .. } => Some(format!("  path opacity={:.3}", paint.opacity)),
            PageOp::Clip { .. } => Some("  clip".into()),
            _ => None,
        })
        .collect()
}

#[test]
fn every_designs_art_matches_its_snapshot() {
    // Structure snapshot of every design and expansion (page 1 art at 45 and 100, colour and ink,
    // Letter and A4): an art change shows up here and is reviewed before it is accepted.
    let mut out = String::new();
    for d in designs() {
        for (paper, ink) in modes() {
            for amount in [45, 100] {
                out.push_str(&format!(
                    "{} {paper:?} {} {amount}\n",
                    d.id,
                    if ink { "ink" } else { "colour" }
                ));
                for l in snapshot_lines(&sample_art_ops(paper, d, amount, ink)) {
                    out.push_str(&l);
                    out.push('\n');
                }
            }
        }
    }
    let path = FsPath::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/design_art.txt");
    if std::env::var("BOREALIS_UPDATE_GOLDEN").is_ok_and(|v| v == "1") {
        std::fs::write(&path, &out).expect("write snapshot");
        return;
    }
    let want = std::fs::read_to_string(&path).expect("snapshot");
    if want != out {
        let first = want
            .lines()
            .zip(out.lines())
            .position(|(a, b)| a != b)
            .unwrap_or(0);
        panic!(
            "design art changed (first difference at line {}): review, then update with BOREALIS_UPDATE_GOLDEN=1\n want: {}\n  got: {}",
            first + 1,
            want.lines().nth(first).unwrap_or_default(),
            out.lines().nth(first).unwrap_or_default()
        );
    }
}
