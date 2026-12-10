//! Design art as display-list ops (spec §9.8, §9.9): the page layers (texture, background, band,
//! frame, edge details, corners) and the pieces the blocks place (class sigil, divider ornament,
//! ability sigils, heading marks). Each layer is one Form XObject drawn with the layer's strength as
//! its alpha; the frame also thins to half weight at the start of its range.
//!
//! The general design draws today's pieces with today's placements (`crate::art`), and wherever a
//! layer is at full strength it emits exactly today's ops, so at 45 it equals today's chrome.

use std::sync::Arc;

use super::amount::{edges_shown, frame_weight, layer_strength, veil_alpha, ArtLayer};
use super::pieces::{piece, Item, Piece, Tone};
use super::{ResolvedDesign, Rgb};
use crate::art::{self, ArtId, ArtSet};
use crate::pdf::{art_form_ok, art_path_paint, PageOp};
use crate::pdf_art::{ArtForm, FormPlacement, Tile};
use crate::pdf_draw::{Paint, Path, Transform};
use crate::Paper;

/// Background and texture are clipped to this inset (§9.4).
pub(crate) const CLIP_IN: f32 = 30.0;
/// Accent before the accent layer fades in (pips and rings start grey).
const UI_GREY: Rgb = [0x5E, 0x63, 0x66];
/// Today's ink-mode accent (`Palette::new(true).gold`), kept for the general design.
const GENERAL_INK_ACCENT: f32 = 0.3;

// Today's chrome placements (layout::chrome), kept by the general design.
const GENERAL_CORNER_AT: (f32, f32) = (14.0, 12.0);
const GENERAL_RIBBON: (f32, f32, f32, f32) = (24.0, 24.0, 70.0, 20.0); // x, y, height, ink height
const GENERAL_MARK_R: f32 = 2.4;
// The class designs' shared geometry (art README, "Shared geometry").
const CLASS_CORNER_AT: f32 = 12.0;
const CORNER_SCALE: f32 = 0.5;
const CLASS_BAND_Y: f32 = 26.0;

/// The page layers of one page: `under` goes first (background and texture), then the engine
/// draws [`PageArt::veil`] behind each block, then `over` (band, frame, edges, corners), then the
/// blocks. Both halves are wrapped as `/Artifact`s; both are empty at amount 0.
#[derive(Debug, Clone, Default)]
pub(crate) struct PageArt {
    pub under: Vec<PageOp>,
    pub over: Vec<PageOp>,
    /// Opacity of the white veil behind blocks (0 below the background's range).
    pub veil_alpha: f32,
}

impl PageArt {
    /// The white veil behind a block at `(x, y, w, h)`, if the background shows.
    pub(crate) fn veil(&self, x: f32, y: f32, w: f32, h: f32) -> Option<PageOp> {
        (self.veil_alpha > 0.0).then(|| PageOp::Path {
            path: Path::rect(x, y, w, h),
            paint: Paint::fill((1.0, 1.0, 1.0)).with_opacity(self.veil_alpha),
        })
    }
}

/// Size of a fixed piece, for placing it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct PieceSize {
    /// In piece units.
    pub width: f32,
    pub height: f32,
    /// Points per unit at which it is normally drawn.
    pub nominal_scale: f32,
}

/// Colours of the symbolic tones for one design, mode and amount.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Tones {
    ink: Rgb,
    accent: Rgb,
    wash: Rgb,
    paper: Rgb,
    mid: Rgb,
    light: Rgb,
}

impl Tones {
    fn of(&self, t: Tone) -> Rgb {
        match t {
            Tone::Ink => self.ink,
            Tone::Accent => self.accent,
            Tone::Wash => self.wash,
            Tone::Paper => self.paper,
            Tone::Mid => self.mid,
            Tone::Light => self.light,
        }
    }

    fn key(&self) -> String {
        [
            self.ink,
            self.accent,
            self.wash,
            self.paper,
            self.mid,
            self.light,
        ]
        .iter()
        .map(|c| format!("{:02x}{:02x}{:02x}", c[0], c[1], c[2]))
        .collect::<Vec<_>>()
        .join(",")
    }
}

fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let m = |i: usize| {
        let (a, b) = (f32::from(a[i]), f32::from(b[i]));
        (b + (a - b) * t).round().clamp(0.0, 255.0) as u8
    };
    [m(0), m(1), m(2)]
}

/// Tones of the general design (today's art sets, `tools/sheet-art/build.mjs` SETS) and of the
/// class designs (art README: ink `#1F272B`; ink mode black and greys).
fn tones(d: &ResolvedDesign, ink: bool, amount: u8) -> Tones {
    let white = [255; 3];
    match (ink, d.is_general()) {
        (true, general) => Tones {
            ink: [0; 3],
            accent: [0; 3],
            wash: if general { [0x55; 3] } else { [0x4D; 3] },
            paper: white,
            mid: [0x59; 3],
            light: [0x8C; 3],
        },
        (false, general) => Tones {
            ink: [0x1F, 0x27, 0x2B],
            accent: mix(d.accent, UI_GREY, layer_strength(ArtLayer::Accent, amount)),
            wash: d.wash,
            paper: white,
            mid: [0x4E, 0x58, 0x5D],
            light: if general {
                [0xCF, 0xC9, 0xBC]
            } else {
                [0xC8; 3]
            },
        },
    }
}

fn rgbf(c: Rgb) -> crate::pdf_draw::Rgb {
    (
        f32::from(c[0]) / 255.0,
        f32::from(c[1]) / 255.0,
        f32::from(c[2]) / 255.0,
    )
}

/// The accent for pips, expertise diamonds, rings and slot circles: grey at 0, the design's
/// accent from 15 (ink mode: a fixed grey).
pub(crate) fn accent_rgb(d: &ResolvedDesign, amount: u8, ink: bool) -> crate::pdf_draw::Rgb {
    match (ink, d.is_general()) {
        (true, true) => (GENERAL_INK_ACCENT, GENERAL_INK_ACCENT, GENERAL_INK_ACCENT),
        (true, false) => rgbf(UI_GREY),
        (false, _) => rgbf(mix(
            d.accent,
            UI_GREY,
            layer_strength(ArtLayer::Accent, amount),
        )),
    }
}

/// Card outline: neutral grey at 0, a light accent (accent mixed half with white) from 20. It
/// costs no ink: cards are never filled (S14).
pub(crate) fn card_outline_rgb(d: &ResolvedDesign, amount: u8, ink: bool) -> crate::pdf_draw::Rgb {
    let t = layer_strength(ArtLayer::Tint, amount);
    let grey = [0xC8; 3];
    rgbf(if ink {
        mix([0x9A; 3], grey, t)
    } else {
        mix(mix(d.accent, [255; 3], 0.5), grey, t)
    })
}

fn item_paint(it: &Item, t: &Tones, weight: f32) -> Paint {
    let c = rgbf(t.of(it.tone));
    let paint = match it.stroke {
        Some(w) => Paint::stroke(c, w * weight).rounded(),
        None => Paint::fill(c),
    };
    paint.with_opacity(it.alpha)
}

fn item_path(it: &Item) -> Path {
    Path::new(it.segs.clone())
}

/// A form of `p`'s items that pass `keep`, in piece units.
fn piece_form(
    p: &Piece,
    t: &Tones,
    weight: f32,
    keep: impl Fn(&Item) -> bool,
    tag: &str,
) -> Arc<ArtForm> {
    Arc::new(ArtForm {
        key: format!("{}|{}|{weight:.3}|{tag}", p.name, t.key()),
        bounds: (0.0, 0.0, p.width, p.height),
        clip: None,
        paths: p
            .items
            .iter()
            .filter(|i| keep(i))
            .map(|i| (item_path(i), item_paint(i, t, weight)))
            .collect(),
        tile: None,
    })
}

fn placed(form: Arc<ArtForm>, (x, y): (f32, f32), (sx, sy): (f32, f32), alpha: f32) -> PageOp {
    PageOp::DesignArt(FormPlacement {
        form,
        x,
        y,
        sx,
        sy,
        alpha,
    })
}

