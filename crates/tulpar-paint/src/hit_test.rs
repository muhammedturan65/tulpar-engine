//! Hit-Testing Engine for Tulpar Engine (M014).
//!
//! Complies with M014 & ADR-0008: Maps screen / pointer coordinates (x, y)
//! through transforms, scroll offsets, and clipping rectangles directly to the
//! topmost Fragment and underlying DOM NodeId.

use tulpar_core::{NodeId, Point, Rect};
use tulpar_layout::{FragmentId, FragmentTree};
use tulpar_style::Overflow;

/// Detailed outcome of a successful hit-test query.
#[derive(Debug, Clone, PartialEq)]
pub struct HitTestResult {
    /// Associated DOM NodeId, if one exists for the hit fragment.
    pub node_id: Option<NodeId>,
    /// Fragment ID in the layout FragmentTree.
    pub fragment_id: FragmentId,
    /// Absolute document bounds of the hit fragment.
    pub bounds: Rect<f32>,
    /// Relative point inside the hit fragment's coordinate space (local origin at 0, 0).
    pub local_point: Point<f32>,
    /// HTML tag name if available (e.g. "button", "div", "a").
    pub tag_name: Option<String>,
    /// HTML id attribute if present (e.g. "submit-btn").
    pub id_attr: Option<String>,
}

/// Hit-testing query parameters.
#[derive(Debug, Clone, Copy)]
pub struct HitTestOptions {
    /// Viewport scroll offset in document coordinates.
    pub scroll_offset: Point<f32>,
    /// Ignore anonymous layout boxes and return only DOM-associated fragments.
    pub require_dom_node: bool,
}

impl Default for HitTestOptions {
    fn default() -> Self {
        Self {
            scroll_offset: Point::new(0.0, 0.0),
            require_dom_node: true,
        }
    }
}

/// Hit-testing engine.
pub struct HitTester;

impl HitTester {
    /// Performs hit-testing on the fragment tree at the specified viewport coordinate (x, y).
    /// Traverses the tree in reverse paint order (top-most z-index / last drawn children first).
    pub fn hit_test(
        tree: &FragmentTree,
        viewport_point: Point<f32>,
        options: &HitTestOptions,
    ) -> Option<HitTestResult> {
        let root_id = tree.root()?;
        // Convert viewport point to document coordinates by applying scroll offset
        let doc_point = Point::new(
            viewport_point.x + options.scroll_offset.x,
            viewport_point.y + options.scroll_offset.y,
        );

        Self::hit_test_recursive(tree, root_id, doc_point, None, options)
    }

    fn hit_test_recursive(
        tree: &FragmentTree,
        current_id: FragmentId,
        doc_point: Point<f32>,
        active_clip: Option<Rect<f32>>,
        options: &HitTestOptions,
    ) -> Option<HitTestResult> {
        let node = tree.get(current_id)?;

        // If an active clip rect is present, verify point is inside the clip
        if let Some(clip) = active_clip {
            if !clip.contains(doc_point) {
                return None;
            }
        }

        // Determine updated clip for children if this node has overflow: hidden
        let mut child_clip = active_clip;
        if let Some(style) = &node.style {
            if matches!(
                style.overflow,
                Overflow::Hidden | Overflow::Scroll | Overflow::Auto
            ) {
                child_clip = match active_clip {
                    Some(parent_clip) => crate::damage::intersect_rect(&parent_clip, &node.bounds),
                    None => Some(node.bounds),
                };
            }
        }

        // Search children in reverse order (topmost child painted last)
        for child_id in node.children.iter().rev() {
            if let Some(hit) =
                Self::hit_test_recursive(tree, *child_id, doc_point, child_clip, options)
            {
                return Some(hit);
            }
        }

        // If no child was hit, test this fragment itself
        if node.bounds.contains(doc_point) {
            if options.require_dom_node && node.node_id.is_none() {
                return None;
            }

            let local_point = Point::new(
                doc_point.x - node.bounds.origin.x,
                doc_point.y - node.bounds.origin.y,
            );

            return Some(HitTestResult {
                node_id: node.node_id,
                fragment_id: current_id,
                bounds: node.bounds,
                local_point,
                tag_name: node.tag_name.clone(),
                id_attr: node.id_attr.clone(),
            });
        }

        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tulpar_core::Size;
    use tulpar_layout::LayoutEngine;

    #[test]
    fn test_hit_test_basic_button() {
        let mut tree = tulpar_dom::DocumentTree::new();
        let doc_id = tree.document_id();
        let html = tree.create_element("html", tulpar_dom::Namespace::Html);
        let body = tree.create_element("body", tulpar_dom::Namespace::Html);
        let btn = tree.create_element("button", tulpar_dom::Namespace::Html);
        if let Some(node) = tree.get_mut(btn) {
            if let tulpar_dom::NodeData::Element(ref mut elem) = node.data {
                elem.set_attribute("id", "submit-button");
            }
        }

        tree.append_child(doc_id, html).unwrap();
        tree.append_child(html, body).unwrap();
        tree.append_child(body, btn).unwrap();

        let css = "body { margin: 0; } button { width: 120px; height: 40px; margin: 10px; }";
        let sheet = tulpar_css::CssParser::parse_stylesheet(css, tulpar_css::OriginKind::Author);
        let styles = tulpar_style::StyleResolver::resolve_document(&tree, &[sheet]);
        let fragment_tree = LayoutEngine::layout_document(&tree, &styles, Size::new(800.0, 600.0));

        // Click inside the button (e.g. at x=20, y=20)
        let options = HitTestOptions::default();
        let result = HitTester::hit_test(&fragment_tree, Point::new(20.0, 20.0), &options);

        assert!(result.is_some(), "Must hit button at (20, 20)");
        let hit = result.unwrap();
        assert_eq!(hit.node_id, Some(btn));
        assert_eq!(hit.tag_name.as_deref(), Some("button"));
        assert_eq!(hit.id_attr.as_deref(), Some("submit-button"));
        assert_eq!(hit.local_point.x, 10.0); // 20.0 - 10.0 margin
        assert_eq!(hit.local_point.y, 10.0); // 20.0 - 10.0 margin
    }

    #[test]
    fn test_hit_test_miss_outside_elements() {
        let mut tree = tulpar_dom::DocumentTree::new();
        let doc_id = tree.document_id();
        let html = tree.create_element("html", tulpar_dom::Namespace::Html);
        let body = tree.create_element("body", tulpar_dom::Namespace::Html);
        let div = tree.create_element("div", tulpar_dom::Namespace::Html);

        tree.append_child(doc_id, html).unwrap();
        tree.append_child(html, body).unwrap();
        tree.append_child(body, div).unwrap();

        let css = "body { margin: 0; } div { width: 100px; height: 100px; }";
        let sheet = tulpar_css::CssParser::parse_stylesheet(css, tulpar_css::OriginKind::Author);
        let styles = tulpar_style::StyleResolver::resolve_document(&tree, &[sheet]);
        let fragment_tree = LayoutEngine::layout_document(&tree, &styles, Size::new(800.0, 600.0));

        // Click outside the 100x100 area (e.g. at x=500, y=500)
        let options = HitTestOptions::default();
        let result = HitTester::hit_test(&fragment_tree, Point::new(500.0, 500.0), &options);

        // Should either be None or body/html depending on require_dom_node
        if let Some(hit) = result {
            assert_ne!(hit.node_id, Some(div));
        }
    }
}
