//! The art amount (spec §9.9, S10): a smooth 0-100 slider. Each layer fades in over its own range
//! with a smoothstep curve, and the ranges overlap so every step changes something.

/// Default art amount for new characters ("today's look").
pub const DEFAULT_ART_AMOUNT: u8 = 45;
/// Top of the slider.
pub const MAX_ART_AMOUNT: u8 = 100;
/// Cards follow the slider up to the divider layer (§9.9).
pub const CARD_ART_MAX: u8 = 45;
/// The white veil behind blocks is this share of the background's strength (§9.9 as amended by
/// S15: 0.8, so margins can be stronger while text areas stay at or under 1.15:1).
pub const VEIL_SHARE: f32 = 0.8;
/// Frame line weight at the start of its range, as a share of full weight.
const FRAME_MIN_WEIGHT: f32 = 0.5;

/// A layer of design art (§9.9 table).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ArtLayer {
    /// Pips, rings and slot circles go from grey to the accent.
    Accent,
    /// Card outlines go from neutral grey to a light accent (no fill, S14).
    Tint,
    Frame,
    /// The small glyph at each open block heading.
    Marks,
    Corners,
    /// The class sigil and the six ability sigils.
    Sigils,
    /// The centre piece of the header divider.
    Divider,
    /// The low-opacity band behind the header.
    Band,
    /// Small details along the frame, appearing one by one from the corners.
    Edges,
    /// The full-page illustration, up to the design's maximum opacity.
    Background,
    /// Sparse marks; left out in ink mode.
    Texture,
}

impl ArtLayer {
    pub const ALL: [ArtLayer; 11] = [
        ArtLayer::Accent,
        ArtLayer::Tint,
        ArtLayer::Frame,
        ArtLayer::Marks,
        ArtLayer::Corners,
        ArtLayer::Sigils,
        ArtLayer::Divider,
        ArtLayer::Band,
        ArtLayer::Edges,
        ArtLayer::Background,
        ArtLayer::Texture,
    ];

    /// Fade range on the slider: absent at or below the start, full at or above the end.
    #[must_use]
    pub fn range(self) -> (u8, u8) {
        match self {
            ArtLayer::Accent => (0, 15),
            ArtLayer::Tint => (0, 20),
            ArtLayer::Frame => (5, 30),
            ArtLayer::Marks => (10, 30),
            ArtLayer::Corners => (15, 35),
            ArtLayer::Sigils => (20, 40),
            ArtLayer::Divider => (25, 45),
            ArtLayer::Band => (30, 45),
            ArtLayer::Edges => (45, 70),
            ArtLayer::Background => (55, 95),
            ArtLayer::Texture => (70, 100),
        }
    }
}

fn smoothstep(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Strength (0..=1) of `layer` at art `amount` (values over 100 count as 100).
#[must_use]
pub fn layer_strength(layer: ArtLayer, amount: u8) -> f32 {
    let (a, b) = layer.range();
    let v = f32::from(amount.min(MAX_ART_AMOUNT));
    smoothstep((v - f32::from(a)) / f32::from(b - a))
}

/// Opacity of the white veil behind every block.
pub(crate) fn veil_alpha(amount: u8) -> f32 {
    VEIL_SHARE * layer_strength(ArtLayer::Background, amount)
}

/// Frame line weight factor: 50% at the start of the frame's range, 100% at its end.
pub(crate) fn frame_weight(amount: u8) -> f32 {
    FRAME_MIN_WEIGHT + (1.0 - FRAME_MIN_WEIGHT) * layer_strength(ArtLayer::Frame, amount)
}

/// How many of `n` edge details are fully drawn, and the opacity of the next one.
pub(crate) fn edges_shown(n: usize, amount: u8) -> (usize, f32) {
    let v = layer_strength(ArtLayer::Edges, amount) * n as f32;
    let full = (v.floor() as usize).min(n);
    (full, if full < n { v - full as f32 } else { 0.0 })
}
