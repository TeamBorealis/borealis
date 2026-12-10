//! #87 **TEMPORARY** stand-ins for the engine's editor seams (spec §11, §13), so the layout editor
//! works end to end before the engine track's M2-M4 land on main.
//!
//! - [`compose_preview`] replaces `borealis_sheet::compose_preview` (build contracts, "Engine public
//!   API"): it reports every block's rectangle from the grid maths only. Page HTML is empty, nothing
//!   is fitted or measured (`fitted_size` is the block's base size, no overflow), and `provisional`
//!   is `true`. The editor draws frames and titles from the layout itself.
//! - [`adapt_swap`] replaces `borealis_sheet::adapt_swap`: it exchanges the two rectangles exactly
//!   (§11.2 rule 2) and keeps both arrangements; nothing is measured (`fits: null`).
//!
//! When the engine functions are on main, these two bodies call them and map their results onto the
//! same DTOs; the UI needs no change (it shows fit data only when present). Delete this file then.

use borealis_sheet::sheet_layout::{block_kind, Block, GridGeometry, Layout, RectPt};
use borealis_sheet::Paper;
use serde::{Deserialize, Serialize};

use crate::error::{ApiError, ApiResult};
use crate::settings::SheetPaperSetting;
use crate::sheet_design_api::{design_info, LookOverrides};
use crate::state::AppState;

