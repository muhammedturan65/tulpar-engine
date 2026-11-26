//! Tulpar Engine Layout & Fragment Tree subsystem.
//! Implements Box Model, Block Formatting Context (BFC), Inline Formatting Context (IFC),
//! sizing, margin collapsing, positioning, and immutable fragment tree generation.

pub mod box_model;
pub mod context;
pub mod engine;
pub mod flex;
pub mod fragment;
pub mod grid;
pub mod table;
pub mod text;

pub use box_model::{Dimensions, EdgeDimensions};
pub use context::{ContainingBlock, FormattingContext};
pub use engine::LayoutEngine;
pub use flex::FlexFormattingContext;
pub use fragment::{FragmentId, FragmentKind, FragmentNode, FragmentTree};
pub use grid::GridFormattingContext;
pub use table::TableFormattingContext;
pub use text::{FontMetrics, TextLine};
