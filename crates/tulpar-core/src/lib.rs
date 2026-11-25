//! Core foundation types, identifiers, and capability tracking for Tulpar Engine.

pub mod capability;
pub mod geometry;
pub mod id;

pub use capability::{get_engine_capabilities, CapabilityStatus, SubsystemCapability};
pub use geometry::{Point, Rect, Size};
pub use id::{FrameId, NodeId, PageId, ProcessId, TabId};
