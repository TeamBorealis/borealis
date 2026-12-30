//! The block composer (#87, spec §7): prints a character from a sheet layout. Designed pages are
//! filled block by block in reading order; flow content (lists, text) fits by shrinking within
//! the block's text range, then continues in the next block of its chain or on continuation
//! pages; whole blocks that do not fit print in full on a continuation page with a stub where
//! they were placed. Nothing placed is ever dropped.
//!
//! Composition runs twice: the first pass finds where everything lands, the second draws the
//! same layout with the page numbers of the "continued on page N" notes filled in.

mod attack_table;
mod classic;
mod classic_more;
mod cont;
pub(crate) mod content;
mod fit;
mod flex;
mod geom;
mod items;
pub(crate) mod labels;
mod ladder;
pub(crate) mod look;
mod page;
pub(crate) mod plan;
mod pour;
pub(crate) mod swap;
mod units;
mod units_alt;
mod units_compact;
mod units_rows;
mod vitals_alt;

#[cfg(test)]
mod swap_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_bands;
#[cfg(test)]
mod tests_blocks;
#[cfg(test)]
mod tests_compact;
#[cfg(test)]
mod tests_m5;
#[cfg(test)]
mod tests_m8;
#[cfg(test)]
mod tests_one_page;
#[cfg(test)]
mod tests_props;
#[cfg(test)]
mod tests_seams;
#[cfg(test)]
mod tests_tables;
#[cfg(test)]
mod tests_text;

use crate::image::PdfImage;
use crate::layout::LayoutOptions;
use crate::model_types::SheetData;
use crate::pdf::{PageOp, PdfPage};
use crate::sheet_layout::{GridGeometry, Layout, RectPt};
use crate::PageSelection;
use std::collections::HashMap;

/// Options of one composition.
#[derive(Debug, Clone)]
pub(crate) struct ComposeOptions {
    pub lopts: LayoutOptions,
    pub pages: PageSelection,
    pub include_unprepared: bool,
    /// Spell lists in the full arrangement print the basic fixed rows (the legacy page).
    pub legacy_spellcasting: bool,
    /// The design art to draw; `None` draws today's chrome (frame, corners, header ribbon).
    pub art: Option<ArtLook>,
}

/// A resolved design and its art amount.
#[derive(Debug, Clone)]
pub(crate) struct ArtLook {
    pub design: crate::design::ResolvedDesign,
    pub amount: u8,
    /// A Classic-style layout: no design art at all, pure black on white (§9.10).
    pub classic: bool,
}

impl ArtLook {
    /// How finished pages are restyled.
    pub(crate) fn look(&self, ink: bool) -> look::Look<'_> {
        if self.classic {
            look::Look::Classic
        } else {
            look::Look::Design {
                d: &self.design,
                amount: self.amount,
                ink,
            }
        }
    }

    pub(crate) fn new(design: crate::design::ResolvedDesign, amount: u8, classic: bool) -> ArtLook {
        ArtLook {
            design,
            amount,
            classic,
        }
    }
}

/// Everything the composer reads.
pub(crate) struct Env<'a> {
    pub d: &'a SheetData,
    pub layout: &'a Layout,
    pub o: &'a ComposeOptions,
    pub geo: GridGeometry,
    /// A slots block is placed, so the spell tables leave the casting strips and slots to it.
    pub slots_placed: bool,
}

/// What became of one placed block (spec §11.2, build contract).
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BlockReport {
    /// Printed page number (1-based) of the block's designed page.
    pub page: usize,
    /// Id of the designed page.
    pub page_id: String,
    pub block_id: String,
    /// The block's name as the editor shows it: its title, else its kind's name.
    pub name: String,
    pub rect: RectPt,
    pub arrangement: String,
    /// Text size the block printed at, in points.
    pub fitted_size: f32,
    /// Content entries (rows, features, sections) printed in the block.
    pub placed: usize,
    /// Entries that went on in a later block or on a continuation page.
    pub overflow: usize,
    /// Page number where the rest of the content continues.
    pub continues_on: Option<usize>,
    /// Page number where a whole block that did not fit printed in full.
    pub printed_whole_on: Option<usize>,
    pub warnings: Vec<String>,
}

/// What a printed page is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(tag = "type", content = "index", rename_all = "camelCase")]
pub enum PageKind {
    /// Designed page `i` of the layout's printed pages.
    Designed(usize),
    /// A continuation page after designed page `i`.
    Continuation(usize),
    /// A page of generated cards (after the layout's pages; previews only).
    Cards,
}

/// A composed sheet, before cards, footers and serialisation.
#[derive(Debug, Clone)]
pub(crate) struct Composed {
    pub pages: Vec<PdfPage>,
    pub kinds: Vec<PageKind>,
    pub blocks: Vec<BlockReport>,
    /// Core kinds the layout does not place (their content is not on the sheet).
    pub not_on_sheet: Vec<String>,
}

/// Page numbers found by a pass: where each designed page, cut block and moved block landed.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Numbers {
    pub designed: HashMap<usize, u32>,
    pub resume: HashMap<(usize, usize), u32>,
    pub whole: HashMap<(usize, usize), u32>,
}

/// The environment and the resolved plan of `layout` for this character.
fn prepare<'a>(
    d: &'a SheetData,
    layout: &'a Layout,
    o: &'a ComposeOptions,
) -> (Env<'a>, plan::Plan) {
    let mut env = Env {
        d,
        layout,
        o,
        geo: GridGeometry::for_paper(o.lopts.paper),
        slots_placed: false,
    };
    let mut plan = plan::plan(&env);
    env.slots_placed = plan
        .pages
        .iter()
        .flat_map(|p| &p.blocks)
        .any(|b| b.kind_id == "slots");
    flex::apply(&env, &mut plan);
    (env, plan)
}

