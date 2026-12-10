//! The HTML preview of composed sheets (#87, spec §13, §20 "Parity"): one document drawn from the
//! same display list as the PDF.
//!
//! - Fixtures for the browser parity test (`ui/src/test/sheet-composed-parity.test.ts`): every
//!   preset's HTML and its PDF pages rasterised, in `e2e/fixtures/sheet-composed/`. This test
//!   checks they are current; refresh them with
//!   `BOREALIS_UPDATE_GOLDEN=1 cargo test -p borealis-sheet --test html_composed`.
//! - Escaping of untrusted strings (layout titles, the character's name), determinism, and the
//!   preview's pages, reports and design line.

mod common;
mod support;

use borealis_sheet::design::DesignChoice;
use borealis_sheet::sheet_layout::{
    builtin_for, parse_layout, Layout, LayoutEdition, BOREALIS_ID, CLASSIC_ID,
};
use borealis_sheet::{
    compose_preview, render_html_composed, render_pdf_composed, PageKind, Paper, SheetContent,
    SheetEdition, SheetLook, SheetOptions, SheetTheme,
};
use std::path::PathBuf;
use support::raster::{pdftoppm_available, rasterize};

/// Raster resolution of the parity fixtures (the browser test renders the HTML to match).
const PARITY_DPI: &str = "72";

fn fixtures_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../e2e/fixtures/sheet-composed")
}

