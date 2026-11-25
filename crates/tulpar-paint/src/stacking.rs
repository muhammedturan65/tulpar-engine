//! CSS 2.1 Appendix E Stacking Context tree construction and paint ordering.

use tulpar_layout::{FragmentId, FragmentKind, FragmentTree};
use tulpar_style::Position;

/// A node in the CSS 2.1 Stacking Context hierarchy.
#[derive(Debug, Clone, PartialEq)]
pub struct StackingContext {
    pub fragment_id: FragmentId,
    pub z_index: i32,
    pub opacity: f32,
    /// Child stacking contexts with negative z-index (sorted lowest first).
    pub negative_z_children: Vec<StackingContext>,
    /// In-flow non-positioned block-level descendants.
    pub block_descendants: Vec<FragmentId>,
    /// In-flow non-positioned inline-level descendants (text, inlines).
    pub inline_descendants: Vec<FragmentId>,
    /// Positioned descendants with z-index: 0 or auto.
    pub zero_or_auto_positioned: Vec<StackingContext>,
    /// Child stacking contexts with positive z-index (sorted lowest first).
    pub positive_z_children: Vec<StackingContext>,
}

impl StackingContext {
    pub fn new(fragment_id: FragmentId, z_index: i32, opacity: f32) -> Self {
        Self {
            fragment_id,
            z_index,
            opacity,
            negative_z_children: Vec::new(),
            block_descendants: Vec::new(),
            inline_descendants: Vec::new(),
            zero_or_auto_positioned: Vec::new(),
            positive_z_children: Vec::new(),
        }
    }

    /// Sorts children by their respective z-index for correct painting order.
    pub fn sort_children(&mut self) {
        self.negative_z_children.sort_by_key(|sc| sc.z_index);
        self.positive_z_children.sort_by_key(|sc| sc.z_index);
        for sc in &mut self.negative_z_children {
            sc.sort_children();
        }
        for sc in &mut self.zero_or_auto_positioned {
            sc.sort_children();
        }
        for sc in &mut self.positive_z_children {
            sc.sort_children();
        }
    }

    /// Determines if a fragment establishes a new stacking context according to CSS 2.1 / CSS Color 3.
    pub fn establishes_stacking_context(tree: &FragmentTree, id: FragmentId) -> bool {
        let node = match tree.get(id) {
            Some(n) => n,
            None => return false,
        };

        // Text fragments never establish stacking contexts
        if node.kind == FragmentKind::Text {
            return false;
        }

        if node.parent.is_none() {
            // Root element always establishes the root stacking context
            return true;
        }

        if let Some(ref style) = node.style {
            // Opacity < 1.0 creates a stacking context
            if style.opacity < 1.0 {
                return true;
            }
            // Positioned elements (relative, absolute, fixed) create stacking contexts / positioned layers
            if style.position != Position::Static {
                return true;
            }
        }

        false
    }
}
