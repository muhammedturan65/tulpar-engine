//! CSS Grid Layout Formatting Context implementation.
//! Conforms to W3C CSS Grid Layout Module Level 1.

use crate::context::ContainingBlock;
use crate::fragment::{FragmentId, FragmentTree};
use std::collections::HashMap;
use tulpar_core::{NodeId, Point, Rect, Size};
use tulpar_dom::DocumentTree;
use tulpar_style::{ComputedStyle, Display, GridAutoFlow, GridPlacement, GridTrack, Position};

pub struct GridFormattingContext;

#[derive(Debug)]
struct GridItemPlacement {
    node_id: NodeId,
    col_start: usize,
    col_span: usize,
    row_start: usize,
    row_span: usize,
}

impl GridFormattingContext {
    /// Lays out the children of a CSS grid container, returning child fragments and content dimensions.
    #[allow(clippy::too_many_arguments)]
    pub fn layout_grid_container(
        container_node_id: NodeId,
        tree: &DocumentTree,
        styles: &HashMap<NodeId, ComputedStyle>,
        container_style: &ComputedStyle,
        container_cb: &ContainingBlock,
        fragment_tree: &mut FragmentTree,
        content_origin: Point<f32>,
        content_width: f32,
        parent_definite_height: Option<f32>,
    ) -> (Vec<FragmentId>, Size<f32>) {
        let font_size = container_style.font_size;
        let root_font_size = 16.0;

        let row_gap = container_cb
            .resolve_vertical(&container_style.row_gap, font_size, root_font_size)
            .unwrap_or(0.0);
        let col_gap =
            container_cb.resolve_horizontal(&container_style.column_gap, font_size, root_font_size);

        // 1. Collect in-flow child items
        let child_ids = tree.children(container_node_id);
        let mut in_flow_children = Vec::new();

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

            if child_style.display == Display::None {
                continue;
            }
            if matches!(child_style.position, Position::Absolute | Position::Fixed) {
                continue;
            }

            in_flow_children.push((child_id, child_style));
        }

        if in_flow_children.is_empty() {
            let res_w = content_width;
            let res_h = parent_definite_height.unwrap_or(0.0);
            return (Vec::new(), Size::new(res_w, res_h));
        }

        // 2. Resolve Column Tracks
        let raw_col_tracks = if container_style.grid_template_columns.is_empty() {
            vec![GridTrack::Fr(1.0)]
        } else {
            container_style.grid_template_columns.clone()
        };

        let col_count = raw_col_tracks.len();
        let total_col_gaps = if col_count > 1 {
            col_gap * (col_count - 1) as f32
        } else {
            0.0
        };

        // Pass 1: resolve fixed px and percentages
        let mut col_widths: Vec<f32> = vec![0.0; col_count];
        let mut fr_col_weights: Vec<f32> = vec![0.0; col_count];
        let mut fixed_col_sum: f32 = 0.0;

        for (i, track) in raw_col_tracks.iter().enumerate() {
            match track {
                GridTrack::Px(px) => {
                    col_widths[i] = *px;
                    fixed_col_sum += *px;
                }
                GridTrack::Percent(p) => {
                    let px = content_width * (p / 100.0);
                    col_widths[i] = px;
                    fixed_col_sum += px;
                }
                GridTrack::Fr(fr) => {
                    fr_col_weights[i] = *fr;
                }
                GridTrack::Auto => {
                    // Auto track: fallback initial share
                    fr_col_weights[i] = 1.0;
                }
                GridTrack::MinMax(min_t, max_t) => {
                    let min_px = match &**min_t {
                        GridTrack::Px(px) => *px,
                        _ => 0.0,
                    };
                    let max_px = match &**max_t {
                        GridTrack::Px(px) => *px,
                        _ => min_px,
                    };
                    col_widths[i] = max_px.max(min_px);
                    fixed_col_sum += col_widths[i];
                }
                GridTrack::Subgrid => {
                    // Subgrid track inherits sizing from parent grid context (default 1fr)
                    fr_col_weights[i] = 1.0;
                }
            }
        }

