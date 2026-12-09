//! #103: line breaks in feature text show the same in the HTML preview as in the PDF.

use super::{render_sheet, HtmlOptions};
use crate::fonts::Style;
use crate::model_fixtures::{cleric_2014, wizard_2024};
use crate::model_types::{SheetData, SpellFactsMap};

/// Wide enough that only paragraph breaks end a PDF line.
const NO_WRAP: f32 = 1.0e6;

/// Feature texts with carriage returns (`&#13;` in imported XML) next to real line breaks.
const TEXTS: &[&str] = &[
    "Alpha one.\rAlpha two.",
    "Beta one.\r\nBeta two.",
    "Gamma one.\r\rGamma two.",
    "Delta one. \r Delta two.\n\nDelta three.",
    "Epsilon one.\nEpsilon two.\r\n\r\nEpsilon three.\r",
];

/// The lines the PDF draws for a multi-line value, by the PDF's own wrap.
fn pdf_lines(text: &str) -> Vec<String> {
    crate::pdf_form::wrap(text, Style::Sans, 7.4, NO_WRAP)
}

/// The lines a browser shows for the element source `src` under `white-space: pre-line` (the
/// `.feat .txt` rule): the HTML parser first turns every CR LF pair and lone CR into LF (input
/// stream preprocessing), then each LF breaks the line and other white space collapses.
fn preview_lines(src: &str) -> Vec<String> {
    src.replace("\r\n", "\n")
        .replace('\r', "\n")
        .split('\n')
        .map(|l| l.split_whitespace().collect::<Vec<_>>().join(" "))
        .collect()
}

/// Source of the feature text span holding `marker` in `html`.
fn text_span<'a>(html: &'a str, marker: &str) -> &'a str {
    let at = html
        .find(marker)
        .unwrap_or_else(|| panic!("{marker} is on the sheet"));
    let start = html[..at].rfind('>').map_or(0, |i| i + 1);
    let end = at + html[at..].find("</span>").expect("the span closes");
    &html[start..end]
}

fn sheet_with(
    pair: &(
        borealis_character::Character,
        borealis_engine::CharacterSnapshot,
    ),
) -> SheetData {
    let mut d = crate::sheet_data(&pair.0, &pair.1, &SpellFactsMap::new());
    assert!(
        d.features.len() >= TEXTS.len(),
        "enough features to carry the texts"
    );
    for (f, text) in d.features.iter_mut().zip(TEXTS) {
        f.text = (*text).to_string();
        f.summary = f.text.clone();
        f.tables.clear();
    }
    d
}

#[test]
fn carriage_returns_break_lines_in_the_preview_only_where_the_pdf_does() {
    for pair in [wizard_2024(), cleric_2014()] {
        let html = render_sheet(&sheet_with(&pair), &HtmlOptions::default());
        for text in TEXTS {
            let marker = text.split(' ').next().unwrap_or_default();
            let shown = preview_lines(text_span(&html, marker));
            assert_eq!(shown, pdf_lines(text), "{text:?}");
        }
    }
}
