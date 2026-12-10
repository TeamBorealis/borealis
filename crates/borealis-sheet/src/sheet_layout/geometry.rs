//! Grid maths (spec §5): one 12 x 58 grid on every paper. Cells are a little narrower and taller on
//! A4, so a layout never needs converting. Page space: top-left origin, y down, points.

use super::model::{GRID_COLUMNS, GRID_ROWS};
use crate::Paper;

/// Space between neighbouring blocks, both ways, in points.
pub const GUTTER_PT: f32 = 6.0;
/// Start edge of the grid area on both papers.
const GRID_LEFT: f32 = 42.0;
/// Top edge of the grid area on both papers.
const GRID_TOP: f32 = 40.0;
/// End edge of the grid area: Letter, A4.
const GRID_RIGHT: (f32, f32) = (570.0, 553.0);
/// Bottom edge of the grid area: Letter, A4.
const GRID_BOTTOM: (f32, f32) = (736.0, 794.0);

/// A rectangle in page points.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
pub struct RectPt {
    /// Start edge.
    pub x: f32,
    /// Top edge.
    pub y: f32,
    /// Width.
    pub w: f32,
    /// Height.
    pub h: f32,
}

/// The grid placed on one paper size.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GridGeometry {
    /// Start edge of column 0.
    pub left: f32,
    /// Top edge of row 0.
    pub top: f32,
    /// Distance from one column's start to the next (column width + gutter).
    pub col_pitch: f32,
    /// Distance from one row's top to the next.
    pub row_pitch: f32,
}

impl GridGeometry {
    /// The grid on `paper`: Letter has 38.5 pt columns and 12 pt rows, A4 about 37.1 pt and 13 pt.
    #[must_use]
    pub fn for_paper(paper: Paper) -> GridGeometry {
        let (right, bottom) = match paper {
            Paper::Letter => (GRID_RIGHT.0, GRID_BOTTOM.0),
            Paper::A4 => (GRID_RIGHT.1, GRID_BOTTOM.1),
        };
        GridGeometry {
            left: GRID_LEFT,
            top: GRID_TOP,
            // The last column ends at `right`: 12 pitches minus the trailing gutter.
            col_pitch: (right - GRID_LEFT + GUTTER_PT) / cells(GRID_COLUMNS),
            row_pitch: (bottom - GRID_TOP) / cells(GRID_ROWS),
        }
    }

    /// Width of one column (pitch minus gutter).
    #[must_use]
    pub fn column_width(&self) -> f32 {
        self.col_pitch - GUTTER_PT
    }

    /// The rectangle of a block at cell `(x, y)` spanning `w` x `h` cells:
    /// `w * col_pitch - gutter` by `h * row_pitch - gutter`.
    #[must_use]
    pub fn cell_rect(&self, x: u32, y: u32, w: u32, h: u32) -> RectPt {
        RectPt {
            x: self.left + cells(x) * self.col_pitch,
            y: self.top + cells(y) * self.row_pitch,
            w: cells(w) * self.col_pitch - GUTTER_PT,
            h: cells(h) * self.row_pitch - GUTTER_PT,
        }
    }

    /// The cell containing page point `(px, py)`, or `None` outside the grid area.
    #[must_use]
    pub fn cell_at(&self, px: f32, py: f32) -> Option<(u32, u32)> {
        let cx = ((px - self.left) / self.col_pitch).floor();
        let cy = ((py - self.top) / self.row_pitch).floor();
        let inside = |v: f32, n: u32| v >= 0.0 && v < cells(n);
        if !(inside(cx, GRID_COLUMNS) && inside(cy, GRID_ROWS)) {
            return None;
        }
        // In range 0..58 and whole, so the casts are exact.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        Some((cx as u32, cy as u32))
    }
}

/// A small cell count as points maths operand (exact for every grid value).
#[allow(clippy::cast_precision_loss)]
fn cells(n: u32) -> f32 {
    n as f32
}