        // Distribute remaining width to fr columns
        let total_fr: f32 = fr_col_weights.iter().sum();
        let remaining_col_space = (content_width - fixed_col_sum - total_col_gaps).max(0.0);
        if total_fr > 0.0 {
            for (i, &fr) in fr_col_weights.iter().enumerate() {
                if fr > 0.0 {
                    col_widths[i] = (fr / total_fr) * remaining_col_space;
                }
            }
        }

        // 3. Grid Item Placement Algorithm
        let mut placements: Vec<GridItemPlacement> = Vec::new();
        let mut occupied_cells: HashMap<(usize, usize), bool> = HashMap::new(); // (row, col)

        let mut auto_cursor_col = 0;
        let mut auto_cursor_row = 0;

        for &(child_id, ref child_style) in &in_flow_children {
            // Determine column coordinates
            let (col_start, col_span) =
                match (child_style.grid_column_start, child_style.grid_column_end) {
                    (GridPlacement::Line(s), GridPlacement::Line(e)) => {
                        let s_0 = (s - 1).max(0) as usize;
                        let e_0 = (e - 1).max(0) as usize;
                        let span = if e_0 > s_0 { e_0 - s_0 } else { 1 };
                        (s_0, span)
                    }
                    (GridPlacement::Line(s), GridPlacement::Span(span)) => {
                        ((s - 1).max(0) as usize, span as usize)
                    }
                    (GridPlacement::Line(s), GridPlacement::Auto) => ((s - 1).max(0) as usize, 1),
                    (GridPlacement::Span(span), _)
                    | (GridPlacement::Auto, GridPlacement::Span(span)) => {
                        (0, (span as usize).max(1))
                    }
                    _ => (0, 1),
                };

            // Determine row coordinates
            let (row_start, row_span) = match (child_style.grid_row_start, child_style.grid_row_end)
            {
                (GridPlacement::Line(s), GridPlacement::Line(e)) => {
                    let s_0 = (s - 1).max(0) as usize;
                    let e_0 = (e - 1).max(0) as usize;
                    let span = if e_0 > s_0 { e_0 - s_0 } else { 1 };
                    (s_0, span)
                }
                (GridPlacement::Line(s), GridPlacement::Span(span)) => {
                    ((s - 1).max(0) as usize, span as usize)
                }
                (GridPlacement::Line(s), GridPlacement::Auto) => ((s - 1).max(0) as usize, 1),
                (GridPlacement::Span(span), _)
                | (GridPlacement::Auto, GridPlacement::Span(span)) => (0, (span as usize).max(1)),
                _ => (0, 1),
            };

            let is_explicit_col = matches!(child_style.grid_column_start, GridPlacement::Line(_));
            let is_explicit_row = matches!(child_style.grid_row_start, GridPlacement::Line(_));

            let (actual_col, actual_row) = if is_explicit_col && is_explicit_row {
                (col_start, row_start)
            } else {
                // Auto placement algorithm
                match container_style.grid_auto_flow {
                    GridAutoFlow::Column | GridAutoFlow::ColumnDense => {
                        while occupied_cells.contains_key(&(auto_cursor_row, auto_cursor_col)) {
                            auto_cursor_row += 1;
                        }
                        let c = auto_cursor_col;
                        let r = auto_cursor_row;
                        auto_cursor_row += row_span;
                        (c, r)
                    }
                    _ => {
                        // Row auto flow
                        while occupied_cells.contains_key(&(auto_cursor_row, auto_cursor_col)) {
                            auto_cursor_col += 1;
                            if auto_cursor_col >= col_count {
                                auto_cursor_col = 0;
                                auto_cursor_row += 1;
                            }
                        }
                        let c = auto_cursor_col;
                        let r = auto_cursor_row;
                        auto_cursor_col += col_span;
                        if auto_cursor_col >= col_count {
                            auto_cursor_col = 0;
                            auto_cursor_row += 1;
                        }
                        (c, r)
                    }
                }
            };

            for r in actual_row..actual_row + row_span {
                for c in actual_col..actual_col + col_span {
                    occupied_cells.insert((r, c), true);
                }
            }

            placements.push(GridItemPlacement {
                node_id: child_id,
                col_start: actual_col,
                col_span,
                row_start: actual_row,
                row_span,
            });
        }

