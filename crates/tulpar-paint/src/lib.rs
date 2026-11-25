//! Tulpar Engine Paint, Display List, Stacking Contexts, and 2D Compositing.

pub mod compositor;
pub mod display_list;
pub mod painter;
pub mod rasterizer;
pub mod stacking;

pub use compositor::{CompositorBackend, CompositorError, GpuCompositorState, SoftwareCompositor};
pub use display_list::{DisplayItem, DisplayList};
pub use painter::PaintEngine;
pub use rasterizer::{SoftwareSurface, VisualDiffResult};
pub use stacking::StackingContext;
