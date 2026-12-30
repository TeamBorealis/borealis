//! Sheet layouts (#87, spec `specs/sheet-layout-editor/spec.md`): the layout file model, the block
//! catalogue, validation of untrusted files, grid maths and the built-in layouts.
//!
//! Every sheet is composed from a layout ([`crate::compose`]); the app's default is the built-in
//! Borealis layout for the character's edition.

mod builtin;
mod catalogue;
mod catalogue_info;
mod coverage;
mod geometry;
mod model;
mod validate;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod validate_tests;

pub use builtin::{
    builtin_for, builtin_layouts, is_builtin_id, is_classic, BOREALIS_ID, BUILTIN_PREFIX,
    CLASSIC_ID,
};
pub use catalogue::{block_kind, Arrangement, BlockFit, BlockGroup, BlockKind, Frame, CATALOGUE};
pub use catalogue_info::{
    catalogue_json, fit_id, group_id, layout_catalogue, ArrangementInfo, BlockKindInfo, GridInfo,
    LayoutCatalogue,
};
pub use coverage::core_kinds_left_out;
pub use geometry::{GridGeometry, RectPt, GUTTER_PT};
pub use model::{
    Block, BlockTextFit, Continuation, GridSize, Layout, LayoutEdition, LayoutPage, LayoutStyle,
    PageRole, PrintRule, TextSizes, WhenEmpty, BLOCK_FLOOR, GRID_COLUMNS, GRID_ROWS,
    LABEL_FLOOR_PT, LAYOUT_FILE_EXTENSION, LAYOUT_FORMAT, LAYOUT_VERSION, TEXT_BASE_RANGE,
    TEXT_FLOOR_PT, TEXT_MIN_RANGE, TEXT_WARN_PT,
};
pub use validate::{
    check_layout, parse_layout, LayoutError, LayoutImport, LayoutProblem, ProblemAction,
    UnplacedBlock, MAX_BLOCKS_PER_PAGE, MAX_DESCRIPTION_CHARS, MAX_FILE_BYTES, MAX_NAME_CHARS,
    MAX_OTHER_CHARS, MAX_PAGES, MAX_TITLE_CHARS,
};
