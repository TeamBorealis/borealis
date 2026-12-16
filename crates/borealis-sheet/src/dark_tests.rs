use super::*;

fn dark() -> Palette {
    Palette::of(SheetTheme::Dark)
}

#[test]
fn dark_palette_meets_wcag_aa_on_its_page() {
    let p = dark();
    for (name, c, min) in [
        ("ink", p.ink, TEXT_CONTRAST),
        ("ink2", p.ink2, TEXT_CONTRAST),
        ("gold", p.gold, TEXT_CONTRAST),
        ("teal", p.teal, TEXT_CONTRAST),
        ("rule", p.rule, RULE_CONTRAST),
    ] {
        let r = contrast(c, p.paper);
        assert!(
            r >= min,
            "{name} {c:?} is {r:.2}:1 on the dark page (needs {min}:1)"
        );
    }
    // The secondary ink is dimmer than the ink, and rules dimmer than both.
    assert!(contrast(p.ink2, p.paper) < contrast(p.ink, p.paper));
    assert!(contrast(p.rule, p.paper) < contrast(p.ink2, p.paper));
    // A dark page: near black.
    assert!(
        luminance(p.paper) < 0.03,
        "{:?} is not a dark page",
        p.paper
    );
    assert!(!p.ink_mode);
}

#[test]
fn colour_and_ink_palettes_are_unchanged() {
    let c = Palette::of(SheetTheme::Colour);
    assert_eq!(c, Palette::new(false));
    assert_eq!(c.paper, (1.0, 1.0, 1.0));
    assert_eq!(c.ink, crate::layout::grid::hex(0x1F272B));
    assert_eq!(c.gold, crate::layout::grid::hex(0xB38000));
    let i = Palette::of(SheetTheme::Ink);
    assert_eq!(i, Palette::new(true));
    assert!(i.ink_mode);
}

#[test]
fn palette_roles_map_to_the_dark_palette() {
    let (c, d) = (Palette::of(SheetTheme::Colour), dark());
    for (from, to) in [
        (c.paper, d.paper),
        (c.ink, d.ink),
        (c.ink2, d.ink2),
        (c.rule, d.rule),
        (c.gold, d.gold),
        (c.teal, d.teal),
        (crate::pdf_form::FIELD_INK, d.ink),
        (BLACK, d.ink),
        (WHITE, d.paper),
    ] {
        assert_eq!(dark_rgb(from), to, "{from:?}");
    }
}

#[test]
fn other_colours_keep_their_contrast_and_order() {
    let page = dark().paper;
    let cap = contrast(dark().ink, page);
    let mut last = 0.0;
    // Greys from white to black: contrast on the dark page follows contrast on white paper.
    for v in [0.98_f32, 0.9, 0.8, 0.7, 0.6, 0.5, 0.4, 0.3, 0.2] {
        let c = (v, v, v);
        let on_white = contrast(c, WHITE);
        let on_dark = contrast(dark_rgb(c), page);
        assert!(
            (on_dark - on_white.min(cap)).abs() < 0.05,
            "{v}: {on_white:.2} on white, {on_dark:.2} on dark"
        );
        assert!(on_dark >= last, "{v}: order lost");
        last = on_dark;
    }
    // A hue survives: a class accent stays reddish.
    let red = dark_rgb((0.6, 0.1, 0.1));
    assert!(red.0 > red.1 && red.0 > red.2, "{red:?}");
}

#[test]
fn text_is_never_dark_on_dark() {
    let page = dark().paper;
    for v in [0.0_f32, 0.2, 0.4, 0.5, 0.55] {
        for c in [(v, v, v), (v, v * 0.5, 0.1), (0.1, v, v)] {
            let r = contrast(dark_text(c), page);
            assert!(r >= TEXT_CONTRAST, "{c:?} -> {r:.2}:1");
        }
    }
    // Faint text (the rule grey) is lifted to the floor and stays dimmer than the secondary ink.
    let faint = contrast(dark_text(Palette::of(SheetTheme::Colour).rule), page);
    assert!(
        faint >= TEXT_CONTRAST && faint < contrast(dark().ink2, page),
        "{faint:.2}"
    );
    // Even white text cannot vanish into the page.
    assert!(contrast(dark_text(WHITE), page) >= TEXT_CONTRAST);
}

