//! The Dark theme (S17, the user-approved exception to S14's white paper): a dark page with light
//! ink, for reading the sheet on screen (online play), and printable.
//!
//! A Dark sheet is the Colour sheet with one colour map applied to every finished page, so the
//! layout, the art and the fields are exactly the Colour sheet's and Colour and Ink are untouched.
//! The map has two parts:
//!
//! - **Palette roles** go to the Dark palette ([`Palette::of`]): paper, ink, secondary ink, rules,
//!   gold and teal (and Classic's pure black and white).
//! - **Every other colour** (the design art, accents, washes, tints) keeps its contrast: a colour
//!   that stood `r`:1 against white paper stands `r`:1 against the dark page (capped at the dark
//!   ink's), with its hue. Light washes stay faint, strong strokes stay strong, and text that read
//!   on white reads on dark. Near the page the hue leans to the page's slate.
//!
//! Text gets a floor on top: drawn text and field text are lifted to at least 4.5:1 against the
//! page, so nothing is dark on dark. Text the Colour sheet prints faintly on purpose (the rule-grey
//! numbers of spell levels a character has no slots for) stays the faintest text, at 4.5:1.

use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use crate::art::{self, ArtId, ArtPiece, ArtSet};
use crate::layout::grid::Palette;
use crate::pdf::{PageOp, PdfPage};
use crate::pdf_art::{ArtForm, FormPlacement, Tile};
use crate::pdf_draw::{Paint, Rgb};
use crate::pdf_form::{FieldKind, FormField, WidgetColours};
use crate::{Paper, SheetTheme};

/// WCAG AA contrast for body text.
pub(crate) const TEXT_CONTRAST: f32 = 4.5;
/// WCAG AA contrast for large text and rules.
#[cfg(test)]
pub(crate) const RULE_CONTRAST: f32 = 3.0;
/// Two colours are one palette role when every channel is this close (PDF operands carry three
/// decimals; the form ink constant is rounded).
const SAME: f32 = 0.004;
/// The page fill reaches past the page edge by this much (no hairline at the edge).
const BLEED: f32 = 1.0;
/// Steps of the lightness search.
const SEARCH_STEPS: usize = 28;

const WHITE: Rgb = (1.0, 1.0, 1.0);
const BLACK: Rgb = (0.0, 0.0, 0.0);

fn lin(v: f32) -> f32 {
    if v <= 0.039_28 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

fn unlin(v: f32) -> f32 {
    if v <= 0.003_130_8 {
        v * 12.92
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    }
}

/// WCAG relative luminance.
pub(crate) fn luminance((r, g, b): Rgb) -> f32 {
    0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b)
}

