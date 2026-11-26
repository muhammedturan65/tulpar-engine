//! Core Layout Engine: converts DOM Tree and Computed Styles into an immutable Fragment Tree.

use crate::box_model::Dimensions;
use crate::context::ContainingBlock;
use crate::flex::FlexFormattingContext;
use crate::fragment::{FragmentId, FragmentKind, FragmentTree};
use crate::grid::GridFormattingContext;
use crate::table::TableFormattingContext;
use crate::text::FontMetrics;
use std::collections::HashMap;
use tulpar_core::{NodeId, Point, Rect, Size};
use tulpar_dom::{DocumentTree, NodeData};
use tulpar_style::{BoxSizing, ComputedStyle, Display, Length, Position};

pub struct LayoutEngine;

impl LayoutEngine {
    /// Builds the layout fragment tree for the entire document given a viewport size.
    pub fn layout_document(
        tree: &DocumentTree,
        styles: &HashMap<NodeId, ComputedStyle>,
        viewport: Size<f32>,
    ) -> FragmentTree {
        let mut fragment_tree = FragmentTree::new();
        let containing_block = ContainingBlock::viewport(viewport);
        let doc_id = tree.document_id();

        // Find the root element (usually <html>)
        let root_children = tree.children(doc_id);
        let root_element = root_children.into_iter().find(|child_id| {
            tree.get(*child_id)
                .map(|n| n.data.is_element())
                .unwrap_or(false)
        });

        if let Some(root_node_id) = root_element {
            if let Some(root_frag_id) = Self::layout_element(
                root_node_id,
                tree,
                styles,
                &containing_block,
                &mut fragment_tree,
                Point::new(0.0, 0.0),
            ) {
                fragment_tree.set_root(root_frag_id);
            }
        }

        fragment_tree
    }

    /// Lays out a single DOM element and its sub-tree.
    pub(crate) fn layout_element(
        node_id: NodeId,
        tree: &DocumentTree,
        styles: &HashMap<NodeId, ComputedStyle>,
        cb: &ContainingBlock,
        fragment_tree: &mut FragmentTree,
        origin: Point<f32>,
    ) -> Option<FragmentId> {
        Self::layout_element_with_cb(node_id, tree, styles, cb, fragment_tree, origin, None)
    }

