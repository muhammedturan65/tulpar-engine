//! Tulpar Engine Layout & Fragment Tree subsystem.
//! Implements Box Model, Block Formatting Context (BFC), Inline Formatting Context (IFC),
//! sizing, margin collapsing, positioning, and immutable fragment tree generation.

pub mod box_model;
pub mod context;
pub mod engine;
pub mod fragment;
pub mod text;

pub use box_model::{Dimensions, EdgeDimensions};
pub use context::{ContainingBlock, FormattingContext};
pub use engine::LayoutEngine;
pub use fragment::{FragmentId, FragmentKind, FragmentNode, FragmentTree};
pub use text::{FontMetrics, TextLine};