/// `p` placed at `at` with `scale`, as one layer at `alpha`. A non-uniform scale of a stroked
/// piece is baked into the form's geometry so line widths stay true (as `art_place` does).
fn place_piece(
    p: &Piece,
    t: &Tones,
    at: (f32, f32),
    scale: (f32, f32),
    alpha: f32,
) -> Option<PageOp> {
    if alpha <= 0.0 {
        return None;
    }
    let (sx, sy) = scale;
    if (sx.abs() - sy.abs()).abs() < 1e-4 || !p.has_strokes() {
        return Some(placed(
            piece_form(p, t, 1.0, |_| true, ""),
            at,
            scale,
            alpha,
        ));
    }
    let tr = Transform::place(at.0, at.1, sx, sy);
    let line = (sx.abs() + sy.abs()) / 2.0;
    let form = ArtForm {
        key: format!("{}|{}|{:?}", p.name, t.key(), (at, scale)),
        bounds: (at.0, at.1, p.width * sx, p.height * sy),
        clip: None,
        paths: p
            .items
            .iter()
            .map(|i| (item_path(i).transformed(tr), item_paint(i, t, line)))
            .collect(),
        tile: None,
    };
    Some(placed(Arc::new(form), (0.0, 0.0), (1.0, 1.0), alpha))
}

fn paper_key(paper: Paper) -> &'static str {
    match paper {
        Paper::Letter => "letter",
        Paper::A4 => "a4",
    }
}

fn slot_piece(r: Option<&String>, paper: Option<Paper>) -> Option<&'static Piece> {
    let r = r?;
    match paper {
        Some(pp) => piece(&format!("{r}.{}", paper_key(pp))),
        None => piece(r),
    }
}

/// The general design at full strength for `layer`: draw today's piece exactly.
fn legacy(d: &ResolvedDesign, layer: ArtLayer, amount: u8) -> bool {
    d.is_general()
        && layer_strength(layer, amount) >= 1.0
        && layer_strength(ArtLayer::Accent, amount) >= 1.0
}

fn legacy_art(ink: bool, id: ArtId, (x, y): (f32, f32), (sx, sy): (f32, f32)) -> Vec<PageOp> {
    let set = if ink { ArtSet::Ink } else { ArtSet::Colour };
    let piece = art::piece(set, id);
    if art_form_ok(piece, sx, sy) {
        return vec![PageOp::Art {
            piece,
            x,
            y,
            sx,
            sy,
        }];
    }
    let t = Transform::place(x, y, sx, sy);
    let line = (sx.abs() + sy.abs()) / 2.0;
    piece
        .paths
        .iter()
        .map(|p| {
            let (path, paint) = art_path_paint(p, line);
            PageOp::Path {
                path: path.transformed(t),
                paint,
            }
        })
        .collect()
}

fn artifact(ops: Vec<PageOp>) -> Vec<PageOp> {
    if ops.is_empty() {
        return ops;
    }
    let mut out = Vec::with_capacity(ops.len() + 2);
    out.push(PageOp::BeginArtifact);
    out.extend(ops);
    out.push(PageOp::EndMarked);
    out
}

/// The page layers of design `d` on `paper` at art `amount` (§9.9).
pub(crate) fn page_art(paper: Paper, d: &ResolvedDesign, amount: u8, ink: bool) -> PageArt {
    page_art_at(paper, d, amount, ink, Some(BandShift::default()))
}

/// Where the header band goes, relative to today's place at the page top: moved by `(dx, dy)`
/// and `dw` wider (a header block placed elsewhere or narrower carries its band with it).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct BandShift {
    pub dx: f32,
    pub dy: f32,
    pub dw: f32,
}

impl BandShift {
    /// The shift that carries a header band box `from` (where the band sits today) to `to`
    /// (both `(x, y, w)`).
    pub(crate) fn between(from: (f32, f32, f32), to: (f32, f32, f32)) -> BandShift {
        let snap = |v: f32| if v.abs() < 0.001 { 0.0 } else { v };
        BandShift {
            dx: snap(to.0 - from.0),
            dy: snap(to.1 - from.1),
            dw: snap(to.2 - from.2),
        }
    }
}

