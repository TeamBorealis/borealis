//! Web fonts of the HTML emitter (#87, spec §13): the glyphs a document draws, subset per face
//! exactly as the PDF writer subsets them, plus a `cmap` and the face's `OS/2` table so a browser
//! can map the text to those glyphs. Embedded as `@font-face` data, so the preview draws with the
//! same outlines and advances as the PDF, inside a sandboxed frame that fetches nothing.
//!
//! The subsets keep no `GSUB`, `GPOS` or `kern` table, so a browser applies no ligatures and no
//! kerning, as the PDF does. Faces that need shaping (Arabic) are left out: the browser draws those
//! runs with its own fonts.

use crate::fonts::{chain, Face, Style};
use crate::pdf_fonts::shape;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use subsetter::GlyphRemapper;

/// Characters drawn per face, with the glyph each maps to in the original font.
#[derive(Debug, Default)]
pub(crate) struct FontUse {
    used: BTreeMap<Face, BTreeMap<char, u16>>,
}

impl FontUse {
    /// Record the glyphs `text` needs in `style` (unshaped faces only).
    pub fn record(&mut self, style: Style, text: &str) {
        for run in shape(style, text).runs {
            if run.face.shaped() {
                continue;
            }
            let map = self.used.entry(run.face).or_default();
            for g in run.glyphs.iter().filter(|g| g.gid != 0) {
                for c in g.text.chars() {
                    map.entry(c).or_insert(g.gid);
                }
            }
        }
    }

    /// The `@font-face` rules and one class per style (`.s0`... in [`style_class`] order).
    pub fn css(&self) -> String {
        let mut css = String::new();
        let mut have: BTreeSet<Face> = BTreeSet::new();
        for (face, chars) in &self.used {
            let Some(data) = web_font(*face, chars) else {
                continue;
            };
            have.insert(*face);
            let mime = if data.starts_with(b"OTTO") {
                "font/otf"
            } else {
                "font/ttf"
            };
            let _ = write!(
                css,
                "@font-face{{font-family:{};src:url(data:{mime};base64,{})}}",
                family(*face),
                crate::base64::encode(&data)
            );
        }
        for style in STYLES {
            let bold = matches!(style, Style::SansBold | Style::SerifBold);
            let cjk: &[Face] = if bold {
                &[Face::CjkBold, Face::Cjk, Face::HangulBold, Face::Hangul]
            } else {
                &[Face::Cjk, Face::Hangul]
            };
            let mut families: Vec<String> = chain(style)
                .iter()
                .chain(cjk)
                .filter(|f| have.contains(f))
                .map(|f| family(*f))
                .collect();
            families.push(generic(style).to_string());
            let _ = write!(
                css,
                ".{}{{font-family:{}}}",
                style_class(style),
                families.join(",")
            );
        }
        css
    }
}

/// Every style, in class order.
const STYLES: [Style; 6] = [
    Style::Sans,
    Style::SansBold,
    Style::SansItalic,
    Style::Serif,
    Style::SerifBold,
    Style::SerifItalic,
];

/// The class that sets a style's font families (`s0`...`s5`).
pub(crate) fn style_class(style: Style) -> &'static str {
    match style {
        Style::Sans => "s0",
        Style::SansBold => "s1",
        Style::SansItalic => "s2",
        Style::Serif => "s3",
        Style::SerifBold => "s4",
        Style::SerifItalic => "s5",
    }
}

fn generic(style: Style) -> &'static str {
    match style {
        Style::Sans | Style::SansBold | Style::SansItalic => "sans-serif",
        _ => "serif",
    }
}

/// The CSS family of a face: its PDF resource name (`bF1`...).
fn family(face: Face) -> String {
    format!("b{}", face.resource())
}

/// The subset of `face` with the glyphs of `chars`, a `cmap` for them and the face's `OS/2`.
pub(crate) fn web_font(face: Face, chars: &BTreeMap<char, u16>) -> Option<Vec<u8>> {
    let mut remap = GlyphRemapper::new();
    remap.remap(0);
    let gids: BTreeSet<u16> = chars.values().copied().collect();
    for gid in &gids {
        remap.remap(*gid);
    }
    let sub = match subsetter::subset(face.data(), face.collection_index(), &remap) {
        Ok(s) => s,
        Err(e) => {
            tracing::error!("web font subsetting failed for {}: {e}", face.ps_name());
            return None;
        }
    };
    let mapped: Vec<(u32, u16)> = chars
        .iter()
        .filter_map(|(c, g)| Some((u32::from(*c), remap.get(*g)?)))
        .collect();
    let os2 = face
        .parsed()
        .raw_face()
        .table(ttf_parser::Tag::from_bytes(b"OS/2"))?;
    assemble(
        &sub,
        vec![(*b"cmap", cmap(&mapped)), (*b"OS/2", os2.to_vec())],
    )
}

