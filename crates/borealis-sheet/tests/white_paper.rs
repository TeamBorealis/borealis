//! S14: sheets print on white paper. The colour PDF never fills the page with a tone, and no
//! box is filled with the old paper or field tones (they printed as ink over large areas). The
//! HTML preview's page is white too. Ink mode was already white and stays as it was.

mod common;

use borealis_sheet::{
    render_html, render_pdf_with, CardKinds, CompanionSheet, Paper, PrintedCompanion, SheetContent,
    SheetEdition, SheetOptions, SheetTheme,
};
use lopdf::content::Content;
use lopdf::{Document, Object};

type Rgb = (f32, f32, f32);

/// The retired cream paper tone (#FBF9F4) and field tone (#F3EFE6).
const CREAM: [Rgb; 2] = [
    (251.0 / 255.0, 249.0 / 255.0, 244.0 / 255.0),
    (243.0 / 255.0, 239.0 / 255.0, 230.0 / 255.0),
];
/// Two colours match when every channel is this close (PDF operands carry three decimals).
const SAME: f32 = 0.004;
/// A fill covering this share of the page's width and height is a page fill.
const PAGE_SHARE: f32 = 0.9;
/// A light, non-white tone (every channel at least this) may not fill more than [`MAX_TONE_AREA`].
const LIGHT: f32 = 0.85;
/// Largest area, in square points, a light tone may fill (a pip or tick box is far below this).
const MAX_TONE_AREA: f32 = 400.0;

fn num(o: &Object) -> f32 {
    match o {
        Object::Integer(i) => *i as f32,
        Object::Real(r) => *r,
        _ => f32::NAN,
    }
}

fn same(a: Rgb, b: Rgb) -> bool {
    (a.0 - b.0).abs() < SAME && (a.1 - b.1).abs() < SAME && (a.2 - b.2).abs() < SAME
}

fn is_white(c: Rgb) -> bool {
    same(c, (1.0, 1.0, 1.0))
}

/// Bounding box of the path under construction.
#[derive(Default)]
struct Bounds(Option<(f32, f32, f32, f32)>);

impl Bounds {
    fn add(&mut self, x: f32, y: f32) {
        self.0 = Some(match self.0 {
            None => (x, y, x, y),
            Some((a, b, c, d)) => (a.min(x), b.min(y), c.max(x), d.max(y)),
        });
    }

    fn size(&self) -> (f32, f32) {
        self.0.map_or((0.0, 0.0), |(a, b, c, d)| (c - a, d - b))
    }
}

/// Problems in one content stream: page-sized fills, cream fills, large light tone fills.
fn stream_problems(label: &str, bytes: &[u8], page: (f32, f32)) -> Vec<String> {
    let content = Content::decode(bytes).expect("content decodes");
    let mut fill: Rgb = (0.0, 0.0, 0.0);
    let mut stack = Vec::new();
    let mut path = Bounds::default();
    let mut out = Vec::new();
    for op in &content.operations {
        let v: Vec<f32> = op.operands.iter().map(num).collect();
        match op.operator.as_str() {
            "q" => stack.push(fill),
            "Q" => fill = stack.pop().unwrap_or(fill),
            "rg" if v.len() == 3 => fill = (v[0], v[1], v[2]),
            "g" if v.len() == 1 => fill = (v[0], v[0], v[0]),
            "k" if v.len() == 4 => {
                let k = 1.0 - v[3];
                fill = ((1.0 - v[0]) * k, (1.0 - v[1]) * k, (1.0 - v[2]) * k);
            }
            "m" | "l" if v.len() == 2 => path.add(v[0], v[1]),
            "c" | "v" | "y" => v.chunks(2).for_each(|p| path.add(p[0], p[1])),
            "re" if v.len() == 4 => {
                path.add(v[0], v[1]);
                path.add(v[0] + v[2], v[1] + v[3]);
            }
            "f" | "F" | "f*" | "B" | "B*" | "b" | "b*" => {
                let (w, h) = path.size();
                if w >= page.0 * PAGE_SHARE && h >= page.1 * PAGE_SHARE {
                    out.push(format!("{label}: page-sized fill {fill:?} ({w}x{h})"));
                }
                if CREAM.iter().any(|&c| same(c, fill)) {
                    out.push(format!("{label}: cream fill {fill:?} ({w}x{h})"));
                }
                let light = fill.0.min(fill.1).min(fill.2) >= LIGHT && !is_white(fill);
                if light && w * h > MAX_TONE_AREA {
                    out.push(format!("{label}: tone fill {fill:?} over {w}x{h}"));
                }
                path = Bounds::default();
            }
            "S" | "s" | "n" => path = Bounds::default(),
            _ => {}
        }
    }
    out
}