/// [`page_art`] with the header band shifted by `band`, or without it (`None`: the page has no
/// header to carry one).
pub(crate) fn page_art_at(
    paper: Paper,
    d: &ResolvedDesign,
    amount: u8,
    ink: bool,
    band_at: Option<BandShift>,
) -> PageArt {
    if amount == 0 {
        return PageArt::default();
    }
    let t = tones(d, ink, amount);
    let (w, h) = paper.points();
    let s = d.slots(ink);
    let mut under = Vec::new();
    let clip = (CLIP_IN, CLIP_IN, w - 2.0 * CLIP_IN, h - 2.0 * CLIP_IN);
    if let (false, Some(tex)) = (ink, slot_piece(s.texture.as_ref(), None)) {
        under.extend(texture(tex, &t, clip, (w, h), amount));
    }
    if let Some(bg) = slot_piece(s.background.as_ref(), Some(paper)) {
        let max = if ink {
            d.ink_max_opacity
        } else {
            d.max_opacity
        };
        let alpha = layer_strength(ArtLayer::Background, amount) * max;
        if alpha > 0.0 {
            let mut form = (*piece_form(bg, &t, 1.0, |_| true, "bg")).clone();
            form.clip = Some(clip);
            under.push(placed(Arc::new(form), (0.0, 0.0), (1.0, 1.0), alpha));
        }
    }
    let mut over = band_at.map_or_else(Vec::new, |b| band(paper, d, amount, ink, &t, b));
    over.extend(frame(paper, d, amount, ink, &t));
    over.extend(edges(paper, d, amount, ink, &t));
    over.extend(corners(paper, d, amount, ink, &t));
    PageArt {
        under: artifact(under),
        over: artifact(over),
        veil_alpha: veil_alpha(amount),
    }
}

fn texture(
    tex: &Piece,
    t: &Tones,
    clip: (f32, f32, f32, f32),
    page: (f32, f32),
    amount: u8,
) -> Option<PageOp> {
    let alpha = layer_strength(ArtLayer::Texture, amount);
    (alpha > 0.0).then(|| {
        let tile = Tile {
            w: tex.width,
            h: tex.height,
            paths: tex
                .items
                .iter()
                .map(|i| (item_path(i), item_paint(i, t, 1.0)))
                .collect(),
            area: clip,
        };
        let form = ArtForm {
            key: format!("{}|{}|{:?}", tex.name, t.key(), clip),
            bounds: (0.0, 0.0, page.0, page.1),
            clip: Some(clip),
            paths: Vec::new(),
            tile: Some(tile),
        };
        placed(Arc::new(form), (0.0, 0.0), (1.0, 1.0), alpha)
    })
}

fn band(
    paper: Paper,
    d: &ResolvedDesign,
    amount: u8,
    ink: bool,
    t: &Tones,
    at: BandShift,
) -> Vec<PageOp> {
    let (w, _) = paper.points();
    let alpha = layer_strength(ArtLayer::Band, amount);
    let Some(p) = slot_piece(d.slots(ink).band.as_ref(), None) else {
        return Vec::new();
    };
    if !d.is_general() {
        let sx = (w + at.dw) / p.width;
        return place_piece(p, t, (at.dx, CLASS_BAND_Y + at.dy), (sx, 1.0), alpha)
            .into_iter()
            .collect();
    }
    // Today's ribbon: clipped and stretched into the header box.
    let (rx, ry, rh, ink_h) = GENERAL_RIBBON;
    let (rx, ry) = (rx + at.dx, ry + at.dy);
    let rh = if ink { ink_h } else { rh };
    let bw = w - 2.0 * GENERAL_RIBBON.0 + at.dw;
    let scale = (bw / p.width, rh / p.height);
    let body = if legacy(d, ArtLayer::Band, amount) {
        legacy_art(ink, ArtId::BorealisRibbon, (rx, ry), scale)
    } else {
        place_piece(p, t, (rx, ry), scale, alpha)
            .into_iter()
            .collect()
    };
    if body.is_empty() {
        return body;
    }
    let mut out = vec![
        PageOp::Save,
        PageOp::Clip {
            path: Path::rect(rx, ry, bw, rh),
            even_odd: false,
        },
    ];
    out.extend(body);
    out.push(PageOp::Restore);
    out
}

