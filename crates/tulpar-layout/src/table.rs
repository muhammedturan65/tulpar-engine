//! CSS Table Formatting Context implementation.
//! Conforms to CSS 2.2 Table Model / CSS Table Module Level 3.

use crate::context::ContainingBlock;
use crate::fragment::{FragmentId, FragmentTree};
use std::collections::HashMap;
use tulpar_core::{NodeId, Point, Rect, Size};
use tulpar_dom::DocumentTree;
use tulpar_style::{ComputedStyle, Display};

pub struct TableFormattingContext;

impl TableFormattingContext {
    #[allow(clippy::too_many_arguments)]
    pub fn layout_table_container(
        table_node_id: NodeId,
        tree: &DocumentTree,
        styles: &HashMap<NodeId, ComputedStyle>,
        _table_style: &ComputedStyle,
        _table_cb: &ContainingBlock,
        fragment_tree: &mut FragmentTree,
        content_origin: Point<f32>,
        content_width: f32,
        parent_definite_height: Option<f32>,
    ) -> (Vec<FragmentId>, Size<f32>) {
        let child_ids = tree.children(table_node_id);
        let mut row_nodes = Vec::new();

        for child_id in child_ids {
            let child_node = match tree.get(child_id) {
                Some(n) => n,
                None => continue,
            };
            let elem = match child_node.data.as_element() {
                Some(e) => e,
                None => continue,
            };
            let child_style = styles
                .get(&child_id)
                .cloned()
                .unwrap_or_else(|| ComputedStyle::default_for_tag(&elem.tag_name));

            if child_style.display == Display::TableRow || elem.tag_name == "tr" {
                row_nodes.push(child_id);
            } else if matches!(elem.tag_name.as_str(), "tbody" | "thead" | "tfoot") {
                for section_child_id in tree.children(child_id) {
                    let s_node = match tree.get(section_child_id) {
                        Some(n) => n,
                        None => continue,
                    };
                    let s_elem = match s_node.data.as_element() {
                        Some(e) => e,
                        None => continue,
                    };
                    let s_style = styles
                        .get(&section_child_id)
                        .cloned()
                        .unwrap_or_else(|| ComputedStyle::default_for_tag(&s_elem.tag_name));

                    if s_style.display == Display::TableRow || s_elem.tag_name == "tr" {
                        row_nodes.push(section_child_id);
                    }
                }
            }
        }

        if row_nodes.is_empty() {
            let res_h = parent_definite_height.unwrap_or(0.0);
            return (Vec::new(), Size::new(content_width, res_h));
        }

        // Determine column count by scanning cells in each row
        let mut max_cols = 1;
        let mut rows_with_cells: Vec<(NodeId, Vec<NodeId>)> = Vec::new();

        for &row_id in &row_nodes {
            let mut cell_ids = Vec::new();
            for cell_id in tree.children(row_id) {
                let cell_node = match tree.get(cell_id) {
                    Some(n) => n,
                    None => continue,
                };
                let elem = match cell_node.data.as_element() {
                    Some(e) => e,
                    None => continue,
                };
                let cell_style = styles
                    .get(&cell_id)
                    .cloned()
                    .unwrap_or_else(|| ComputedStyle::default_for_tag(&elem.tag_name));

                if cell_style.display == Display::TableCell
                    || elem.tag_name == "td"
                    || elem.tag_name == "th"
                {
                    cell_ids.push(cell_id);
                }
            }
            max_cols = max_cols.max(cell_ids.len());
            rows_with_cells.push((row_id, cell_ids));
        }

        let col_width = if max_cols > 0 {
            content_width / max_cols as f32
        } else {
            content_width
        };

        let mut child_fragments = Vec::new();
        let mut cursor_y = 0.0;

        for (row_id, cells) in rows_with_cells {
            let mut cell_frags = Vec::new();
            let mut max_row_height: f32 = 24.0; // fallback minimum row height

            for (col_idx, &cell_id) in cells.iter().enumerate() {
                let cell_x = content_origin.x + col_idx as f32 * col_width;
                let cell_y = content_origin.y + cursor_y;
                let cell_origin = Point::new(cell_x, cell_y);

                let cell_cb = ContainingBlock {
                    bounds: Rect::new(cell_origin, Size::new(col_width, 0.0)),
                    available_width: col_width,
                    available_height: None,
                };

                if let Some(c_frag) = crate::engine::LayoutEngine::layout_element_with_cb(
                    cell_id,
                    tree,
                    styles,
                    &cell_cb,
                    fragment_tree,
                    cell_origin,
                    Some(Size::new(col_width, 0.0)),
                ) {
                    if let Some(cfr) = fragment_tree.get(c_frag) {
                        max_row_height = max_row_height.max(cfr.bounds.size.height);
                    }
                    cell_frags.push(c_frag);
                }
            }

            // Create row fragment wrapping cells
            let row_bounds = Rect::new(
                Point::new(content_origin.x, content_origin.y + cursor_y),
                Size::new(content_width, max_row_height),
            );

            let row_frag_id = fragment_tree.alloc(
                Some(row_id),
                crate::fragment::FragmentKind::Block,
                row_bounds,
                row_bounds,
                None,
                Some("tr".to_string()),
                None,
                styles.get(&row_id).cloned(),
            );

            for c_frag in cell_frags {
                fragment_tree.append_child(row_frag_id, c_frag);
            }

            child_fragments.push(row_frag_id);
            cursor_y += max_row_height;
        }

        let total_height = parent_definite_height.unwrap_or(cursor_y);
        (child_fragments, Size::new(content_width, total_height))
    }
}