/// The look the editor previews (`SheetLook` in the UI).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SheetLookDto {
    pub design: String,
    pub art_amount: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct RectDto {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl From<RectPt> for RectDto {
    fn from(r: RectPt) -> Self {
        Self {
            x: r.x,
            y: r.y,
            w: r.w,
            h: r.h,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PreviewPage {
    pub html: String,
    pub kind: &'static str,
    pub index: usize,
    pub number: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BlockReport {
    pub page: usize,
    pub block_id: String,
    pub rect: RectDto,
    pub arrangement: String,
    pub fitted_size: f32,
    pub placed: usize,
    pub overflow: usize,
    pub continues_on: Option<usize>,
    pub printed_whole_on: Option<usize>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DesignReport {
    pub id: String,
    pub name: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ComposedPreview {
    pub pages: Vec<PreviewPage>,
    pub blocks: Vec<BlockReport>,
    pub not_on_sheet: Vec<String>,
    pub page_count: usize,
    pub design: DesignReport,
    pub ink_use: borealis_sheet::design::InkUse,
    pub provisional: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SwapSide {
    pub block_id: String,
    pub arrangement: String,
    pub arrangement_name: String,
    pub changed: bool,
    pub fits: Option<bool>,
    pub fitted_size: Option<f32>,
    pub overflow: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SwapOutcome {
    pub layout: Layout,
    pub a: SwapSide,
    pub b: SwapSide,
    pub provisional: bool,
}

fn grid_paper(paper: SheetPaperSetting) -> Paper {
    match paper {
        SheetPaperSetting::A4 => Paper::A4,
        SheetPaperSetting::Letter => Paper::Letter,
    }
}

fn cells(v: i64) -> u32 {
    u32::try_from(v.max(0)).unwrap_or(0)
}

fn arrangement_of(b: &Block) -> String {
    b.effective_arrangement().unwrap_or_default().to_string()
}

/// The block reports of a layout from its geometry alone (no fit data).
#[must_use]
pub fn geometry_reports(layout: &Layout, paper: SheetPaperSetting) -> Vec<BlockReport> {
    let grid = GridGeometry::for_paper(grid_paper(paper));
    layout
        .pages
        .iter()
        .enumerate()
        .flat_map(|(pi, page)| {
            page.blocks.iter().map(move |b| BlockReport {
                page: pi,
                block_id: b.id.clone(),
                rect: grid
                    .cell_rect(cells(b.x), cells(b.y), cells(b.w), cells(b.h))
                    .into(),
                arrangement: arrangement_of(b),
                fitted_size: b
                    .fit
                    .as_ref()
                    .and_then(|f| f.base)
                    .unwrap_or(layout.text.base),
                placed: 0,
                overflow: 0,
                continues_on: None,
                printed_whole_on: None,
                warnings: Vec::new(),
            })
        })
        .collect()
}

/// Exchange two blocks' rectangles exactly (§11.2 rule 2), keeping their arrangements.
///
/// # Errors
/// `invalid_argument` for a bad page, an unknown block id or `a == b`.
pub fn swap_exact(layout: &Layout, page: usize, a: &str, b: &str) -> ApiResult<SwapOutcome> {
    let p = layout
        .pages
        .get(page)
        .ok_or_else(|| ApiError::invalid("No such page."))?;
    let find = |id: &str| p.blocks.iter().position(|blk| blk.id == id);
    let (Some(ia), Some(ib)) = (find(a), find(b)) else {
        return Err(ApiError::invalid("No such block on this page."));
    };
    if ia == ib {
        return Err(ApiError::invalid("A block cannot swap with itself."));
    }
    let (ba, bb) = (&p.blocks[ia], &p.blocks[ib]);
    let moved_a = Block {
        x: bb.x,
        y: bb.y,
        w: bb.w,
        h: bb.h,
        ..ba.clone()
    };
    let moved_b = Block {
        x: ba.x,
        y: ba.y,
        w: ba.w,
        h: ba.h,
        ..bb.clone()
    };
    let side = |blk: &Block| SwapSide {
        block_id: blk.id.clone(),
        arrangement: arrangement_of(blk),
        arrangement_name: block_kind(&blk.kind)
            .and_then(|k| k.arrangement(&arrangement_of(blk)))
            .map_or_else(String::new, |a| a.name.to_string()),
        changed: false,
        fits: None,
        fitted_size: None,
        overflow: 0,
    };
    let (sa, sb) = (side(&moved_a), side(&moved_b));
    let mut pages = layout.pages.clone();
    pages[page].blocks[ia] = moved_a;
    pages[page].blocks[ib] = moved_b;
    Ok(SwapOutcome {
        layout: Layout {
            pages,
            ..layout.clone()
        },
        a: sa,
        b: sb,
        provisional: true,
    })
}

impl AppState {
    /// TEMPORARY: the editor canvas data from the layout geometry (see the module docs).
    ///
    /// # Errors
    /// `not_found` when the character is not open.
    pub fn compose_preview(
        &self,
        character_id: &str,
        layout: &Layout,
        look: &SheetLookDto,
        paper: SheetPaperSetting,
        ink: bool,
    ) -> ApiResult<ComposedPreview> {
        let sheet = self.settings()?.sheet;
        let info = self.read(character_id, |ctx, s| {
            let snap = ctx.hub.engine.derive(&s.character.build);
            Ok(design_info(
                Some(&look.design),
                Some(look.art_amount),
                &snap.classes,
                &sheet,
                LookOverrides {
                    amount: Some(look.art_amount),
                    ink: Some(ink),
                    paper: Some(paper),
                },
            ))
        })?;
        let pages = (0..layout.pages.len())
            .map(|i| PreviewPage {
                html: String::new(),
                kind: "designed",
                index: i,
                number: i + 1,
            })
            .collect();
        Ok(ComposedPreview {
            pages,
            blocks: geometry_reports(layout, paper),
            not_on_sheet: crate::sheet_layout_api::leaves_out(layout),
            page_count: layout.pages.len(),
            design: DesignReport {
                id: info.design.id,
                name: info.design.label,
                reason: info.reason,
            },
            ink_use: info.ink_use,
            provisional: true,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use borealis_sheet::sheet_layout::builtin_layouts;

    fn compact() -> Layout {
        builtin_layouts()
            .into_iter()
            .find(|l| l.id == "builtin:compact")
            .expect("compact")
    }

    #[test]
    fn reports_follow_the_grid_per_paper() {
        let l = compact();
        let letter = geometry_reports(&l, SheetPaperSetting::Letter);
        let a4 = geometry_reports(&l, SheetPaperSetting::A4);
        let blocks: usize = l.pages.iter().map(|p| p.blocks.len()).sum();
        assert_eq!(letter.len(), blocks);
        let first = &l.pages[0].blocks[0];
        assert_eq!(letter[0].block_id, first.id);
        assert!((letter[0].rect.x - 42.0).abs() < 0.01 || first.x != 0);
        assert!(a4[0].rect.w < letter[0].rect.w, "A4 columns are narrower");
        assert!(letter
            .iter()
            .all(|r| r.overflow == 0 && r.fitted_size > 0.0));
        let wire = serde_json::to_value(&letter[0]).expect("json");
        for key in [
            "page",
            "blockId",
            "rect",
            "arrangement",
            "fittedSize",
            "continuesOn",
            "printedWholeOn",
        ] {
            assert!(wire.get(key).is_some(), "{key}");
        }
    }

    #[test]
    fn a_swap_exchanges_the_rectangles_exactly_and_touches_nothing_else() {
        let l = compact();
        let p = &l.pages[0];
        let (a, b) = (p.blocks[0].clone(), p.blocks[1].clone());
        let out = swap_exact(&l, 0, &a.id, &b.id).expect("swap");
        let q = &out.layout.pages[0];
        let na = q.blocks.iter().find(|x| x.id == a.id).expect("a");
        let nb = q.blocks.iter().find(|x| x.id == b.id).expect("b");
        assert_eq!((na.x, na.y, na.w, na.h), (b.x, b.y, b.w, b.h));
        assert_eq!((nb.x, nb.y, nb.w, nb.h), (a.x, a.y, a.w, a.h));
        assert_eq!(na.arrangement, a.arrangement);
        for (old, new) in p.blocks.iter().zip(&q.blocks).skip(2) {
            assert_eq!(old, new);
        }
        assert!(out.provisional && out.a.fits.is_none() && !out.a.changed);
        assert!(!out.a.arrangement_name.is_empty());
        assert!(swap_exact(&l, 0, &a.id, &a.id).is_err());
        assert!(swap_exact(&l, 9, &a.id, &b.id).is_err());
        assert!(swap_exact(&l, 0, &a.id, "nope").is_err());
    }
}
