//! Tulpar Engine Layout & Fragment Tree subsystem.
//! Implements Box Model, Block Formatting Context (BFC), Inline Formatting Context (IFC),
//! sizing, margin collapsing, positioning, and immutable fragment tree generation.

pub mod box_model;
pub mod container_queries;
pub mod context;
pub mod engine;
pub mod flex;
pub mod fragment;
pub mod fragmentation;
pub mod grid;
pub mod incremental;
pub mod parallel;
pub mod subgrid;
pub mod table;
pub mod text;
pub mod typography;
pub mod writing_mode;

pub use box_model::{Dimensions, EdgeDimensions};
pub use container_queries::{ContainerContext, ContainerInfo, ContainerQuery};
pub use context::{ContainingBlock, FormattingContext};
pub use engine::LayoutEngine;
pub use flex::FlexFormattingContext;
pub use fragment::{FragmentId, FragmentKind, FragmentNode, FragmentTree};
pub use fragmentation::FragmentationContext;
pub use grid::GridFormattingContext;
pub use incremental::{LayoutDirtyFlags, LayoutInvalidator};
pub use parallel::{LayoutMode, ParallelLayoutEngine};
pub use subgrid::SubgridResolver;
pub use table::TableFormattingContext;
pub use text::{FontMetrics, TextLine};
pub use typography::{
    ArabicJoiningForm, ArabicShaper, BidiSegmenter, CaretCalculator, CaretGeometry, Direction,
    FontCache, FontFace, FontFormat, FontShaper, Glyph, GlyphRun, Script, TextSelection,
};
pub use writing_mode::{LogicalPoint, LogicalRect, LogicalSize};
