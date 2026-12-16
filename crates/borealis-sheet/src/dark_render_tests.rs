//! S17: the Dark sheet. Every design, built-in layout (Borealis, Classic, Compact) and paper prints
//! on the dark page with nothing dark on dark: every drawn text and field value stands at least
//! 4.5:1 against the page, check marks and rules at least 3:1, and no art keeps its light-paper
//! colours. Colour and Ink are untouched (their parity guard is `compose::tests`).

use super::*;
use crate::art::{self, ArtId, ArtSet};
use crate::dark::{contrast, RULE_CONTRAST, TEXT_CONTRAST};
use crate::design::catalogue::designs;
use crate::design::DesignChoice;
use crate::layout::grid::Palette;
use crate::model_fixtures_demo as demo;
use crate::pdf::{PageOp, PdfPage};
use crate::pdf_form::FieldKind;
use crate::sheet_layout::{builtin_for, LayoutEdition, BOREALIS_ID, CLASSIC_ID};
use crate::{CardKinds, Paper, SheetTheme};

const COMPACT_ID: &str = "builtin:compact";

fn dark_options(paper: Paper) -> SheetOptions {
    SheetOptions {
        paper,
        theme: SheetTheme::Dark,
        form_fillable: true,
        cards: CardKinds {
            spell: true,
            item: true,
            attack: true,
            feature: true,
        },
        ..SheetOptions::default()
    }
}

fn is_light_piece(p: &art::ArtPiece) -> bool {
    [ArtSet::Colour, ArtSet::Ink].into_iter().any(|set| {
        ArtId::ALL
            .iter()
            .any(|&id| std::ptr::eq(p, art::piece(set, id)))
    })
}

/// What reads badly on one page.
fn problems(label: &str, n: usize, page: &PdfPage, paper: Paper) -> Vec<String> {
    let d = Palette::of(SheetTheme::Dark);
    let (pw, ph) = paper.points();
    let mut out = Vec::new();
    let filled = matches!(
        &page.ops[..],
        [PageOp::BeginArtifact, PageOp::Rect { x, y, w, h, fill: Some(f), .. }, PageOp::EndMarked, ..]
            if *f == d.paper && *x <= 0.0 && *y <= 0.0 && x + w >= pw && y + h >= ph
    );
    if !filled {
        out.push(format!("{label} p{n}: the page is not filled dark"));
    }
    let mut low = |what: &str, c: (f32, f32, f32), min: f32| {
        let r = contrast(c, d.paper);
        if r < min {
            out.push(format!("{label} p{n}: {what} {c:?} is {r:.2}:1"));
        }
    };
    for op in &page.ops {
        match op {
            PageOp::Text { color, text, .. } => {
                low(&format!("text {text:?}"), *color, TEXT_CONTRAST)
            }
            PageOp::Field(f) => match &f.kind {
                FieldKind::Text(t) => low(&format!("field {}", f.name), t.color, TEXT_CONTRAST),
                FieldKind::Check(c) => low(&format!("check {}", f.name), c.color, RULE_CONTRAST),
            },
            PageOp::Line { color, .. } => low("rule", *color, 1.0),
            _ => {}
        }
    }
    for op in &page.ops {
        match op {
            PageOp::Art { piece, .. } if is_light_piece(piece) => {
                out.push(format!("{label} p{n}: a light-paper art piece"));
            }
            PageOp::DesignArt(p) if !p.form.key.ends_with("~dark") => {
                out.push(format!(
                    "{label} p{n}: design art {} kept its colours",
                    p.form.key
                ));
            }
            PageOp::Field(f) if f.widget_colours.is_none() => {
                out.push(format!("{label} p{n}: field {} has no /MK", f.name));
            }
            _ => {}
        }
    }
    out
}

fn check(
    label: &str,
    (c, snap, content): (
        &borealis_character::Character,
        &CharacterSnapshot,
        &SheetContent,
    ),
    layout: &Layout,
    look: &SheetLook,
    paper: Paper,
) -> Vec<String> {
    let b = build(c, snap, &dark_options(paper), content, layout, look).expect("builds");
    b.composed
        .pages
        .iter()
        .enumerate()
        .flat_map(|(n, p)| problems(label, n + 1, p, paper))
        .collect()
}

fn loaded(
    text: &str,
) -> (
    borealis_character::Character,
    CharacterSnapshot,
    SheetContent,
) {
    let (c, snap, facts) = demo::loaded(text);
    let content = SheetContent {
        spell_facts: facts,
        ..SheetContent::default()
    };
    (c, snap, content)
}