fn frame(paper: Paper, d: &ResolvedDesign, amount: u8, ink: bool, t: &Tones) -> Vec<PageOp> {
    if legacy(d, ArtLayer::Frame, amount) {
        let id = match paper {
            Paper::Letter => ArtId::FrameLetter,
            Paper::A4 => ArtId::FrameA4,
        };
        return legacy_art(ink, id, (0.0, 0.0), (1.0, 1.0));
    }
    let alpha = layer_strength(ArtLayer::Frame, amount);
    let Some(p) = slot_piece(d.slots(ink).frame.as_ref(), Some(paper)) else {
        return Vec::new();
    };
    if alpha <= 0.0 {
        return Vec::new();
    }
    let form = piece_form(p, t, frame_weight(amount), |_| true, "frame");
    vec![placed(form, (0.0, 0.0), (1.0, 1.0), alpha)]
}

fn edges(paper: Paper, d: &ResolvedDesign, amount: u8, ink: bool, t: &Tones) -> Vec<PageOp> {
    let Some(p) = slot_piece(d.slots(ink).edges.as_ref(), Some(paper)) else {
        return Vec::new();
    };
    let (full, part) = edges_shown(p.groups(), amount);
    let mut out = Vec::new();
    if full > 0 {
        let form = piece_form(
            p,
            t,
            1.0,
            |i| usize::from(i.group) < full,
            &format!("<{full}"),
        );
        out.push(placed(form, (0.0, 0.0), (1.0, 1.0), 1.0));
    }
    if part > 0.0 {
        let form = piece_form(
            p,
            t,
            1.0,
            |i| usize::from(i.group) == full,
            &format!("={full}"),
        );
        out.push(placed(form, (0.0, 0.0), (1.0, 1.0), part));
    }
    out
}

fn corners(paper: Paper, d: &ResolvedDesign, amount: u8, ink: bool, t: &Tones) -> Vec<PageOp> {
    let (w, h) = paper.points();
    let (cx, cy) = if d.is_general() {
        GENERAL_CORNER_AT
    } else {
        (CLASS_CORNER_AT, CLASS_CORNER_AT)
    };
    let s = CORNER_SCALE;
    let spots = [
        (cx, cy, s, s),
        (w - cx, cy, -s, s),
        (cx, h - cy, s, -s),
        (w - cx, h - cy, -s, -s),
    ];
    if legacy(d, ArtLayer::Corners, amount) {
        return spots
            .iter()
            .flat_map(|&(x, y, sx, sy)| legacy_art(ink, ArtId::Corner, (x, y), (sx, sy)))
            .collect();
    }
    let alpha = layer_strength(ArtLayer::Corners, amount);
    let Some(p) = slot_piece(d.slots(ink).corner.as_ref(), None) else {
        return Vec::new();
    };
    if alpha <= 0.0 {
        return Vec::new();
    }
    let form = piece_form(p, t, 1.0, |_| true, "");
    spots
        .iter()
        .map(|&(x, y, sx, sy)| placed(Arc::clone(&form), (x, y), (sx, sy), alpha))
        .collect()
}

/// The class sigil (header, slim header, cards), `size` points wide with its top-left at
/// `(x, y)`. Empty for the general design (it has none) and below the sigils' range.
pub(crate) fn sigil(
    d: &ResolvedDesign,
    amount: u8,
    ink: bool,
    (x, y): (f32, f32),
    size: f32,
) -> Vec<PageOp> {
    let Some(p) = slot_piece(d.slots(ink).sigil.as_ref(), None) else {
        return Vec::new();
    };
    let s = size / p.width;
    let alpha = layer_strength(ArtLayer::Sigils, amount);
    place_piece(p, &tones(d, ink, amount), (x, y), (s, s), alpha)
        .into_iter()
        .collect()
}

