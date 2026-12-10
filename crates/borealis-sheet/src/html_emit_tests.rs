//! Structural parity of the HTML emitter with the display list (spec §20 "Parity", the Rust side;
//! the raster side runs in WebKit: `ui/src/test/sheet-composed-parity.test.ts`): every text run
//! of every page is placed at the PDF's position in the PDF's size, style and colour, every form
//! field is there with its value, structure becomes roles, and the embedded fonts cover the text.

use crate::compose::{compose, ArtLook, ComposeOptions};
use crate::design::svg::{hex, num};
use crate::design::{resolve_design, DesignChoice};
use crate::html_emit::{emit_document, esc, EmitDoc, EmitPage};
use crate::html_emit_fonts::style_class;
use crate::model_fixtures as fx;
use crate::model_types::SpellFactsMap;
use crate::pdf::{PageOp, PdfPage, BASELINE};
use crate::pdf_form::{value_lines, FieldKind};
use crate::sheet_layout::{builtin_layouts, Layout};
use crate::sheet_render::layout_options;
use crate::{Paper, SheetOptions, SheetTheme};

fn options_for(o: &SheetOptions) -> ComposeOptions {
    ComposeOptions {
        lopts: layout_options(o),
        pages: o.pages,
        include_unprepared: true,
        legacy_spellcasting: false,
        art: None,
    }
}

fn composed(
    pair: &(
        borealis_character::Character,
        borealis_engine::CharacterSnapshot,
    ),
    layout: &Layout,
    o: &SheetOptions,
    amount: u8,
) -> Vec<PdfPage> {
    let d = crate::sheet_data_for(&pair.0, &pair.1, &SpellFactsMap::new(), o.edition);
    let design = resolve_design(&DesignChoice::Auto, &pair.1.classes).design;
    let co = ComposeOptions {
        art: Some(ArtLook::new(design, amount, false)),
        ..options_for(o)
    };
    let mut pages = compose(&d, layout, &co).pages;
    crate::layout::footers(
        &mut pages,
        &crate::layout::Grid::new(o.paper),
        &d,
        o.theme == SheetTheme::Ink,
    );
    pages
}

fn emit(pages: &[PdfPage], paper: Paper) -> String {
    let list: Vec<EmitPage<'_>> = pages
        .iter()
        .enumerate()
        .map(|(i, page)| EmitPage {
            page,
            number: i + 1,
            kind: "designed",
        })
        .collect();
    emit_document(
        &EmitDoc {
            paper,
            lang: "en",
            title: "t",
            images: &[],
        },
        &list,
    )
}

fn text_el(
    x: f32,
    base: f32,
    size: f32,
    style: crate::fonts::Style,
    color: crate::pdf_draw::Rgb,
    text: &str,
) -> String {
    format!(
        "<text x=\"{}\" y=\"{}\" font-size=\"{}\" class=\"{}\" fill=\"{}\">{}</text>",
        num(x),
        num(base),
        num(size),
        style_class(style),
        hex(color),
        esc(text)
    )
}

/// The elements the page's ops must produce, in order: text runs and field values.
fn expected(page: &PdfPage) -> Vec<String> {
    let mut out = Vec::new();
    for op in &page.ops {
        match op {
            PageOp::Text {
                x,
                y,
                size,
                style,
                color,
                text,
            } if !text.trim().is_empty() => {
                out.push(text_el(
                    *x,
                    y + size * BASELINE,
                    *size,
                    *style,
                    *color,
                    text,
                ));
            }
            PageOp::Field(f) => {
                out.push(format!("data-field=\"{}\"", esc(&f.name)));
                if let FieldKind::Text(t) = &f.kind {
                    if !t.value.trim().is_empty() {
                        for line in value_lines(t, f.w, f.h)
                            .0
                            .into_iter()
                            .filter(|l| !l.text.trim().is_empty())
                        {
                            out.push(text_el(
                                line.x, line.base, t.size, t.style, t.color, &line.text,
                            ));
                        }
                    }
                }
            }
            _ => {}
        }
    }
    out
}

#[test]
fn every_text_run_and_field_lands_where_the_pdf_puts_it() {
    let chars = [fx::wizard_2014(), fx::wizard_2024(), fx::busy_caster_2014()];
    for layout in builtin_layouts() {
        for pair in &chars {
            for (paper, theme) in [
                (Paper::Letter, SheetTheme::Colour),
                (Paper::A4, SheetTheme::Ink),
            ] {
                let o = SheetOptions {
                    paper,
                    theme,
                    ..SheetOptions::default()
                };
                let pages = composed(pair, &layout, &o, 100);
                let html = emit(&pages, paper);
                let sections: Vec<&str> = html.split("<section ").skip(1).collect();
                assert_eq!(sections.len(), pages.len(), "{}", layout.id);
                for (n, (page, section)) in pages.iter().zip(&sections).enumerate() {
                    let mut at = 0;
                    for want in expected(page) {
                        let Some(found) = section[at..].find(&want) else {
                            panic!(
                                "{} page {}: missing or out of order: {want}",
                                layout.id,
                                n + 1
                            );
                        };
                        at += found + want.len();
                    }
                    // Nothing else draws text.
                    let texts = expected(page)
                        .iter()
                        .filter(|e| e.starts_with("<text"))
                        .count();
                    assert_eq!(
                        section.matches("<text ").count(),
                        texts,
                        "{} page {}",
                        layout.id,
                        n + 1
                    );
                }
                // Elements balance.
                assert_eq!(
                    html.matches("<g").count() - html.matches("<g/").count(),
                    html.matches("</g>").count()
                );
                assert_eq!(html.matches("<svg").count(), html.matches("</svg>").count());
            }
        }
    }
}