/// Every page's content and every form XObject (widget appearances, placed art).
fn pdf_problems(label: &str, pdf: &[u8], paper: Paper) -> Vec<String> {
    let mut doc = Document::load_mem(pdf).expect("parses");
    doc.decompress();
    let page = paper.points();
    let mut out = Vec::new();
    for (n, id) in doc.get_pages() {
        let bytes = doc.get_page_content(id);
        out.extend(stream_problems(&format!("{label} p{n}"), &bytes, page));
    }
    for (id, obj) in &doc.objects {
        let Ok(stream) = obj.as_stream() else {
            continue;
        };
        let form = stream
            .dict
            .get(b"Subtype")
            .and_then(Object::as_name)
            .is_ok_and(|s| s == b"Form");
        if form {
            let at = format!("{label} xobject {}", id.0);
            out.extend(stream_problems(&at, &stream.content, page));
        }
    }
    out
}

fn colour(edition: SheetEdition, paper: Paper, fillable: bool) -> SheetOptions {
    SheetOptions {
        theme: SheetTheme::Colour,
        edition,
        paper,
        form_fillable: fillable,
        cards: CardKinds {
            spell: true,
            item: true,
            attack: true,
            feature: true,
        },
        ..SheetOptions::default()
    }
}

fn companion() -> SheetContent {
    SheetContent {
        companions: vec![PrintedCompanion {
            sheet: Some(CompanionSheet {
                creature: "Synthetic Hound".into(),
                name: "Zqname".into(),
                armor_class: "13".into(),
                hit_points: "11".into(),
                abilities: [12, 15, 12, 3, 12, 6],
                ..CompanionSheet::default()
            }),
            portrait: None,
        }],
        ..SheetContent::default()
    }
}

#[test]
fn colour_pdf_has_no_page_fill_and_no_cream_or_large_tone_fills() {
    // (name, character, edition, also with the basic spellcasting page)
    let samples = [
        (
            "2014 wizard",
            common::wizard_2014(),
            SheetEdition::Y2014,
            false,
        ),
        (
            "2024 wizard",
            common::wizard_2024(),
            SheetEdition::Y2024,
            false,
        ),
        (
            "2014 cleric",
            common::cleric_2014(),
            SheetEdition::Y2014,
            true,
        ),
    ];
    let mut problems = Vec::new();
    for (name, (c, s), edition, basic) in &samples {
        for paper in [Paper::Letter, Paper::A4] {
            for fillable in [true, false] {
                for legacy in [false, true].into_iter().filter(|l| !l || *basic) {
                    let o = SheetOptions {
                        legacy_spellcasting: legacy,
                        ..colour(*edition, paper, fillable)
                    };
                    let pdf = render_pdf_with(c, s, &o, &companion()).expect("renders");
                    let label = format!("{name} {paper:?} fillable={fillable} legacy={legacy}");
                    problems.extend(pdf_problems(&label, &pdf, paper));
                }
            }
        }
    }
    problems.dedup();
    assert!(
        problems.is_empty(),
        "{} problems, first ones:\n{}",
        problems.len(),
        problems[..problems.len().min(20)].join("\n")
    );
}

#[test]
fn html_preview_paper_is_white_without_cream_tones() {
    let (c, s) = common::wizard_2024();
    let html = render_html(&c, &s, &colour(SheetEdition::Y2024, Paper::A4, true)).expect("html");
    assert!(
        html.contains(".page{position:relative;background:#fff;"),
        "the page is white"
    );
    for cream in ["FBF9F4", "F3EFE6"] {
        assert!(
            !html.to_ascii_uppercase().contains(cream),
            "the preview still uses #{cream}"
        );
    }
}

/// Writes colour Letter samples of both editions (cards and a companion included) for a visual
/// check: `BOREALIS_WHITE_PAPER_SAMPLE=<dir> cargo test -p borealis-sheet --test white_paper`.
#[test]
fn white_paper_samples() {
    let Ok(dir) = std::env::var("BOREALIS_WHITE_PAPER_SAMPLE") else {
        return;
    };
    let dir = std::path::Path::new(&dir);
    std::fs::create_dir_all(dir).expect("sample dir");
    for (name, (c, s), edition) in [
        ("2014", common::wizard_2014(), SheetEdition::Y2014),
        ("2024", common::wizard_2024(), SheetEdition::Y2024),
    ] {
        let o = colour(edition, Paper::Letter, false);
        let pdf = render_pdf_with(&c, &s, &o, &companion()).expect("renders");
        std::fs::write(dir.join(format!("{name}-letter-colour.pdf")), pdf).expect("write");
    }
}
