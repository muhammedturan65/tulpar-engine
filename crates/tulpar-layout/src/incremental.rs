//! Incremental Layout and Dirty-Bit Invalidation Graph (M026).
//!
//! Provides fine-grained invalidation propagation so that unchanged DOM subtrees
//! can skip recomputation and reuse cached layout geometry.

use std::collections::HashMap;
use tulpar_core::{NodeId, Rect};
use tulpar_dom::DocumentTree;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LayoutDirtyFlags(pub u8);

impl LayoutDirtyFlags {
    pub const CLEAN: Self = Self(0);
    pub const SELF_STYLE: Self = Self(1 << 0);
    pub const SELF_SIZE: Self = Self(1 << 1);
    pub const SELF_POSITION: Self = Self(1 << 2);
    pub const CHILDREN_DIRTY: Self = Self(1 << 3);
    pub const DESCENDANTS_DIRTY: Self = Self(1 << 4);

    pub fn is_clean(&self) -> bool {
        self.0 == 0
    }

    pub fn contains(&self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    pub fn insert(&mut self, other: Self) {
        self.0 |= other.0;
    }
}

pub struct LayoutInvalidator {
    pub flags: HashMap<NodeId, LayoutDirtyFlags>,
    pub cached_geometry: HashMap<NodeId, Rect<f32>>,
}

impl Default for LayoutInvalidator {
    fn default() -> Self {
        Self::new()
    }
}

impl LayoutInvalidator {
    pub fn new() -> Self {
        Self {
            flags: HashMap::new(),
            cached_geometry: HashMap::new(),
        }
    }

    /// Marks a node dirty and propagates invalidation flags up to document root.
    pub fn mark_dirty(&mut self, node_id: NodeId, flags: LayoutDirtyFlags, tree: &DocumentTree) {
        let entry = self.flags.entry(node_id).or_insert(LayoutDirtyFlags::CLEAN);
        entry.insert(flags);

        // Propagate CHILDREN_DIRTY / DESCENDANTS_DIRTY up to root
        let mut curr = tree.get(node_id).and_then(|n| n.parent);
        while let Some(parent_id) = curr {
            let parent_entry = self
                .flags
                .entry(parent_id)
                .or_insert(LayoutDirtyFlags::CLEAN);
            parent_entry.insert(LayoutDirtyFlags::CHILDREN_DIRTY);
            parent_entry.insert(LayoutDirtyFlags::DESCENDANTS_DIRTY);
            curr = tree.get(parent_id).and_then(|n| n.parent);
        }
    }

    /// Checks whether a node needs recomputation.
    pub fn is_dirty(&self, node_id: NodeId) -> bool {
        self.flags
            .get(&node_id)
            .map(|f| !f.is_clean())
            .unwrap_or(false)
    }

    pub fn cache_geometry(&mut self, node_id: NodeId, rect: Rect<f32>) {
        self.cached_geometry.insert(node_id, rect);
    }

    pub fn get_cached(&self, node_id: NodeId) -> Option<Rect<f32>> {
        self.cached_geometry.get(&node_id).copied()
    }

    pub fn clean_node(&mut self, node_id: NodeId) {
        self.flags.insert(node_id, LayoutDirtyFlags::CLEAN);
    }

    pub fn clear_all_dirty(&mut self) {
        self.flags.clear();
    }
}