/// Compose `d` with `layout`.
pub(crate) fn compose(d: &SheetData, layout: &Layout, o: &ComposeOptions) -> Composed {
    let (env, plan) = prepare(d, layout, o);
    let first = page::run(&env, &plan, &Numbers::default());
    let second = page::run(&env, &plan, &first.found);
    debug_assert_eq!(first.pages.len(), second.pages.len());
    let mut pages = second.pages;
    separate_mirrors(&mut pages);
    Composed {
        pages,
        kinds: second.kinds,
        blocks: second.reports,
        not_on_sheet: not_on_sheet(d, layout),
    }
}

/// What each block does at a single layout pass: overflow, moves and fitted sizes, without the
/// second pass that settles page numbers (a swap compares arrangements by these alone).
pub(crate) fn measure(d: &SheetData, layout: &Layout, o: &ComposeOptions) -> Vec<BlockReport> {
    let (env, plan) = prepare(d, layout, o);
    page::run(&env, &plan, &Numbers::default()).reports
}

/// A field name repeated on the sheet is a mirror (one value shown twice, like the name in
/// every page header). Two blocks of one kind can print the same item differently (a narrow
/// table shortens a value): such a field gets its own name (`name.2`, `name.3`...), so a filled
/// form never overwrites one with the other.
fn separate_mirrors(pages: &mut [PdfPage]) {
    use crate::pdf_form::FieldKind;
    use std::collections::HashSet;
    let value = |k: &FieldKind| match k {
        FieldKind::Text(t) => t.value.clone(),
        FieldKind::Check(c) => c.checked.to_string(),
    };
    let mut names: HashSet<String> = pages
        .iter()
        .flat_map(|p| &p.ops)
        .filter_map(|op| match op {
            PageOp::Field(f) => Some(f.name.clone()),
            _ => None,
        })
        .collect();
    // name -> the values printed under it, each with the name it ended up with.
    let mut seen: HashMap<String, Vec<(String, String)>> = HashMap::new();
    for op in pages.iter_mut().flat_map(|p| p.ops.iter_mut()) {
        let PageOp::Field(f) = op else { continue };
        let v = value(&f.kind);
        let printed = seen.entry(f.name.clone()).or_default();
        if let Some((_, name)) = printed.iter().find(|(pv, _)| *pv == v) {
            f.name = name.clone();
            continue;
        }
        if !printed.is_empty() {
            let mut n = 2;
            while names.contains(&format!("{}.{n}", f.name)) {
                n += 1;
            }
            let renamed = format!("{}.{n}", f.name);
            names.insert(renamed.clone());
            printed.push((v, renamed.clone()));
            f.name = renamed;
        } else {
            printed.push((v, f.name.clone()));
        }
    }
}

/// Names of the core kinds with content for this character that no block of `layout` shows
/// (spec §11.3, [`core_kinds_left_out`](crate::sheet_layout::core_kinds_left_out)).
fn not_on_sheet(d: &SheetData, layout: &Layout) -> Vec<String> {
    crate::sheet_layout::core_kinds_left_out(layout)
        .into_iter()
        .filter(|k| kind_has_content(d, k.id))
        .map(|k| k.name.to_string())
        .collect()
}

/// Whether a core kind has anything to print for this character.
fn kind_has_content(d: &SheetData, kind: &str) -> bool {
    match kind {
        "attacks" => !d.combat.attacks.is_empty(),
        "features" => !d.features.is_empty(),
        "spells" | "slots" => !d.spellcasting.casters.is_empty(),
        "equipment" => !d.gear.items.is_empty(),
        _ => true,
    }
}

/// Inset of a picture inside its frame, in points.
const PICTURE_INSET: f32 = 2.0;

/// Put the pictures into their frames (contained, centred, never cropped); a frame without a
/// picture stays empty. `companions` are the companions' pictures in order (#109). Returns the
/// images the pages now point at.
pub(crate) fn place_pictures(
    pages: &mut [PdfPage],
    portrait: Option<PdfImage>,
    companions: &[Option<PdfImage>],
) -> Vec<PdfImage> {
    let mut images: Vec<PdfImage> = Vec::new();
    // Where each source picture went in `images`: the portrait, then each companion's.
    let mut indices: Vec<Option<usize>> = vec![None; companions.len() + 1];
    for page in pages.iter_mut() {
        let ops = std::mem::take(&mut page.ops);
        for op in ops {
            let PageOp::Image {
                x,
                y,
                w,
                h,
                index,
                alt,
            } = op
            else {
                page.ops.push(op);
                continue;
            };
            let slot = if index == units::PORTRAIT_SLOT {
                0
            } else if let Some(i) =
                units::companion_of_slot(index).filter(|i| *i < companions.len())
            {
                i + 1
            } else {
                page.ops.push(PageOp::Image {
                    x,
                    y,
                    w,
                    h,
                    index,
                    alt,
                });
                continue;
            };
            let img = if slot == 0 {
                portrait.as_ref()
            } else {
                companions[slot - 1].as_ref()
            };
            let Some(img) = img else { continue };
            let at = *indices[slot].get_or_insert_with(|| {
                images.push(img.clone());
                images.len() - 1
            });
            let (bw, bh) = (w - 2.0 * PICTURE_INSET, h - 2.0 * PICTURE_INSET);
            let scale = (bw / img.width as f32).min(bh / img.height as f32);
            let (iw, ih) = (img.width as f32 * scale, img.height as f32 * scale);
            page.ops.push(PageOp::Image {
                x: x + (w - iw) / 2.0,
                y: y + (h - ih) / 2.0,
                w: iw,
                h: ih,
                index: at,
                alt,
            });
        }
    }
    images
}