fn be16(out: &mut Vec<u8>, v: u16) {
    out.extend_from_slice(&v.to_be_bytes());
}

fn be32(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_be_bytes());
}

/// `(searchRange, entrySelector, rangeShift)` for `n` entries of `unit` bytes.
fn search_params(n: u16, unit: u16) -> (u16, u16, u16) {
    let mut pow = 1u16;
    let mut log = 0u16;
    while pow.saturating_mul(2) <= n {
        pow *= 2;
        log += 1;
    }
    let range = pow * unit;
    (range, log, n.saturating_mul(unit).saturating_sub(range))
}

/// Runs of consecutive code points mapped to consecutive glyphs: `(first, last, first glyph)`.
fn groups(mapped: &[(u32, u16)]) -> Vec<(u32, u32, u16)> {
    let mut out: Vec<(u32, u32, u16)> = Vec::new();
    for &(c, g) in mapped {
        match out.last_mut() {
            Some((start, end, g0))
                if c == *end + 1 && u32::from(*g0) + (c - *start) == u32::from(g) =>
            {
                *end = c;
            }
            _ => out.push((c, c, g)),
        }
    }
    out
}

/// A `cmap` with a format 4 subtable (Windows BMP) and, when needed, format 12 (full Unicode).
fn cmap(mapped: &[(u32, u16)]) -> Vec<u8> {
    let bmp: Vec<(u32, u16)> = mapped
        .iter()
        .copied()
        .filter(|(c, _)| *c <= 0xFFFF)
        .collect();
    let all = groups(mapped);
    let wide = mapped.iter().any(|(c, _)| *c > 0xFFFF);
    let f4 = format4(&groups(&bmp));
    let n_tables: u16 = if wide { 2 } else { 1 };
    let header = 4 + 8 * u32::from(n_tables);
    let mut out = Vec::new();
    be16(&mut out, 0);
    be16(&mut out, n_tables);
    be16(&mut out, 3);
    be16(&mut out, 1);
    be32(&mut out, header);
    if wide {
        be16(&mut out, 3);
        be16(&mut out, 10);
        be32(&mut out, header + f4.len() as u32);
    }
    out.extend_from_slice(&f4);
    if wide {
        let mut f12 = Vec::new();
        be16(&mut f12, 12);
        be16(&mut f12, 0);
        be32(&mut f12, 16 + 12 * all.len() as u32);
        be32(&mut f12, 0);
        be32(&mut f12, all.len() as u32);
        for (start, end, g) in &all {
            be32(&mut f12, *start);
            be32(&mut f12, *end);
            be32(&mut f12, u32::from(*g));
        }
        out.extend_from_slice(&f12);
    }
    out
}

fn format4(segs: &[(u32, u32, u16)]) -> Vec<u8> {
    let mut segs: Vec<(u16, u16, u16)> = segs
        .iter()
        .map(|(s, e, g)| {
            let start = u16::try_from(*s).unwrap_or(0xFFFE);
            let end = u16::try_from(*e).unwrap_or(0xFFFE);
            (start, end, g.wrapping_sub(start))
        })
        .filter(|(s, _, _)| *s != 0xFFFF)
        .collect();
    segs.push((0xFFFF, 0xFFFF, 1));
    let n = segs.len() as u16;
    let (range, selector, shift) = search_params(n, 2);
    let mut out = Vec::new();
    be16(&mut out, 4);
    be16(&mut out, 16 + 8 * n);
    be16(&mut out, 0);
    be16(&mut out, 2 * n);
    be16(&mut out, range);
    be16(&mut out, selector);
    be16(&mut out, shift);
    segs.iter().for_each(|s| be16(&mut out, s.1));
    be16(&mut out, 0);
    segs.iter().for_each(|s| be16(&mut out, s.0));
    segs.iter().for_each(|s| be16(&mut out, s.2));
    segs.iter().for_each(|_| be16(&mut out, 0));
    out
}

fn checksum(data: &[u8]) -> u32 {
    data.chunks(4).fold(0u32, |sum, c| {
        let mut word = [0u8; 4];
        word[..c.len()].copy_from_slice(c);
        sum.wrapping_add(u32::from_be_bytes(word))
    })
}

fn read_u32(data: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(data.get(at..at + 4)?.try_into().ok()?))
}