fn options(y2024: bool, paper: Paper) -> SheetOptions {
    SheetOptions {
        edition: if y2024 {
            SheetEdition::Y2024
        } else {
            SheetEdition::Y2014
        },
        paper,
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

/// One parity case: a preset, an edition, a paper, ink mode and the look.
struct Case {
    name: &'static str,
    layout: &'static str,
    y2024: bool,
    paper: Paper,
    ink: bool,
    look: SheetLook,
}

/// The parity cases: every preset with a fixture character, the general design at today's
/// look, a class design with all its art, ink mode and Classic.
fn cases() -> Vec<Case> {
    let case = |name, layout, y2024, paper| Case {
        name,
        layout,
        y2024,
        paper,
        ink: false,
        look: SheetLook::default(),
    };
    vec![
        case("borealis-2014-letter", BOREALIS_ID, false, Paper::Letter),
        case("borealis-2024-a4", BOREALIS_ID, true, Paper::A4),
        Case {
            look: SheetLook {
                design: DesignChoice::Auto,
                art_amount: 100,
            },
            ..case(
                "compact-2024-letter-wizard-100",
                "builtin:compact",
                true,
                Paper::Letter,
            )
        },
        Case {
            ink: true,
            ..case(
                "blank-2014-letter-ink",
                "builtin:blank",
                false,
                Paper::Letter,
            )
        },
        Case {
            look: SheetLook {
                design: DesignChoice::Auto,
                art_amount: 100,
            },
            ..case("classic-2014-a4", CLASSIC_ID, false, Paper::A4)
        },
    ]
}

fn character(
    y2024: bool,
) -> (
    borealis_character::Character,
    borealis_engine::CharacterSnapshot,
) {
    if y2024 {
        common::wizard_2024()
    } else {
        common::wizard_2014()
    }
}

#[test]
fn parity_fixtures_are_current() {
    let update = std::env::var_os("BOREALIS_UPDATE_GOLDEN").is_some();
    let dir = fixtures_dir();
    let mut index = String::new();
    for case in cases() {
        let (name, look) = (case.name, &case.look);
        let (c, s) = character(case.y2024);
        let o = SheetOptions {
            theme: if case.ink {
                SheetTheme::Ink
            } else {
                SheetTheme::Colour
            },
            ..options(case.y2024, case.paper)
        };
        let l = layout(case.layout, case.y2024);
        let content = SheetContent::default();
        let html = render_html_composed(&c, &s, &o, &content, &l, look).expect("html");
        let flat = SheetOptions {
            form_fillable: false,
            ..o
        };
        let pdf = render_pdf_composed(&c, &s, &flat, &content, &l, look).expect("pdf");
        let pages = html.matches("<section class=\"page").count();
        index.push_str(&format!("{name} {pages}\n"));
        let html_path = dir.join(format!("{name}.html"));
        if update {
            std::fs::create_dir_all(&dir).expect("fixture dir");
            std::fs::write(&html_path, &html).expect("write html");
            assert!(
                pdftoppm_available(),
                "refreshing the fixtures needs pdftoppm"
            );
            let tmp = std::env::temp_dir().join(format!("sheet-parity-{name}"));
            std::fs::create_dir_all(&tmp).expect("tmp");
            let pdf_path = tmp.join("sheet.pdf");
            std::fs::write(&pdf_path, &pdf).expect("write pdf");
            for p in 1..=pages {
                let png = rasterize_at(&pdf_path, p as u32, &tmp.join(format!("p{p}")));
                std::fs::write(dir.join(format!("{name}-p{p}.png")), png).expect("png");
            }
            continue;
        }
        let committed = std::fs::read_to_string(&html_path).unwrap_or_default();
        assert!(
            committed == html,
            "{name}: the parity fixture is stale; refresh with BOREALIS_UPDATE_GOLDEN=1"
        );
        for p in 1..=pages {
            assert!(
                dir.join(format!("{name}-p{p}.png")).exists(),
                "{name}: page {p} raster missing"
            );
        }
    }
    let index_path = dir.join("index.txt");
    if update {
        std::fs::write(&index_path, &index).expect("index");
    } else {
        assert_eq!(
            std::fs::read_to_string(&index_path).unwrap_or_default(),
            index,
            "parity fixture index is stale"
        );
    }
}

fn rasterize_at(pdf: &std::path::Path, page: u32, prefix: &std::path::Path) -> Vec<u8> {
    let st = std::process::Command::new("pdftoppm")
        .args([
            "-png",
            "-r",
            PARITY_DPI,
            "-f",
            &page.to_string(),
            "-l",
            &page.to_string(),
            "-singlefile",
            // Hairlines (0.5 pt rules are under a pixel at 72 dpi) as their antialiased shape,
            // as a browser draws them, not widened to a solid pixel.
            "-thinlinemode",
            "shape",
        ])
        .arg(pdf)
        .arg(prefix)
        .status()
        .expect("pdftoppm runs");
    assert!(st.success(), "pdftoppm failed");
    let _ = rasterize; // the golden helper rasterises at its own resolution
    std::fs::read(prefix.with_extension("png")).expect("png written")
}

/// A layout whose name and titles try to inject markup.
fn hostile_layout() -> Layout {
    let mut l = layout(BOREALIS_ID, false);
    l.name = "<script>alert(1)</script>".into();
    for (i, b) in l.pages[0].blocks.iter_mut().enumerate() {
        if matches!(b.kind.as_str(), "attacks" | "uses" | "notes" | "skills") {
            b.title = Some(Some(format!(
                "<img src=x onerror=alert({i})>\"&'</text><script>"
            )));
        }
    }
    // Import refuses such a layout; the emitter escapes it anyway (a layout reaches the
    // renderer as a struct, validated or not).
    let json = serde_json::to_string(&l).expect("json");
    assert!(
        parse_layout(json.as_bytes()).is_err(),
        "import refuses scripts"
    );
    l
}

#[test]
fn untrusted_strings_are_escaped() {
    let (mut c, s) = character(false);
    c.meta.name = "Ada <b onclick=\"x\">&amp; \u{0}'Bo'</b>".into();
    let o = options(false, Paper::Letter);
    let html = render_html_composed(
        &c,
        &s,
        &o,
        &SheetContent::default(),
        &hostile_layout(),
        &SheetLook::default(),
    )
    .expect("html");
    for bad in ["<script", "<img", "<b ", "</b>", "\u{0}"] {
        assert!(!html.contains(bad), "unescaped {bad:?}");
    }
    assert!(
        html.contains("&lt;img src=x onerror=alert"),
        "the title is shown, escaped"
    );
    assert!(html.contains("&lt;b onclick=&quot;x&quot;&gt;&amp;amp;"));
    // The only elements are the emitter's own.
    let tags: std::collections::BTreeSet<&str> = html
        .split('<')
        .skip(1)
        .map(|t| t.split([' ', '>', '/']).next().unwrap_or(""))
        .filter(|t| !t.is_empty())
        .collect();
    let allowed = [
        "!doctype", "html", "head", "meta", "title", "style", "body", "svg", "defs", "g", "path",
        "div", "section", "text", "rect", "line", "use", "clipPath", "image", "pattern",
    ];
    for t in &tags {
        assert!(allowed.contains(t), "unexpected element <{t}>");
    }
}

#[test]
fn html_is_deterministic_and_self_contained() {
    let (c, s) = character(true);
    let o = options(true, Paper::Letter);
    let l = layout(BOREALIS_ID, true);
    let look = SheetLook {
        design: DesignChoice::Auto,
        art_amount: 100,
    };
    let run = || render_html_composed(&c, &s, &o, &SheetContent::default(), &l, &look).unwrap();
    let a = run();
    assert_eq!(a, run());
    assert!(a.contains("font-src data:"));
    assert!(
        !a.contains("http://")
            || a.matches("http://").count()
                == a.matches("xmlns=\"http://www.w3.org/2000/svg\"").count()
    );
    assert!(!a.contains("https://"));
    assert!(!a.contains("<script"));
    assert!(a.contains("@font-face{font-family:bF1;src:url(data:font/ttf;base64,"));
    assert!(a.contains("data-field=\"char.name\""));
}

#[test]
fn preview_reports_pages_blocks_and_design() {
    let (c, s) = character(false);
    let mut o = options(false, Paper::Letter);
    o.cards.spell = true;
    let l = layout(BOREALIS_ID, false);
    let look = SheetLook {
        design: DesignChoice::Auto,
        art_amount: 45,
    };
    let p = compose_preview(&c, &s, &o, &SheetContent::default(), &l, &look).expect("preview");
    assert_eq!(p.pages.len(), p.page_count);
    assert_eq!(p.pages[0].kind, PageKind::Designed(0));
    assert_eq!(p.pages.last().map(|x| x.kind), Some(PageKind::Cards));
    for (i, page) in p.pages.iter().enumerate() {
        assert_eq!(page.number, i + 1);
        assert_eq!(page.html.matches("<section class=\"page").count(), 1);
        assert!(page.html.starts_with("<!doctype html>"));
    }
    assert!(p.blocks.iter().any(|b| b.block_id == "p1-abilities"));
    assert_eq!(p.design.id, "class.wizard");
    assert!(p.design.reason.contains("Wizard"), "{}", p.design.reason);
    assert!(p.ink_use.percent > 0.0);
    let json = serde_json::to_value(&p).expect("serialises");
    assert_eq!(json["pages"][0]["kind"]["type"], "designed");
    assert!(json["blocks"][0]["fittedSize"].is_number());
}