/// Size of the divider ornament (general: today's 400 x 20 divider; classes: 60 x 20).
pub(crate) fn ornament_size(d: &ResolvedDesign, ink: bool) -> Option<PieceSize> {
    slot_piece(d.slots(ink).ornament.as_ref(), None).map(|p| PieceSize {
        width: p.width,
        height: p.height,
        nominal_scale: p.nominal_scale,
    })
}

/// The divider ornament with its top-left at `(x, y)`, `scale` points per unit.
pub(crate) fn ornament(
    d: &ResolvedDesign,
    amount: u8,
    ink: bool,
    at: (f32, f32),
    scale: f32,
) -> Vec<PageOp> {
    if legacy(d, ArtLayer::Divider, amount) {
        return legacy_art(ink, ArtId::Divider, at, (scale, scale));
    }
    let Some(p) = slot_piece(d.slots(ink).ornament.as_ref(), None) else {
        return Vec::new();
    };
    let alpha = layer_strength(ArtLayer::Divider, amount);
    place_piece(p, &tones(d, ink, amount), at, (scale, scale), alpha)
        .into_iter()
        .collect()
}

fn ability_id(key: &str) -> Option<ArtId> {
    Some(match key {
        "str" => ArtId::SigilStr,
        "dex" => ArtId::SigilDex,
        "con" => ArtId::SigilCon,
        "int" => ArtId::SigilInt,
        "wis" => ArtId::SigilWis,
        "cha" => ArtId::SigilCha,
        _ => return None,
    })
}

/// An ability sigil (`str`...`cha`, the same drawing in every design, tinted with its accent)
/// with its top-left at `(x, y)`, `scale` points per unit (the piece is 100 units wide).
pub(crate) fn ability_sigil(
    d: &ResolvedDesign,
    amount: u8,
    ink: bool,
    key: &str,
    at: (f32, f32),
    scale: f32,
) -> Vec<PageOp> {
    let Some(id) = ability_id(key) else {
        return Vec::new();
    };
    if legacy(d, ArtLayer::Sigils, amount) {
        return legacy_art(ink, id, at, (scale, scale));
    }
    let name = format!("ability.{key}{}", if ink { ".ink" } else { "" });
    let Some(p) = piece(&name) else {
        return Vec::new();
    };
    let alpha = layer_strength(ArtLayer::Sigils, amount);
    place_piece(p, &tones(d, ink, amount), at, (scale, scale), alpha)
        .into_iter()
        .collect()
}

/// The heading mark centred on `(cx, cy)`. The general design's is today's four-point star.
pub(crate) fn heading_mark(
    d: &ResolvedDesign,
    amount: u8,
    ink: bool,
    (cx, cy): (f32, f32),
) -> Vec<PageOp> {
    let alpha = layer_strength(ArtLayer::Marks, amount);
    if alpha <= 0.0 {
        return Vec::new();
    }
    if d.is_general() {
        let (r, q) = (GENERAL_MARK_R, GENERAL_MARK_R * 0.28);
        let pts = [
            (cx, cy - r),
            (cx + q, cy - q),
            (cx + r, cy),
            (cx + q, cy + q),
            (cx, cy + r),
            (cx - q, cy + q),
            (cx - r, cy),
            (cx - q, cy - q),
        ];
        let paint = Paint::fill(accent_rgb(d, amount, ink));
        let paint = if alpha < 1.0 {
            paint.with_opacity(alpha)
        } else {
            paint
        };
        return vec![PageOp::Path {
            path: Path::polygon(&pts),
            paint,
        }];
    }
    let Some(p) = slot_piece(d.slots(ink).mark.as_ref(), None) else {
        return Vec::new();
    };
    let s = p.nominal_scale;
    let at = (cx - p.width * s / 2.0, cy - p.height * s / 2.0);
    place_piece(p, &tones(d, ink, amount), at, (s, s), alpha)
        .into_iter()
        .collect()
}