    /// Lays out a single DOM element with optional explicit target sizes (e.g. from flex or grid tracks).
    pub(crate) fn layout_element_with_cb(
        node_id: NodeId,
        tree: &DocumentTree,
        styles: &HashMap<NodeId, ComputedStyle>,
        cb: &ContainingBlock,
        fragment_tree: &mut FragmentTree,
        origin: Point<f32>,
        explicit_size: Option<Size<f32>>,
    ) -> Option<FragmentId> {
        let node = tree.get(node_id)?;
        let elem = node.data.as_element()?;
        let style = styles
            .get(&node_id)
            .cloned()
            .unwrap_or_else(|| ComputedStyle::default_for_tag(&elem.tag_name));

        // display: none generates no fragments
        if style.display == Display::None {
            return None;
        }

        let font_size = style.font_size;
        let root_font_size = 16.0;

        // Resolve box model edges
        let padding = cb.resolve_edges(&style.padding, font_size, root_font_size);
        let border = cb.resolve_edges(&style.border, font_size, root_font_size);
        let margin = cb.resolve_edges(&style.margin, font_size, root_font_size);

        // Determine content width
        let mut content_width = if let Some(sz) = explicit_size {
            sz.width
        } else {
            match style.width {
                Length::Px(px) => {
                    if style.box_sizing == BoxSizing::BorderBox {
                        (px - padding.horizontal_sum() - border.horizontal_sum()).max(0.0)
                    } else {
                        px.max(0.0)
                    }
                }
                Length::Percent(p) => {
                    let total_w = cb.available_width * (p / 100.0);
                    if style.box_sizing == BoxSizing::BorderBox {
                        (total_w - padding.horizontal_sum() - border.horizontal_sum()).max(0.0)
                    } else {
                        total_w.max(0.0)
                    }
                }
                Length::CalcMixed { percent, px } => {
                    let total_w = cb.available_width * (percent / 100.0) + px;
                    if style.box_sizing == BoxSizing::BorderBox {
                        (total_w - padding.horizontal_sum() - border.horizontal_sum()).max(0.0)
                    } else {
                        total_w.max(0.0)
                    }
                }
                Length::Em(em) => em * font_size,
                Length::Rem(rem) => rem * root_font_size,
                Length::Auto => {
                    if matches!(
                        style.display,
                        Display::Block | Display::Flex | Display::Grid | Display::Table
                    ) {
                        (cb.available_width
                            - margin.horizontal_sum()
                            - padding.horizontal_sum()
                            - border.horizontal_sum())
                        .max(0.0)
                    } else {
                        // Inline shrink-to-fit initially
                        0.0
                    }
                }
                Length::MinContent | Length::MaxContent | Length::FitContent => 0.0,
            }
        };

        // Clamp width by min-width and max-width
        if let Length::Px(min_w) = style.min_width {
            content_width = content_width.max(min_w);
        }
        if let Length::Px(max_w) = style.max_width {
            content_width = content_width.min(max_w);
        }

        // Compute starting position of content
        let content_x = origin.x + margin.left + border.left + padding.left;
        let content_y = origin.y + margin.top + border.top + padding.top;

        // If parent or explicit size has definite height, propagate it
        let parent_definite_height = if let Some(sz) = explicit_size {
            if sz.height > 0.0 {
                Some(sz.height)
            } else {
                None
            }
        } else {
            match style.height {
                Length::Px(px) => {
                    if style.box_sizing == BoxSizing::BorderBox {
                        Some((px - padding.vertical_sum() - border.vertical_sum()).max(0.0))
                    } else {
                        Some(px.max(0.0))
                    }
                }
                Length::Percent(p) => cb.available_height.map(|h| {
                    let total_h = h * (p / 100.0);
                    if style.box_sizing == BoxSizing::BorderBox {
                        (total_h - padding.vertical_sum() - border.vertical_sum()).max(0.0)
                    } else {
                        total_h.max(0.0)
                    }
                }),
                Length::CalcMixed { percent, px } => cb.available_height.map(|h| {
                    let total_h = h * (percent / 100.0) + px;
                    if style.box_sizing == BoxSizing::BorderBox {
                        (total_h - padding.vertical_sum() - border.vertical_sum()).max(0.0)
                    } else {
                        total_h.max(0.0)
                    }
                }),
                _ => None,
            }
        };

        let inner_cb = ContainingBlock {
            bounds: Rect::new(
                Point::new(content_x, content_y),
                Size::new(content_width, parent_definite_height.unwrap_or(0.0)),
            ),
            available_width: content_width,
            available_height: parent_definite_height,
        };

        let mut child_fragments = Vec::new();
        let mut cursor_y = 0.0;
        let mut max_inline_width: f32 = 0.0;
        let mut modern_layout_size: Option<Size<f32>> = None;

        if style.display == Display::Flex {
            // Flex Formatting Context (FFC)
            let (frags, sz) = FlexFormattingContext::layout_flex_container(
                node_id,
                tree,
                styles,
                &style,
                &inner_cb,
                fragment_tree,
                Point::new(content_x, content_y),
                content_width,
                parent_definite_height,
            );
            child_fragments = frags;
            modern_layout_size = Some(sz);
        } else if style.display == Display::Grid {
            // Grid Formatting Context (GFC)
            let (frags, sz) = GridFormattingContext::layout_grid_container(
                node_id,
                tree,
                styles,
                &style,
                &inner_cb,
                fragment_tree,
                Point::new(content_x, content_y),
                content_width,
                parent_definite_height,
            );
            child_fragments = frags;
            modern_layout_size = Some(sz);
        } else if style.display == Display::Table {
            // Table Formatting Context (TFC)
            let (frags, sz) = TableFormattingContext::layout_table_container(
                node_id,
                tree,
                styles,
                &style,
                &inner_cb,
                fragment_tree,
                Point::new(content_x, content_y),
                content_width,
                parent_definite_height,
            );
            child_fragments = frags;
            modern_layout_size = Some(sz);
        } else {
            // Determine if this element's children are block or inline
            let children = tree.children(node_id);
            let has_block_child = children.iter().any(|&cid| {
                if let Some(cnode) = tree.get(cid) {
                    if let Some(celem) = cnode.data.as_element() {
                        let cstyle = styles
                            .get(&cid)
                            .cloned()
                            .unwrap_or_else(|| ComputedStyle::default_for_tag(&celem.tag_name));
                        return matches!(
                            cstyle.display,
                            Display::Block | Display::Flex | Display::Grid | Display::Table
                        );
                    }
                }
                false
            });

            let mut prev_margin_bottom: f32 = 0.0;

            if has_block_child {
                // Block Formatting Context (BFC)
                for child_id in children {
                    let child_node = match tree.get(child_id) {
                        Some(n) => n,
                        None => continue,
                    };

                    if let Some(child_elem) = child_node.data.as_element() {
                        let child_style = styles.get(&child_id).cloned().unwrap_or_else(|| {
                            ComputedStyle::default_for_tag(&child_elem.tag_name)
                        });

                        if child_style.display == Display::None {
                            continue;
                        }

                        // Handle positioning
                        let is_out_of_flow =
                            matches!(child_style.position, Position::Absolute | Position::Fixed);

                        let child_margin_top = inner_cb
                            .resolve_vertical(&child_style.margin.top, font_size, root_font_size)
                            .unwrap_or(0.0);
                        let child_margin_bottom = inner_cb
                            .resolve_vertical(&child_style.margin.bottom, font_size, root_font_size)
                            .unwrap_or(0.0);

                        // Vertical margin collapse between adjacent in-flow sibling blocks
                        let collapsed_margin = if is_out_of_flow {
                            0.0
                        } else {
                            prev_margin_bottom.max(child_margin_top)
                        };

                        let child_origin = if is_out_of_flow {
                            // Positioned relative to containing block
                            let left = inner_cb.resolve_horizontal(
                                &child_style.left,
                                font_size,
                                root_font_size,
                            );
                            let top = inner_cb
                                .resolve_vertical(&child_style.top, font_size, root_font_size)
                                .unwrap_or(0.0);
                            Point::new(content_x + left, content_y + top)
                        } else {
                            Point::new(
                                content_x,
                                content_y + cursor_y + (collapsed_margin - child_margin_top),
                            )
                        };

                        if let Some(child_frag_id) = Self::layout_element(
                            child_id,
                            tree,
                            styles,
                            &inner_cb,
                            fragment_tree,
                            child_origin,
                        ) {
                            child_fragments.push(child_frag_id);

                            if !is_out_of_flow {
                                if let Some(cfr) = fragment_tree.get(child_frag_id) {
                                    cursor_y += collapsed_margin + cfr.bounds.size.height;
                                    prev_margin_bottom = child_margin_bottom;
                                }
                            }
                        }
                    }
                }
            } else {
                // Inline Formatting Context (IFC)
                let metrics = FontMetrics::from_font_size(font_size);
                let mut line_x = 0.0;
                let mut line_height = metrics.line_height;

                for child_id in children {
                    let child_node = match tree.get(child_id) {
                        Some(n) => n,
                        None => continue,
                    };

                    match &child_node.data {
                        NodeData::Text(txt) => {
                            let available_for_line = if content_width > 0.0 {
                                (content_width - line_x).max(0.0)
                            } else {
                                f32::INFINITY
                            };

                            let lines = metrics.break_lines(txt, available_for_line);
                            for (line_idx, text_line) in lines.into_iter().enumerate() {
                                if line_idx > 0 {
                                    cursor_y += line_height;
                                    line_x = 0.0;
                                }

                                let text_frag_id = fragment_tree.alloc(
                                    Some(child_id),
                                    FragmentKind::Text,
                                    Rect::new(
                                        Point::new(content_x + line_x, content_y + cursor_y),
                                        Size::new(text_line.width, metrics.line_height),
                                    ),
                                    Rect::new(
                                        Point::new(content_x + line_x, content_y + cursor_y),
                                        Size::new(text_line.width, metrics.line_height),
                                    ),
                                    Some(text_line.text),
                                    None,
                                    None,
                                    Some(style.clone()),
                                );
                                child_fragments.push(text_frag_id);

                                line_x += text_line.width;
                                max_inline_width = max_inline_width.max(line_x);
                            }
                        }
                        NodeData::Element(celem) => {
                            let child_style = styles
                                .get(&child_id)
                                .cloned()
                                .unwrap_or_else(|| ComputedStyle::default_for_tag(&celem.tag_name));

                            if child_style.display == Display::None {
                                continue;
                            }

                            if let Some(child_frag_id) = Self::layout_element(
                                child_id,
                                tree,
                                styles,
                                &inner_cb,
                                fragment_tree,
                                Point::new(content_x + line_x, content_y + cursor_y),
                            ) {
                                child_fragments.push(child_frag_id);
                                if let Some(cfr) = fragment_tree.get(child_frag_id) {
                                    line_x += cfr.bounds.size.width;
                                    line_height = line_height.max(cfr.bounds.size.height);
                                    max_inline_width = max_inline_width.max(line_x);
                                }
                            }
                        }
                        _ => {}
                    }
                }

                if line_x > 0.0 || !child_fragments.is_empty() {
                    cursor_y += line_height;
                }
            }
        }

        // Apply modern layout computed size if present
        if let Some(sz) = modern_layout_size {
            content_width = sz.width;
            cursor_y = sz.height;
        }

        // If auto-width and inline, shrink to fit content
        if style.display == Display::Inline && matches!(style.width, Length::Auto) {
            content_width = max_inline_width;
        }

        // Determine content height
        let mut content_height = match style.height {
            Length::Px(px) => {
                if style.box_sizing == BoxSizing::BorderBox {
                    (px - padding.vertical_sum() - border.vertical_sum()).max(0.0)
                } else {
                    px.max(0.0)
                }
            }
            Length::Percent(p) => {
                let parent_h = cb.available_height.unwrap_or(0.0);
                let total_h = parent_h * (p / 100.0);
                if style.box_sizing == BoxSizing::BorderBox {
                    (total_h - padding.vertical_sum() - border.vertical_sum()).max(0.0)
                } else {
                    total_h.max(0.0)
                }
            }
            Length::CalcMixed { percent, px } => {
                let parent_h = cb.available_height.unwrap_or(0.0);
                let total_h = parent_h * (percent / 100.0) + px;
                if style.box_sizing == BoxSizing::BorderBox {
                    (total_h - padding.vertical_sum() - border.vertical_sum()).max(0.0)
                } else {
                    total_h.max(0.0)
                }
            }
            Length::Em(em) => em * font_size,
            Length::Rem(rem) => rem * root_font_size,
            Length::Auto | Length::MinContent | Length::MaxContent | Length::FitContent => cursor_y,
        };

        // Clamp height
        if let Length::Px(min_h) = style.min_height {
            content_height = content_height.max(min_h);
        }
        if let Length::Px(max_h) = style.max_height {
            content_height = content_height.min(max_h);
        }

        let mut dims = Dimensions::new(Rect::new(
            Point::new(content_x, content_y),
            Size::new(content_width, content_height),
        ));
        dims.padding = padding;
        dims.border = border;
        dims.margin = margin;

        let mut border_box = dims.border_box();

        // Relative or Sticky positioning: offset bounds without moving normal flow
        if style.position == Position::Relative || style.position == Position::Sticky {
            let left_offset = cb.resolve_horizontal(&style.left, font_size, root_font_size);
            let top_offset = cb
                .resolve_vertical(&style.top, font_size, root_font_size)
                .unwrap_or(0.0);
            border_box.origin.x += left_offset;
            border_box.origin.y += top_offset;
            dims.content.origin.x += left_offset;
            dims.content.origin.y += top_offset;
        }

        let kind = match style.display {
            Display::Flex => FragmentKind::Flex,
            Display::Grid => FragmentKind::Grid,
            Display::Block | Display::Table | Display::TableRow | Display::TableCell => {
                FragmentKind::Block
            }
            Display::Inline => FragmentKind::Inline,
            _ => FragmentKind::Block,
        };

        let id_attr = elem.get_attribute("id").map(|s| s.to_string());
        let frag_id = fragment_tree.alloc(
            Some(node_id),
            kind,
            border_box,
            dims.content,
            None,
            Some(elem.tag_name.clone()),
            id_attr,
            Some(style),
        );

        for child_frag in child_fragments {
            fragment_tree.append_child(frag_id, child_frag);
        }

        Some(frag_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tulpar_css::{CssParser, OriginKind};
    use tulpar_dom::Namespace;
    use tulpar_style::StyleResolver;

    #[test]
    fn test_simple_block_layout() {
        let mut tree = DocumentTree::new();
        let doc_id = tree.document_id();
        let html = tree.create_element("html", Namespace::Html);
        let body = tree.create_element("body", Namespace::Html);
        let div = tree.create_element("div", Namespace::Html);
        tree.append_child(doc_id, html).unwrap();
        tree.append_child(html, body).unwrap();
        tree.append_child(body, div).unwrap();

        let css =
            "body { margin: 0; } div { width: 400px; height: 100px; margin: 10px; padding: 5px; }";
        let sheet = CssParser::parse_stylesheet(css, OriginKind::Author);
        let styles = StyleResolver::resolve_document(&tree, &[sheet]);

        let viewport = Size::new(800.0, 600.0);
        let fragment_tree = LayoutEngine::layout_document(&tree, &styles, viewport);

        assert!(!fragment_tree.is_empty());
        let root = fragment_tree.root().expect("Root fragment must exist");
        let html_frag = fragment_tree.get(root).unwrap();
        assert_eq!(html_frag.tag_name.as_deref(), Some("html"));
    }
}