#[test]
fn darken_fills_the_page_and_maps_every_colour() {
    let c = Palette::of(SheetTheme::Colour);
    let mut pages = vec![PdfPage {
        ops: vec![
            PageOp::Text {
                x: 0.0,
                y: 0.0,
                size: 9.0,
                style: crate::fonts::Style::Sans,
                color: c.ink,
                text: "Hit points".into(),
            },
            PageOp::Line {
                x1: 0.0,
                y1: 0.0,
                x2: 10.0,
                y2: 0.0,
                color: c.rule,
                width: 0.5,
            },
            PageOp::Art {
                piece: art::piece(ArtSet::Colour, ArtId::Divider),
                x: 0.0,
                y: 0.0,
                sx: 1.0,
                sy: 1.0,
            },
        ],
        struct_parents: None,
    }];
    darken(&mut pages, Paper::A4);
    let ops = &pages[0].ops;
    let PageOp::Rect { w, h, fill, .. } = &ops[1] else {
        panic!("no page fill: {:?}", ops[1]);
    };
    assert!(*w > 595.0 && *h > 842.0);
    assert_eq!(*fill, Some(dark().paper));
    assert!(matches!(&ops[3], PageOp::Text { color, .. } if *color == dark().ink));
    assert!(matches!(&ops[4], PageOp::Line { color, .. } if *color == dark().rule));
    let PageOp::Art { piece, .. } = &ops[5] else {
        panic!("art lost");
    };
    let src = art::piece(ArtSet::Colour, ArtId::Divider);
    assert!(
        !std::ptr::eq(*piece, src),
        "the divider kept its light colours"
    );
    assert_eq!(piece.paths.len(), src.paths.len());
}

#[test]
fn dark_art_pieces_are_shared_and_stand_out_from_the_page() {
    let page = dark().paper;
    for set in [ArtSet::Colour, ArtSet::Ink] {
        for id in ArtId::ALL {
            let src = art::piece(set, id);
            let d = dark_piece(src);
            assert!(std::ptr::eq(d, dark_piece(src)), "{id:?} recoloured twice");
            let f = |c: art::Rgb| {
                (
                    f32::from(c[0]) / 255.0,
                    f32::from(c[1]) / 255.0,
                    f32::from(c[2]) / 255.0,
                )
            };
            for (a, b) in src.paths.iter().zip(d.paths) {
                // Every visible stroke that stood out on white stands out on the dark page.
                if let (Some(sa), Some(sb)) = (a.stroke, b.stroke) {
                    let before = contrast(f(sa.rgb), WHITE);
                    let after = contrast(f(sb.rgb), page);
                    assert!(
                        after + 0.1 >= before.min(contrast(dark().ink, page)),
                        "{id:?}: {before:.2} -> {after:.2}"
                    );
                }
            }
        }
    }
}

#[test]
fn dark_fields_are_light_on_a_transparent_widget() {
    use crate::pdf_form::{CheckField, TextField};
    let mut m = Mapper::default();
    let c = Palette::of(SheetTheme::Colour);
    let t = m.field(FormField::new(
        "hp",
        0.0,
        0.0,
        40.0,
        12.0,
        FieldKind::Text(TextField::new("", 9.0)),
    ));
    let FieldKind::Text(tf) = &t.kind else {
        unreachable!()
    };
    assert_eq!(tf.color, dark().ink);
    assert_eq!(t.widget_colours, Some(WidgetColours::default()));
    let mut cf = CheckField::new(true);
    cf.color = c.gold;
    let k = m.field(FormField::new(
        "ds",
        0.0,
        0.0,
        8.0,
        8.0,
        FieldKind::Check(cf),
    ));
    let FieldKind::Check(kf) = &k.kind else {
        unreachable!()
    };
    assert_eq!(kf.color, dark().gold);
}