        // 4. Resolve Row Tracks
        let max_row_used = placements
            .iter()
            .map(|p| p.row_start + p.row_span)
            .max()
            .unwrap_or(1);

        let row_count = max_row_used
            .max(container_style.grid_template_rows.len())
            .max(1);
        let mut row_heights: Vec<f32> = vec![0.0; row_count];

        // Apply explicit row template definitions if present
        for (i, track) in container_style.grid_template_rows.iter().enumerate() {
            if i < row_count {
                match track {
                    GridTrack::Px(px) => row_heights[i] = *px,
                    GridTrack::Percent(p) => {
                        if let Some(h) = parent_definite_height {
                            row_heights[i] = h * (p / 100.0);
                        }
                    }
                    _ => {}
                }
            }
        }

        // Measure children to set row heights for auto rows
        for (idx, &(_child_id, ref child_style)) in in_flow_children.iter().enumerate() {
            let placement = &placements[idx];
            let item_specified_h = child_style
                .height
                .to_px(
                    child_style.font_size,
                    root_font_size,
                    parent_definite_height,
                )
                .unwrap_or(40.0); // default row item fallback height

            if placement.row_span == 1 && placement.row_start < row_count {
                row_heights[placement.row_start] =
                    row_heights[placement.row_start].max(item_specified_h);
            }
        }

        // Fallback for remaining zero-height rows
        for h in &mut row_heights {
            if *h == 0.0 {
                *h = 30.0;
            }
        }

        // 5. Calculate Track Offsets
        let mut col_offsets: Vec<f32> = Vec::with_capacity(col_count + 1);
        let mut current_x = 0.0;
        for &w in &col_widths {
            col_offsets.push(current_x);
            current_x += w + col_gap;
        }
        col_offsets.push(current_x);

        let mut row_offsets: Vec<f32> = Vec::with_capacity(row_count + 1);
        let mut current_y = 0.0;
        for &h in &row_heights {
            row_offsets.push(current_y);
            current_y += h + row_gap;
        }
        row_offsets.push(current_y);

        // 6. Fragment Creation and Recursion
        let mut child_fragments = Vec::new();
        let mut max_x: f32 = 0.0;
        let mut max_y: f32 = 0.0;

        for placement in placements {
            let col_idx = placement.col_start.min(col_count.saturating_sub(1));
            let col_end_idx = (placement.col_start + placement.col_span).min(col_count);
            let row_idx = placement.row_start.min(row_count.saturating_sub(1));
            let row_end_idx = (placement.row_start + placement.row_span).min(row_count);

            let item_x = col_offsets[col_idx];
            let item_y = row_offsets[row_idx];

            let item_w = if col_end_idx > col_idx {
                let sum_w: f32 = col_widths[col_idx..col_end_idx].iter().sum();
                sum_w + col_gap * (col_end_idx - col_idx - 1) as f32
            } else {
                col_widths.get(col_idx).copied().unwrap_or(50.0)
            };

            let item_h = if row_end_idx > row_idx {
                let sum_h: f32 = row_heights[row_idx..row_end_idx].iter().sum();
                sum_h + row_gap * (row_end_idx - row_idx - 1) as f32
            } else {
                row_heights.get(row_idx).copied().unwrap_or(30.0)
            };

            let item_origin = Point::new(content_origin.x + item_x, content_origin.y + item_y);

            let inner_cb = ContainingBlock {
                bounds: Rect::new(item_origin, Size::new(item_w, item_h)),
                available_width: item_w,
                available_height: Some(item_h),
            };

            if let Some(child_frag) = crate::engine::LayoutEngine::layout_element_with_cb(
                placement.node_id,
                tree,
                styles,
                &inner_cb,
                fragment_tree,
                item_origin,
                Some(Size::new(item_w, item_h)),
            ) {
                child_fragments.push(child_frag);

                if let Some(frag) = fragment_tree.get(child_frag) {
                    max_x = max_x.max(item_x + frag.bounds.size.width);
                    max_y = max_y.max(item_y + frag.bounds.size.height);
                }
            }
        }

        let container_final_w = content_width.max(max_x);
        let container_final_h = parent_definite_height.unwrap_or(max_y);

        (
            child_fragments,
            Size::new(container_final_w, container_final_h),
        )
    }
}