#[test]
fn structure_becomes_roles_and_art_is_hidden() {
    let layout = builtin_layouts().into_iter().next().expect("borealis 2024");
    let o = SheetOptions::default();
    let pages = composed(&fx::wizard_2024(), &layout, &o, 45);
    let html = emit(&pages, Paper::Letter);
    assert!(html.contains("role=\"heading\" aria-level=\"2\""));
    assert!(html.contains("role=\"heading\" aria-level=\"1\""));
    assert!(html.contains("role=\"table\""));
    assert!(html.contains("role=\"row\""));
    assert!(html.contains("<g aria-hidden=\"true\">"));
    // Design layers (the wizard design's frame, corners, marks...) are defined once and reused.
    let uses = html.matches("<use href=\"#da").count();
    let defs = html.matches("<g id=\"da").count();
    assert!(defs > 0 && uses > defs, "{defs} defs, {uses} uses");
    // So are today's art pieces (the general design at 45 draws them).
    let general = crate::design::catalogue::general();
    let co = ComposeOptions {
        art: Some(ArtLook::new(general, 45, false)),
        ..options_for(&o)
    };
    let pair = fx::wizard_2024();
    let d = crate::sheet_data_for(&pair.0, &pair.1, &SpellFactsMap::new(), o.edition);
    let html = emit(&compose(&d, &layout, &co).pages, Paper::Letter);
    let uses = html.matches("<use href=\"#ap").count();
    let defs = html.matches("<g id=\"ap").count();
    assert!(defs > 0 && uses > defs, "{defs} defs, {uses} uses");
}

#[test]
fn design_layers_are_symbols_drawn_like_the_inline_placement() {
    let layout = builtin_layouts().into_iter().next().expect("borealis 2024");
    let o = SheetOptions::default();
    let pages = composed(&fx::wizard_2024(), &layout, &o, 100);
    let html = emit(&pages, Paper::Letter);
    let mut forms = 0;
    for op in pages.iter().flat_map(|p| &p.ops) {
        let Some((form, use_el)) = crate::design::svg::placement_use(op) else {
            continue;
        };
        forms += 1;
        assert!(html.contains(&use_el));
        let def = crate::design::svg::form_def(form);
        assert_eq!(html.matches(&def).count(), 1, "each form is defined once");
        // The inline placement draws the same form.
        let inline = crate::design::placement_svg(op).expect("inline");
        let body = def.trim_start_matches(|c| c != '>').trim_start_matches('>');
        assert!(inline.contains(body.trim_end_matches("</g>")));
    }
    assert!(forms > 0, "the design draws layers at 100");
}

#[test]
fn embedded_fonts_cover_every_character_drawn() {
    let layout = builtin_layouts().into_iter().next().expect("borealis 2024");
    let mut pair = fx::wizard_2024();
    pair.0.meta.name = "Zoë Ïsolde-Brühl".into();
    let pages = composed(&pair, &layout, &SheetOptions::default(), 45);
    let html = emit(&pages, Paper::Letter);
    // Decode every face and collect the characters its cmap maps.
    let mut fonts: std::collections::HashMap<String, Vec<u8>> = std::collections::HashMap::new();
    for rule in html.split("@font-face{font-family:").skip(1) {
        let (family, rest) = rule.split_once(';').expect("family");
        let b64 = rest
            .split("base64,")
            .nth(1)
            .and_then(|r| r.split(')').next())
            .expect("data");
        fonts.insert(
            family.to_string(),
            crate::base64::decode(b64).expect("base64"),
        );
    }
    let class_families = |class: &str| -> Vec<String> {
        let rule = html
            .split(&format!(".{class}{{font-family:"))
            .nth(1)
            .expect("class rule");
        rule.split('}')
            .next()
            .unwrap_or("")
            .split(',')
            .map(str::to_string)
            .collect()
    };
    for el in html.split("<text ").skip(1) {
        let class = el
            .split("class=\"")
            .nth(1)
            .and_then(|r| r.split('"').next())
            .expect("class");
        let text = el
            .split('>')
            .nth(1)
            .and_then(|r| r.split('<').next())
            .expect("text");
        let text = text
            .replace("&amp;", "&")
            .replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&quot;", "\"")
            .replace("&#39;", "'");
        let families = class_families(class);
        for c in text.chars().filter(|c| !c.is_whitespace()) {
            let covered = families.iter().filter_map(|f| fonts.get(f)).any(|data| {
                ttf_parser::Face::parse(data, 0).is_ok_and(|f| f.glyph_index(c).is_some())
            });
            assert!(covered, "{c:?} in class {class} has no embedded glyph");
        }
    }
}
