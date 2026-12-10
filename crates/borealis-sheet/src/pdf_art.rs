//! Design art layers in the PDF (#87, spec §9.9): each layer is a vector Form XObject with a
//! transparency group, written once per document (deduplicated by key) and placed on every page by
//! reference with the layer's ExtGState alpha. A transparency group keeps overlapping fills inside
//! one layer from darkening each other when the layer fades (art README, "Renderer requirement").
//!
//! Purely additive: a document without [`PageOp::DesignArt`] writes exactly the bytes it wrote
//! before this module existed.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::sync::Arc;

use crate::pdf::{PageOp, PdfPage, Writer};
use crate::pdf_draw::{gs_name, paint_path, path_ops, Paint, Path};

/// A rectangle `(x, y, w, h)` in the form's units, y down.
pub(crate) type Area = (f32, f32, f32, f32);

/// A texture tile repeated over `area` as a PDF tiling pattern.
#[derive(Debug, Clone)]
pub(crate) struct Tile {
    pub w: f32,
    pub h: f32,
    pub paths: Vec<(Path, Paint)>,
    pub area: Area,
}

/// One art layer's drawing, in its own units (y down).
#[derive(Debug, Clone)]
pub(crate) struct ArtForm {
    /// Identity within a document: forms with equal keys are written once.
    pub key: String,
    /// Extent of the drawing (strokes included), y down.
    pub bounds: Area,
    /// Clip applied before drawing.
    pub clip: Option<Area>,
    pub paths: Vec<(Path, Paint)>,
    pub tile: Option<Tile>,
}

impl ArtForm {
    /// Every opacity used inside the form (each needs an ExtGState).
    pub(crate) fn alphas(&self) -> impl Iterator<Item = f32> + '_ {
        let tile = self.tile.iter().flat_map(|t| t.paths.iter());
        self.paths.iter().chain(tile).map(|(_, p)| p.opacity)
    }

    /// The form's content stream (y flipped to PDF up, as the shared art pieces are).
    pub(crate) fn content(&self) -> String {
        let mut s = String::new();
        if let Some((x, y, w, h)) = self.clip {
            path_ops(&mut s, &Path::rect(x, y, w, h), 0.0);
            s.push_str("W n\n");
        }
        for (path, paint) in &self.paths {
            paint_path(&mut s, path, paint, 0.0);
        }
        if let Some(t) = &self.tile {
            let (x, y, w, h) = t.area;
            s.push_str("/Pattern cs /P0 scn ");
            path_ops(&mut s, &Path::rect(x, y, w, h), 0.0);
            s.push_str("f\n");
        }
        s
    }

    /// Content of the tile's pattern cell.
    fn tile_content(t: &Tile) -> String {
        let mut s = String::new();
        for (path, paint) in &t.paths {
            paint_path(&mut s, path, paint, 0.0);
        }
        s
    }
}

/// A form placed on a page: origin `(x, y)` (page space, y down), `(sx, sy)` points per unit,
/// painted at `alpha`.
#[derive(Debug, Clone)]
pub(crate) struct FormPlacement {
    pub form: Arc<ArtForm>,
    pub x: f32,
    pub y: f32,
    pub sx: f32,
    pub sy: f32,
    pub alpha: f32,
}

impl FormPlacement {
    /// Opacities of the placement and of everything inside its form.
    pub(crate) fn alphas(&self) -> Vec<f32> {
        std::iter::once(self.alpha)
            .chain(self.form.alphas())
            .collect()
    }
}

/// The document's design forms in first-use order, and their XObject resource entries.
pub(crate) struct DesignForms {
    index: HashMap<String, usize>,
    pub resources: String,
}

impl DesignForms {
    /// Collect every [`PageOp::DesignArt`] form of `pages` and write each once. `gstates` is the
    /// document's ExtGState dictionary body (every alpha, including the forms' own).
    pub(crate) fn write(w: &mut Writer, pages: &[PdfPage], gstates: &str) -> DesignForms {
        let mut forms: Vec<Arc<ArtForm>> = Vec::new();
        let mut index = HashMap::new();
        for op in pages.iter().flat_map(|p| &p.ops) {
            if let PageOp::DesignArt(p) = op {
                if !index.contains_key(&p.form.key) {
                    index.insert(p.form.key.clone(), forms.len());
                    forms.push(Arc::clone(&p.form));
                }
            }
        }
        let mut resources = String::new();
        for (n, form) in forms.iter().enumerate() {
            let pattern = form.tile.as_ref().map(|t| {
                let id = w.alloc(1);
                w.flate_stream(
                    id,
                    &format!(
                        "/Type /Pattern /PatternType 1 /PaintType 1 /TilingType 1 \
                         /BBox [ 0 {:.2} {:.2} 0 ] /XStep {:.2} /YStep {:.2} \
                         /Resources << /ExtGState << {gstates}>> >>",
                        -t.h, t.w, t.w, t.h
                    ),
                    ArtForm::tile_content(t).as_bytes(),
                );
                format!("/Pattern << /P0 {id} 0 R >> ")
            });
            let id = w.alloc(1);
            let (x, y, bw, bh) = form.bounds;
            w.flate_stream(
                id,
                &format!(
                    "/Type /XObject /Subtype /Form /FormType 1 /BBox [ {:.0} {:.0} {:.0} {:.0} ] \
                     /Group << /Type /Group /S /Transparency >> \
                     /Resources << /ExtGState << {gstates}>> {}>>",
                    (x - 1.0).floor(),
                    (-(y + bh) - 1.0).floor(),
                    (x + bw + 1.0).ceil(),
                    (-y + 1.0).ceil(),
                    pattern.unwrap_or_default()
                ),
                form.content().as_bytes(),
            );
            let _ = write!(resources, "/DA{n} {id} 0 R ");
        }
        DesignForms { index, resources }
    }

    /// Page content placing `p` (page height `page_h`).
    pub(crate) fn place(&self, out: &mut String, p: &FormPlacement, page_h: f32) {
        let Some(n) = self.index.get(&p.form.key) else {
            return;
        };
        out.push_str("q ");
        if let Some(gs) = gs_name(p.alpha) {
            let _ = write!(out, "/{gs} gs ");
        }
        let _ = writeln!(
            out,
            "{:.4} 0 0 {:.4} {:.2} {:.2} cm /DA{n} Do Q",
            p.sx,
            p.sy,
            p.x,
            page_h - p.y
        );
    }
}