fn read_u16(data: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_be_bytes(data.get(at..at + 2)?.try_into().ok()?))
}

/// Rebuild the sfnt `font` with `extra` tables added (replacing tables of the same tag), sorted
/// by tag, 4-byte aligned, with table checksums and `head.checkSumAdjustment` recomputed.
fn assemble(font: &[u8], extra: Vec<([u8; 4], Vec<u8>)>) -> Option<Vec<u8>> {
    let version = read_u32(font, 0)?;
    let n = usize::from(read_u16(font, 4)?);
    let mut tables: BTreeMap<[u8; 4], Vec<u8>> = BTreeMap::new();
    for i in 0..n {
        let rec = 12 + 16 * i;
        let tag: [u8; 4] = font.get(rec..rec + 4)?.try_into().ok()?;
        let off = read_u32(font, rec + 8)? as usize;
        let len = read_u32(font, rec + 12)? as usize;
        tables.insert(tag, font.get(off..off.checked_add(len)?)?.to_vec());
    }
    tables.extend(extra);
    if let Some(head) = tables.get_mut(b"head") {
        head.get_mut(8..12)?.copy_from_slice(&[0; 4]);
    }
    let count = u16::try_from(tables.len()).ok()?;
    let (range, selector, shift) = search_params(count, 16);
    let mut out = Vec::new();
    be32(&mut out, version);
    be16(&mut out, count);
    be16(&mut out, range);
    be16(&mut out, selector);
    be16(&mut out, shift);
    let mut offset = 12 + 16 * tables.len();
    let mut head_at = None;
    for (tag, data) in &tables {
        out.extend_from_slice(tag);
        be32(&mut out, checksum(data));
        be32(&mut out, offset as u32);
        be32(&mut out, data.len() as u32);
        if tag == b"head" {
            head_at = Some(offset);
        }
        offset += data.len().div_ceil(4) * 4;
    }
    for data in tables.values() {
        out.extend_from_slice(data);
        out.resize(out.len().div_ceil(4) * 4, 0);
    }
    if let Some(at) = head_at {
        let adjust = 0xB1B0_AFBA_u32.wrapping_sub(checksum(&out));
        out.get_mut(at + 8..at + 12)?
            .copy_from_slice(&adjust.to_be_bytes());
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn web_fonts_parse_and_map_their_characters() {
        let mut fu = FontUse::default();
        fu.record(Style::Sans, "Hello, Ïsolde \u{2212}3");
        fu.record(Style::SerifBold, "Wizard");
        let (face, chars) = fu.used.iter().next().expect("sans used");
        let data = web_font(*face, chars).expect("subset");
        let parsed = ttf_parser::Face::parse(&data, 0).expect("the web font parses");
        for c in "Hello, Ïsolde \u{2212}3".chars().filter(|c| *c != ' ') {
            let gid = parsed.glyph_index(c).expect("mapped");
            // Same advance as the original glyph: the browser places glyphs as the PDF does.
            let orig = face.parsed().glyph_index(c).expect("original");
            assert_eq!(
                parsed.glyph_hor_advance(gid),
                face.parsed().glyph_hor_advance(orig),
                "{c}"
            );
        }
        assert!(parsed.glyph_index('Z').is_none(), "only used glyphs");
        assert!(data.len() < 20_000, "{}", data.len());
        // Whole-font checksum: the adjustment makes it the magic value.
        assert_eq!(checksum(&data), 0xB1B0_AFBA);
        let css = fu.css();
        assert!(css.contains("@font-face{font-family:bF1;src:url(data:font/ttf;base64,"));
        assert!(css.contains(".s4{font-family:bF4,serif}"), "{css}");
        assert!(css.contains(".s0{font-family:bF1,sans-serif}"), "{css}");
    }

    #[test]
    fn cmap_groups_and_wide_characters() {
        assert_eq!(
            groups(&[(65, 3), (66, 4), (67, 9), (70, 10)]),
            vec![(65, 66, 3), (67, 67, 9), (70, 70, 10)]
        );
        let table = cmap(&[(65, 3), (0x1F600, 7)]);
        assert_eq!(read_u16(&table, 2), Some(2), "format 4 and format 12");
        let one = cmap(&[(65, 3)]);
        assert_eq!(read_u16(&one, 2), Some(1));
        let parsed = ttf_parser::cmap::Subtable4::parse(&one[12..]).expect("format 4");
        assert_eq!(parsed.glyph_index(65).map(|g| g.0), Some(3));
        assert_eq!(parsed.glyph_index(66), None);
    }
}
