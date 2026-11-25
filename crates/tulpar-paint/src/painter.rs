//! Paint Engine: builds retained display list from layout fragment tree and stacking contexts.

use crate::display_list::{DisplayItem, DisplayList};
use crate::stacking::StackingContext;
use tulpar_layout::{EdgeDimensions, FragmentId, FragmentKind, FragmentTree};
use tulpar_style::{Color, Overflow};

pub struct PaintEngine;

impl PaintEngine {
    /// Builds an ordered retained DisplayList from the FragmentTree.
    pub fn build_display_list(tree: &FragmentTree) -> DisplayList {
        let mut list = DisplayList::new();
        let root_id = match tree.root() {
            Some(id) => id,
            None => return list,
        };

        // 1. Build stacking context hierarchy
        let mut root_sc = StackingContext::new(root_id, 0, 1.0);
        Self::collect_stacking_tree(tree, root_id, &mut root_sc, true);
        root_sc.sort_children();

        // 2. Traverse stacking contexts and emit paint commands
        Self::paint_stacking_context(tree, &root_sc, &mut list);

        list
    }

    /// Recursively organizes fragments into stacking contexts and descendant buckets.
    fn collect_stacking_tree(
        tree: &FragmentTree,
        id: FragmentId,
        current_sc: &mut StackingContext,
        is_sc_root: bool,
    ) {
        let node = match tree.get(id) {
            Some(n) => n,
            None => return,
        };

        if !is_sc_root && StackingContext::establishes_stacking_context(tree, id) {
            let z_index = node.style.as_ref().and_then(|s| s.z_index).unwrap_or(0);
            let opacity = node.style.as_ref().map(|s| s.opacity).unwrap_or(1.0);
            let mut child_sc = StackingContext::new(id, z_index, opacity);

            // Collect descendants of this new stacking context
            for child_id in &node.children {
                Self::collect_stacking_tree(tree, *child_id, &mut child_sc, false);
            }

            if z_index < 0 {
                current_sc.negative_z_children.push(child_sc);
            } else if z_index > 0 {
                current_sc.positive_z_children.push(child_sc);
            } else {
                current_sc.zero_or_auto_positioned.push(child_sc);
            }
            return;
        }

        // Fragment belongs to current_sc
        if !is_sc_root {
            let is_inline = matches!(
                node.kind,
                FragmentKind::Inline | FragmentKind::Text | FragmentKind::Line
            );
            if is_inline {
                current_sc.inline_descendants.push(id);
            } else {
                current_sc.block_descendants.push(id);
            }
        }

        for child_id in &node.children {
            Self::collect_stacking_tree(tree, *child_id, current_sc, false);
        }
    }

    /// Paints a stacking context according to CSS 2.1 Appendix E order.
    fn paint_stacking_context(tree: &FragmentTree, sc: &StackingContext, list: &mut DisplayList) {
        let node = match tree.get(sc.fragment_id) {
            Some(n) => n,
            None => return,
        };

        let pushed_opacity = if sc.opacity < 1.0 {
            list.push(DisplayItem::PushOpacity {
                opacity: sc.opacity,
            });
            true
        } else {
            false
        };

        // 1. Paint background and borders of the element forming the stacking context
        // (Text fragments do not have independent background/border)
        if node.kind != FragmentKind::Text {
            Self::paint_fragment_background_and_border(node, list);
        }

        // 2. Taşan alt öğeler için clip uygula (kendi border ve arkaplanının ardından)
        let pushed_clip = if let Some(ref style) = node.style {
            if style.overflow == Overflow::Hidden {
                list.push(DisplayItem::PushClip {
                    rect: node.content_bounds,
                });
                true
            } else {
                false
            }
        } else {
            false
        };

        // 2. Paint child stacking contexts with negative z-index
        for child_sc in &sc.negative_z_children {
            Self::paint_stacking_context(tree, child_sc, list);
        }

        // 3. Paint in-flow, non-positioned block descendants
        for &block_id in &sc.block_descendants {
            if let Some(b_node) = tree.get(block_id) {
                Self::paint_fragment_node(b_node, list);
            }
        }

        // 4. Paint in-flow, non-positioned inline descendants (text, inlines)
        for &inline_id in &sc.inline_descendants {
            if let Some(i_node) = tree.get(inline_id) {
                Self::paint_fragment_node(i_node, list);
            }
        }

        // 5. Paint zero or auto positioned descendants
        for child_sc in &sc.zero_or_auto_positioned {
            Self::paint_stacking_context(tree, child_sc, list);
        }

        // 6. Paint child stacking contexts with positive z-index
        for child_sc in &sc.positive_z_children {
            Self::paint_stacking_context(tree, child_sc, list);
        }

        if pushed_clip {
            list.push(DisplayItem::PopClip);
        }
        if pushed_opacity {
            list.push(DisplayItem::PopOpacity);
        }
    }

