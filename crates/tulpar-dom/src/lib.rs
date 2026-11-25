//! DOM node hierarchy, arena tree storage, attributes, and mutation invariants.

pub mod arena;
pub mod types;

pub use arena::{DocumentTree, DomError, Node};
pub use types::{Attribute, DocumentTypeData, ElementData, Namespace, NodeData};