/// WCAG contrast ratio of two colours.
pub(crate) fn contrast(a: Rgb, b: Rgb) -> f32 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// sRGB to OKLab.
fn oklab((r, g, b): Rgb) -> [f32; 3] {
    let (r, g, b) = (lin(r), lin(g), lin(b));
    let l = (0.412_221_47 * r + 0.536_332_55 * g + 0.051_445_99 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    [
        0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
        1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
        0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
    ]
}

/// OKLab to sRGB, clipped into the gamut.
fn from_oklab([l, a, b]: [f32; 3]) -> Rgb {
    let l_ = (l + 0.396_337_78 * a + 0.215_803_76 * b).powi(3);
    let m_ = (l - 0.105_561_346 * a - 0.063_854_17 * b).powi(3);
    let s_ = (l - 0.089_484_18 * a - 1.291_485_5 * b).powi(3);
    let ch = |v: f32| unlin(v.clamp(0.0, 1.0)).clamp(0.0, 1.0);
    (
        ch(4.076_741_7 * l_ - 3.307_711_6 * m_ + 0.230_969_94 * s_),
        ch(-1.268_438 * l_ + 2.609_757_4 * m_ - 0.341_319_38 * s_),
        ch(-0.004_196_086_3 * l_ - 0.703_418_6 * m_ + 1.707_614_7 * s_),
    )
}

fn same(a: Rgb, b: Rgb) -> bool {
    (a.0 - b.0).abs() < SAME && (a.1 - b.1).abs() < SAME && (a.2 - b.2).abs() < SAME
}

/// The Dark colour of a Colour-palette role, if `c` is one.
fn role(c: Rgb) -> Option<Rgb> {
    let (from, to) = (
        Palette::of(SheetTheme::Colour),
        Palette::of(SheetTheme::Dark),
    );
    [
        (from.paper, to.paper),
        (from.ink, to.ink),
        (from.ink2, to.ink2),
        (from.rule, to.rule),
        (from.gold, to.gold),
        (from.teal, to.teal),
        (WHITE, to.paper),
        (BLACK, to.ink),
    ]
    .into_iter()
    .find(|(f, _)| same(*f, c))
    .map(|(_, t)| t)
}

/// The colour of hue `c` (OKLab a, b) whose luminance is `target`, leaning to the page's hue by
/// `lean` (0 = own hue, 1 = the page's).
fn with_luminance(c: Rgb, target: f32, lean: f32) -> Rgb {
    let page = oklab(Palette::of(SheetTheme::Dark).paper);
    let own = oklab(c);
    let a = own[1] + (page[1] - own[1]) * lean;
    let b = own[2] + (page[2] - own[2]) * lean;
    let (mut lo, mut hi) = (0.0_f32, 1.0_f32);
    for _ in 0..SEARCH_STEPS {
        let mid = (lo + hi) / 2.0;
        if luminance(from_oklab([mid, a, b])) < target {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    from_oklab([(lo + hi) / 2.0, a, b])
}

/// The colour standing `r`:1 against the dark page, in the hue of `c`.
fn at_contrast(c: Rgb, r: f32) -> Rgb {
    let dark = Palette::of(SheetTheme::Dark);
    let cap = contrast(dark.ink, dark.paper);
    let r = r.clamp(1.0, cap);
    let target = r * (luminance(dark.paper) + 0.05) - 0.05;
    // Faint tones take the page's slate; strong ones keep their own hue.
    let lean = 1.0 - ((r - 1.0) / (cap - 1.0)).clamp(0.0, 1.0);
    with_luminance(c, target, lean * lean)
}

/// The Dark colour of a drawing colour (fills, strokes, art).
pub(crate) fn dark_rgb(c: Rgb) -> Rgb {
    role(c).unwrap_or_else(|| at_contrast(c, contrast(c, WHITE)))
}

/// The Dark colour of a text colour: as [`dark_rgb`], at least [`TEXT_CONTRAST`] against the
/// page (no sheet text sits on a filled badge: S14 dropped the fills).
pub(crate) fn dark_text(c: Rgb) -> Rgb {
    let mapped = dark_rgb(c);
    let page = Palette::of(SheetTheme::Dark).paper;
    if contrast(mapped, page) >= TEXT_CONTRAST {
        mapped
    } else {
        at_contrast(c, TEXT_CONTRAST + 0.05)
    }
}

/// 8-bit art colour through [`dark_rgb`].
fn dark_u8(c: art::Rgb) -> art::Rgb {
    let f = |v: u8| f32::from(v) / 255.0;
    let (r, g, b) = dark_rgb((f(c[0]), f(c[1]), f(c[2])));
    let u = |v: f32| (v * 255.0).round().clamp(0.0, 255.0) as u8;
    [u(r), u(g), u(b)]
}

/// The shared art pieces of both sets, recoloured once per process.
fn dark_piece(p: &'static ArtPiece) -> &'static ArtPiece {
    static TABLE: OnceLock<Vec<(usize, &'static ArtPiece)>> = OnceLock::new();
    let table = TABLE.get_or_init(|| {
        [ArtSet::Colour, ArtSet::Ink]
            .into_iter()
            .flat_map(|set| ArtId::ALL.iter().map(move |&id| art::piece(set, id)))
            .map(|src| {
                let paths: Vec<_> = src.paths.iter().map(|q| q.recoloured(dark_u8)).collect();
                let piece = ArtPiece {
                    paths: Box::leak(paths.into_boxed_slice()),
                    ..*src
                };
                (
                    std::ptr::from_ref(src) as usize,
                    &*Box::leak(Box::new(piece)),
                )
            })
            .collect()
    });
    let key = std::ptr::from_ref(p) as usize;
    table
        .iter()
        .find(|(k, _)| *k == key)
        .map_or(p, |(_, dark)| dark)
}

/// Colours mapped so far in one document, and the recoloured design forms (shared by key).
#[derive(Default)]
struct Mapper {
    colours: HashMap<[u32; 3], Rgb>,
    texts: HashMap<[u32; 3], Rgb>,
    forms: HashMap<String, Arc<ArtForm>>,
}

fn key((r, g, b): Rgb) -> [u32; 3] {
    [r.to_bits(), g.to_bits(), b.to_bits()]
}

impl Mapper {
    fn rgb(&mut self, c: Rgb) -> Rgb {
        *self.colours.entry(key(c)).or_insert_with(|| dark_rgb(c))
    }

    fn text(&mut self, c: Rgb) -> Rgb {
        *self.texts.entry(key(c)).or_insert_with(|| dark_text(c))
    }

    fn paint(&mut self, p: Paint) -> Paint {
        Paint {
            fill: p.fill.map(|c| self.rgb(c)),
            stroke: p.stroke.map(|c| self.rgb(c)),
            ..p
        }
    }

    fn form(&mut self, form: &Arc<ArtForm>) -> Arc<ArtForm> {
        if let Some(f) = self.forms.get(&form.key) {
            return Arc::clone(f);
        }
        let mut paths = |ps: &[(crate::pdf_draw::Path, Paint)]| {
            ps.iter()
                .map(|(path, paint)| (path.clone(), self.paint(*paint)))
                .collect::<Vec<_>>()
        };
        let dark = Arc::new(ArtForm {
            key: format!("{}~dark", form.key),
            bounds: form.bounds,
            clip: form.clip,
            paths: paths(&form.paths),
            tile: form.tile.as_ref().map(|t| Tile {
                w: t.w,
                h: t.h,
                paths: paths(&t.paths),
                area: t.area,
            }),
        });
        self.forms.insert(form.key.clone(), Arc::clone(&dark));
        dark
    }

    fn field(&mut self, mut f: FormField) -> FormField {
        if let Some(frame) = &mut f.frame {
            frame.paint = self.paint(frame.paint);
        }
        match &mut f.kind {
            FieldKind::Text(t) => t.color = self.text(t.color),
            FieldKind::Check(c) => c.color = self.rgb(c.color),
        }
        // Transparent over the dark page, also where a viewer draws its own box while typing.
        f.widget_colours = Some(WidgetColours::default());
        f
    }

    fn op(&mut self, op: PageOp) -> PageOp {
        match op {
            PageOp::Text {
                x,
                y,
                size,
                style,
                color,
                text,
            } => PageOp::Text {
                x,
                y,
                size,
                style,
                color: self.text(color),
                text,
            },
            PageOp::Rect {
                x,
                y,
                w,
                h,
                fill,
                stroke,
                width,
            } => PageOp::Rect {
                x,
                y,
                w,
                h,
                fill: fill.map(|c| self.rgb(c)),
                stroke: stroke.map(|c| self.rgb(c)),
                width,
            },
            PageOp::Line {
                x1,
                y1,
                x2,
                y2,
                color,
                width,
            } => PageOp::Line {
                x1,
                y1,
                x2,
                y2,
                color: self.rgb(color),
                width,
            },
            PageOp::Path { path, paint } => PageOp::Path {
                path,
                paint: self.paint(paint),
            },
            PageOp::Art {
                piece,
                x,
                y,
                sx,
                sy,
            } => PageOp::Art {
                piece: dark_piece(piece),
                x,
                y,
                sx,
                sy,
            },
            PageOp::DesignArt(p) => PageOp::DesignArt(FormPlacement {
                form: self.form(&p.form),
                ..p
            }),
            PageOp::Field(f) => PageOp::Field(self.field(f)),
            other => other,
        }
    }
}

/// The dark page fill, as page furniture.
fn page_fill(paper: Paper) -> [PageOp; 3] {
    let (w, h) = paper.points();
    [
        PageOp::BeginArtifact,
        PageOp::Rect {
            x: -BLEED,
            y: -BLEED,
            w: w + 2.0 * BLEED,
            h: h + 2.0 * BLEED,
            fill: Some(Palette::of(SheetTheme::Dark).paper),
            stroke: None,
            width: 0.0,
        },
        PageOp::EndMarked,
    ]
}

/// Turn finished Colour pages into Dark pages: the page filled edge to edge (margins and card
/// pages included) and every colour mapped.
pub(crate) fn darken(pages: &mut [PdfPage], paper: Paper) {
    let mut m = Mapper::default();
    for page in pages {
        let ops = std::mem::take(&mut page.ops);
        page.ops = page_fill(paper)
            .into_iter()
            .chain(ops.into_iter().map(|op| m.op(op)))
            .collect();
    }
}

#[cfg(test)]
#[path = "dark_tests.rs"]
mod tests;