    /// Paints a single fragment node respecting its opacity, clipping, background, border, and text.
    fn paint_fragment_node(node: &tulpar_layout::FragmentNode, list: &mut DisplayList) {
        let pushed_opacity = if let Some(ref style) = node.style {
            if style.opacity < 1.0 {
                list.push(DisplayItem::PushOpacity {
                    opacity: style.opacity,
                });
                true
            } else {
                false
            }
        } else {
            false
        };

        // 1. Background fill and border stroke (skip for text fragments)
        if node.kind != FragmentKind::Text {
            Self::paint_fragment_background_and_border(node, list);
        }

        // 2. Taşan alt öğeler için clip uygula (kendi border ve arkaplanının ardından)
        let pushed_clip = if let Some(ref style) = node.style {
            if style.overflow == Overflow::Hidden {
                list.push(DisplayItem::PushClip {
                    rect: node.content_bounds,
                });
                true
            } else {
                false
            }
        } else {
            false
        };

        // 3. Text rendering if this is a Text fragment
        if node.kind == FragmentKind::Text {
            if let Some(ref txt) = node.text {
                let color = node.style.as_ref().map(|s| s.color).unwrap_or(Color::BLACK);
                let font_size = node.style.as_ref().map(|s| s.font_size).unwrap_or(16.0);
                list.push(DisplayItem::DrawText {
                    rect: node.bounds,
                    text: txt.clone(),
                    font_size,
                    color,
                });
            }
        }

        if pushed_clip {
            list.push(DisplayItem::PopClip);
        }
        if pushed_opacity {
            list.push(DisplayItem::PopOpacity);
        }
    }

    /// Emits background fill and border strokes for a fragment node.
    fn paint_fragment_background_and_border(
        node: &tulpar_layout::FragmentNode,
        list: &mut DisplayList,
    ) {
        if let Some(ref style) = node.style {
            // Background fill
            if style.background_color != Color::TRANSPARENT && style.background_color.a > 0 {
                list.push(DisplayItem::FillRect {
                    rect: node.bounds,
                    color: style.background_color,
                });
            }

            // Border stroke
            let has_border = style.border.top != tulpar_style::Length::Auto
                || style.border.right != tulpar_style::Length::Auto
                || style.border.bottom != tulpar_style::Length::Auto
                || style.border.left != tulpar_style::Length::Auto;

            if has_border {
                let bt = match style.border.top {
                    tulpar_style::Length::Px(px) => px,
                    _ => 0.0,
                };
                let br = match style.border.right {
                    tulpar_style::Length::Px(px) => px,
                    _ => 0.0,
                };
                let bb = match style.border.bottom {
                    tulpar_style::Length::Px(px) => px,
                    _ => 0.0,
                };
                let bl = match style.border.left {
                    tulpar_style::Length::Px(px) => px,
                    _ => 0.0,
                };

                if bt > 0.0 || br > 0.0 || bb > 0.0 || bl > 0.0 {
                    list.push(DisplayItem::DrawBorder {
                        rect: node.bounds,
                        widths: EdgeDimensions::new(bt, br, bb, bl),
                        color: style.color, // CSS border-color defaults to element color
                    });
                }
            }
        }
    }
}