#[test]
fn every_design_prints_dark_with_nothing_dark_on_dark() {
    let mut found = Vec::new();
    for (who, text, edition) in [
        ("seraphine", demo::SERAPHINE, LayoutEdition::Y2024),
        ("brannoc", demo::BRANNOC, LayoutEdition::Y2014),
    ] {
        let (c, snap, content) = loaded(text);
        let borealis = builtin_for(BOREALIS_ID, edition).expect("borealis");
        for d in designs() {
            for paper in [Paper::Letter, Paper::A4] {
                let look = SheetLook {
                    design: DesignChoice::Id(d.id.clone()),
                    art_amount: 100,
                };
                let label = format!("{who} {} {paper:?}", d.id);
                found.extend(check(
                    &label,
                    (&c, &snap, &content),
                    &borealis,
                    &look,
                    paper,
                ));
            }
        }
        for id in [CLASSIC_ID, COMPACT_ID] {
            let layout = builtin_for(id, edition)
                .or_else(|| builtin_for(id, LayoutEdition::Any))
                .expect("built-in layout");
            for paper in [Paper::Letter, Paper::A4] {
                for amount in [0, 45, 100] {
                    let look = SheetLook {
                        design: DesignChoice::Auto,
                        art_amount: amount,
                    };
                    let label = format!("{who} {id} art {amount} {paper:?}");
                    found.extend(check(&label, (&c, &snap, &content), &layout, &look, paper));
                }
            }
        }
    }
    found.dedup();
    assert!(
        found.is_empty(),
        "{} problems:\n{}",
        found.len(),
        found.join("\n")
    );
}

#[test]
fn dark_leaves_colour_and_ink_untouched() {
    let (c, snap, content) = loaded(demo::SERAPHINE);
    let layout = builtin_for(BOREALIS_ID, LayoutEdition::Y2024).expect("borealis");
    let look = SheetLook::default();
    for theme in [SheetTheme::Colour, SheetTheme::Ink] {
        let o = SheetOptions {
            theme,
            ..dark_options(Paper::Letter)
        };
        let b = build(&c, &snap, &o, &content, &layout, &look).expect("builds");
        for page in &b.composed.pages {
            assert!(
                !matches!(page.ops.get(1), Some(PageOp::Rect { fill: Some(f), .. }) if *f == Palette::of(SheetTheme::Dark).paper),
                "{theme:?} got the dark page"
            );
            for op in &page.ops {
                if let PageOp::Field(f) = op {
                    assert!(
                        f.widget_colours.is_none(),
                        "{theme:?} field {} got /MK",
                        f.name
                    );
                }
            }
        }
    }
}

/// The Dark review set (S17): Seraphine Vale (2024) and Brannoc Ironvale (2014) in the Borealis
/// design and their class design (Auto, at 45 and at 100), on Letter and A4, and in the Compact layout, as PDFs
/// for the review page. Ignored by default; run with an output folder:
/// `DARK_REVIEW_OUT=/some/dir cargo test -p borealis-sheet --lib dark_review_set -- --ignored`
/// then rasterise them (`pdftoppm -r 60 -png`).
#[test]
#[ignore = "writes the Dark review set to DARK_REVIEW_OUT"]
fn dark_review_set() {
    let Ok(out) = std::env::var("DARK_REVIEW_OUT") else {
        return;
    };
    std::fs::create_dir_all(&out).expect("output folder");
    for (who, text, edition) in [
        ("seraphine", demo::SERAPHINE, LayoutEdition::Y2024),
        ("brannoc", demo::BRANNOC, LayoutEdition::Y2014),
    ] {
        let (c, snap, content) = loaded(text);
        let borealis = builtin_for(BOREALIS_ID, edition).expect("borealis");
        let compact = builtin_for(COMPACT_ID, LayoutEdition::Any).expect("compact");
        let runs = [
            (
                "borealis",
                &borealis,
                DesignChoice::General,
                DEFAULT_ART_AMOUNT,
            ),
            ("class", &borealis, DesignChoice::Auto, DEFAULT_ART_AMOUNT),
            (
                "class-art100",
                &borealis,
                DesignChoice::Auto,
                MAX_ART_AMOUNT,
            ),
            ("compact", &compact, DesignChoice::Auto, DEFAULT_ART_AMOUNT),
        ];
        for (name, layout, design, art_amount) in runs {
            for (paper, tag) in [(Paper::Letter, "letter"), (Paper::A4, "a4")] {
                let look = SheetLook {
                    design: design.clone(),
                    art_amount,
                };
                let pdf =
                    render_pdf_composed(&c, &snap, &dark_options(paper), &content, layout, &look)
                        .expect("renders");
                std::fs::write(format!("{out}/{who}-{name}-{tag}.pdf"), pdf).expect("writes");
            }
        }
    }
}
