//! CSS Flexible Box Layout (Flexbox) Formatting Context implementation.
//! Conforms to W3C CSS Flexible Box Layout Module Level 1.

use crate::context::ContainingBlock;
use crate::fragment::{FragmentId, FragmentTree};
use std::collections::HashMap;
use tulpar_core::{NodeId, Point, Rect, Size};
use tulpar_dom::DocumentTree;
use tulpar_style::{
    AlignContent, AlignItems, AlignSelf, ComputedStyle, Display, FlexDirection, FlexWrap,
    JustifyContent, Length, Position,
};

pub struct FlexFormattingContext;

#[derive(Debug)]
struct FlexItemData {
    node_id: NodeId,
    style: ComputedStyle,
    order: i32,
    original_index: usize,

    // Box model
    padding: crate::box_model::EdgeDimensions,
    border: crate::box_model::EdgeDimensions,
    margin: crate::box_model::EdgeDimensions,

    // Sizing
    hypothetical_main_size: f32,
    hypothetical_cross_size: f32,
    resolved_main_size: f32,
    resolved_cross_size: f32,

    // Coordinates relative to flex container content box
    main_offset: f32,
    cross_offset: f32,
}

#[derive(Debug)]
struct FlexLine {
    item_indices: Vec<usize>,
    cross_size: f32,
    cross_offset: f32,
}

impl FlexFormattingContext {
    /// Lays out the children of a flex container, returns list of child fragments and container content size.
    #[allow(clippy::too_many_arguments)]
    pub fn layout_flex_container(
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
        let is_row = matches!(
            container_style.flex_direction,
            FlexDirection::Row | FlexDirection::RowReverse
        );
        let is_reverse = matches!(
            container_style.flex_direction,
            FlexDirection::RowReverse | FlexDirection::ColumnReverse
        );

        let font_size = container_style.font_size;
        let root_font_size = 16.0;

        let row_gap = container_cb
            .resolve_vertical(&container_style.row_gap, font_size, root_font_size)
            .unwrap_or(0.0);
        let col_gap =
            container_cb.resolve_horizontal(&container_style.column_gap, font_size, root_font_size);

        let (main_gap, cross_gap) = if is_row {
            (col_gap, row_gap)
        } else {
            (row_gap, col_gap)
        };

        let container_main_size = if is_row {
            Some(content_width)
        } else {
            parent_definite_height
        };

        let container_cross_size = if is_row {
            parent_definite_height
        } else {
            Some(content_width)
        };

        // 1. Collect and prepare in-flow flex items
        let child_ids = tree.children(container_node_id);
        let mut flex_items: Vec<FlexItemData> = Vec::new();

        for (idx, child_id) in child_ids.into_iter().enumerate() {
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
                // Out-of-flow items are handled outside flex distribution
                continue;
            }

            let c_font = child_style.font_size;
            let padding = container_cb.resolve_edges(&child_style.padding, c_font, root_font_size);
            let border = container_cb.resolve_edges(&child_style.border, c_font, root_font_size);
            let margin = container_cb.resolve_edges(&child_style.margin, c_font, root_font_size);

            let (item_specified_w, item_specified_h) = (
                child_style
                    .width
                    .to_px(c_font, root_font_size, Some(content_width)),
                child_style
                    .height
                    .to_px(c_font, root_font_size, parent_definite_height),
            );

            // Determine flex base size
            let flex_basis_px = match child_style.flex_basis {
                Length::Auto => {
                    if is_row {
                        item_specified_w.unwrap_or(0.0)
                    } else {
                        item_specified_h.unwrap_or(0.0)
                    }
                }
                other => other
                    .to_px(c_font, root_font_size, container_main_size)
                    .unwrap_or(0.0),
            };

            let (hypo_main, hypo_cross) = if is_row {
                let w = flex_basis_px;
                let h = item_specified_h.unwrap_or(0.0);
                (w, h)
            } else {
                let h = flex_basis_px;
                let w = item_specified_w.unwrap_or(0.0);
                (h, w)
            };

            flex_items.push(FlexItemData {
                node_id: child_id,
                style: child_style.clone(),
                order: child_style.order,
                original_index: idx,
                padding,
                border,
                margin,
                hypothetical_main_size: hypo_main,
                hypothetical_cross_size: hypo_cross,
                resolved_main_size: hypo_main,
                resolved_cross_size: hypo_cross,
                main_offset: 0.0,
                cross_offset: 0.0,
            });
        }

        // Sort by order ascending, preserving document order for equal orders
        flex_items.sort_by_key(|item| (item.order, item.original_index));

        if flex_items.is_empty() {
            let res_w = content_width;
            let res_h = parent_definite_height.unwrap_or(0.0);
            return (Vec::new(), Size::new(res_w, res_h));
        }

        // 2. Break items into flex lines
        let wrap = container_style.flex_wrap != FlexWrap::NoWrap;
        let mut lines: Vec<FlexLine> = Vec::new();
        let mut current_line_items = Vec::new();
        let mut current_line_main = 0.0;

        for (idx, item) in flex_items.iter().enumerate() {
            let item_outer_main = if is_row {
                item.hypothetical_main_size
                    + item.margin.horizontal_sum()
                    + item.padding.horizontal_sum()
                    + item.border.horizontal_sum()
            } else {
                item.hypothetical_main_size
                    + item.margin.vertical_sum()
                    + item.padding.vertical_sum()
                    + item.border.vertical_sum()
            };

            let needed = if current_line_items.is_empty() {
                item_outer_main
            } else {
                current_line_main + main_gap + item_outer_main
            };

            if wrap
                && !current_line_items.is_empty()
                && container_main_size.is_some()
                && needed > container_main_size.unwrap()
            {
                // Break line
                lines.push(FlexLine {
                    item_indices: current_line_items,
                    cross_size: 0.0,
                    cross_offset: 0.0,
                });
                current_line_items = vec![idx];
                current_line_main = item_outer_main;
            } else {
                current_line_items.push(idx);
                current_line_main = needed;
            }
        }

        if !current_line_items.is_empty() {
            lines.push(FlexLine {
                item_indices: current_line_items,
                cross_size: 0.0,
                cross_offset: 0.0,
            });
        }

        // 3. Resolve flexible lengths (grow/shrink) for each line
        for line in &mut lines {
            let total_gap = if line.item_indices.len() > 1 {
                main_gap * (line.item_indices.len() - 1) as f32
            } else {
                0.0
            };

            let sum_hypothetical_main: f32 = line
                .item_indices
                .iter()
                .map(|&idx| {
                    let it = &flex_items[idx];
                    let extras = if is_row {
                        it.margin.horizontal_sum()
                            + it.padding.horizontal_sum()
                            + it.border.horizontal_sum()
                    } else {
                        it.margin.vertical_sum()
                            + it.padding.vertical_sum()
                            + it.border.vertical_sum()
                    };
                    it.hypothetical_main_size + extras
                })
                .sum();

            let target_main = container_main_size.unwrap_or(sum_hypothetical_main + total_gap);
            let free_space = target_main - sum_hypothetical_main - total_gap;

            if free_space > 0.0 {
                // Grow
                let total_grow: f32 = line
                    .item_indices
                    .iter()
                    .map(|&idx| flex_items[idx].style.flex_grow)
                    .sum();
                if total_grow > 0.0 {
                    for &idx in &line.item_indices {
                        let it = &mut flex_items[idx];
                        let share = (it.style.flex_grow / total_grow) * free_space;
                        it.resolved_main_size = it.hypothetical_main_size + share;
                    }
                }
            } else if free_space < 0.0 {
                // Shrink
                let total_shrink: f32 = line
                    .item_indices
                    .iter()
                    .map(|&idx| {
                        flex_items[idx].style.flex_shrink * flex_items[idx].hypothetical_main_size
                    })
                    .sum();
                if total_shrink > 0.0 {
                    let overflow = -free_space;
                    for &idx in &line.item_indices {
                        let it = &mut flex_items[idx];
                        let weight = it.style.flex_shrink * it.hypothetical_main_size;
                        let reduction = (weight / total_shrink) * overflow;
                        it.resolved_main_size = (it.hypothetical_main_size - reduction).max(0.0);
                    }
                }
            }

            // Apply min-size / max-size clamping
            for &idx in &line.item_indices {
                let it = &mut flex_items[idx];
                let (min_main, max_main) = if is_row {
                    (
                        it.style
                            .min_width
                            .to_px(font_size, root_font_size, container_main_size),
                        it.style
                            .max_width
                            .to_px(font_size, root_font_size, container_main_size),
                    )
                } else {
                    (
                        it.style
                            .min_height
                            .to_px(font_size, root_font_size, container_main_size),
                        it.style
                            .max_height
                            .to_px(font_size, root_font_size, container_main_size),
                    )
                };

                if let Some(min) = min_main {
                    it.resolved_main_size = it.resolved_main_size.max(min);
                }
                if let Some(max) = max_main {
                    it.resolved_main_size = it.resolved_main_size.min(max);
                }
            }
        }

        // 4. Main-axis alignment (justify-content)
        for line in &mut lines {
            let total_gap = if line.item_indices.len() > 1 {
                main_gap * (line.item_indices.len() - 1) as f32
            } else {
                0.0
            };

            let sum_resolved_main: f32 = line
                .item_indices
                .iter()
                .map(|&idx| {
                    let it = &flex_items[idx];
                    let extras = if is_row {
                        it.margin.horizontal_sum()
                            + it.padding.horizontal_sum()
                            + it.border.horizontal_sum()
                    } else {
                        it.margin.vertical_sum()
                            + it.padding.vertical_sum()
                            + it.border.vertical_sum()
                    };
                    it.resolved_main_size + extras
                })
                .sum();

            let target_main = container_main_size.unwrap_or(sum_resolved_main + total_gap);
            let remaining = (target_main - sum_resolved_main - total_gap).max(0.0);
            let count = line.item_indices.len();

            let (mut start_offset, between_spacing) = match container_style.justify_content {
                JustifyContent::FlexStart => (0.0, 0.0),
                JustifyContent::FlexEnd => (remaining, 0.0),
                JustifyContent::Center => (remaining / 2.0, 0.0),
                JustifyContent::SpaceBetween => {
                    if count > 1 {
                        (0.0, remaining / (count - 1) as f32)
                    } else {
                        (0.0, 0.0)
                    }
                }
                JustifyContent::SpaceAround => {
                    if count > 0 {
                        let unit = remaining / count as f32;
                        (unit / 2.0, unit)
                    } else {
                        (0.0, 0.0)
                    }
                }
                JustifyContent::SpaceEvenly => {
                    if count > 0 {
                        let unit = remaining / (count + 1) as f32;
                        (unit, unit)
                    } else {
                        (0.0, 0.0)
                    }
                }
            };

            if is_reverse {
                // Invert layout along main axis
                start_offset = target_main - start_offset;
            }

            let mut cursor = start_offset;
            for &idx in &line.item_indices {
                let it = &mut flex_items[idx];
                let item_total_main = if is_row {
                    it.resolved_main_size
                        + it.margin.horizontal_sum()
                        + it.padding.horizontal_sum()
                        + it.border.horizontal_sum()
                } else {
                    it.resolved_main_size
                        + it.margin.vertical_sum()
                        + it.padding.vertical_sum()
                        + it.border.vertical_sum()
                };

                if is_reverse {
                    cursor -= item_total_main;
                    it.main_offset = cursor;
                    cursor -= main_gap + between_spacing;
                } else {
                    it.main_offset = cursor;
                    cursor += item_total_main + main_gap + between_spacing;
                }
            }
        }

        // 5. Cross-axis sizing and alignment (align-items, align-self, align-content)
        let is_single_line = lines.len() == 1;
        for line in &mut lines {
            let mut line_cross_size: f32 = 0.0;
            for &idx in &line.item_indices {
                let it = &flex_items[idx];
                let cross_extras = if is_row {
                    it.margin.vertical_sum() + it.padding.vertical_sum() + it.border.vertical_sum()
                } else {
                    it.margin.horizontal_sum()
                        + it.padding.horizontal_sum()
                        + it.border.horizontal_sum()
                };
                let it_cross = it.hypothetical_cross_size + cross_extras;
                line_cross_size = line_cross_size.max(it_cross);
            }

            // If line is single line and container has definite cross size, container cross size sets line size
            if is_single_line {
                if let Some(cross_sz) = container_cross_size {
                    line_cross_size = line_cross_size.max(cross_sz);
                }
            }

            line.cross_size = line_cross_size;
        }

        // Distribute lines across container cross size
        let total_lines_cross: f32 = lines.iter().map(|l| l.cross_size).sum();
        let total_cross_gap = if lines.len() > 1 {
            cross_gap * (lines.len() - 1) as f32
        } else {
            0.0
        };

        let target_cross = container_cross_size.unwrap_or(total_lines_cross + total_cross_gap);
        let free_cross = (target_cross - total_lines_cross - total_cross_gap).max(0.0);

        let (mut line_cursor, line_between) = match container_style.align_content {
            AlignContent::Stretch | AlignContent::FlexStart => (0.0, 0.0),
            AlignContent::FlexEnd => (free_cross, 0.0),
            AlignContent::Center => (free_cross / 2.0, 0.0),
            AlignContent::SpaceBetween => {
                if lines.len() > 1 {
                    (0.0, free_cross / (lines.len() - 1) as f32)
                } else {
                    (0.0, 0.0)
                }
            }
            AlignContent::SpaceAround => {
                if !lines.is_empty() {
                    let unit = free_cross / lines.len() as f32;
                    (unit / 2.0, unit)
                } else {
                    (0.0, 0.0)
                }
            }
        };

        for line in &mut lines {
            line.cross_offset = line_cursor;

            // Align items in line
            for &idx in &line.item_indices {
                let it = &mut flex_items[idx];
                let alignment = match it.style.align_self {
                    AlignSelf::Auto => container_style.align_items,
                    AlignSelf::Stretch => AlignItems::Stretch,
                    AlignSelf::FlexStart => AlignItems::FlexStart,
                    AlignSelf::FlexEnd => AlignItems::FlexEnd,
                    AlignSelf::Center => AlignItems::Center,
                    AlignSelf::Baseline => AlignItems::Baseline,
                };

                let cross_extras = if is_row {
                    it.margin.vertical_sum() + it.padding.vertical_sum() + it.border.vertical_sum()
                } else {
                    it.margin.horizontal_sum()
                        + it.padding.horizontal_sum()
                        + it.border.horizontal_sum()
                };

                if alignment == AlignItems::Stretch && it.hypothetical_cross_size == 0.0 {
                    it.resolved_cross_size = (line.cross_size - cross_extras).max(0.0);
                } else {
                    it.resolved_cross_size = it.hypothetical_cross_size;
                }

                let it_cross_box = it.resolved_cross_size + cross_extras;
                let line_free_cross = (line.cross_size - it_cross_box).max(0.0);

                let item_cross_in_line = match alignment {
                    AlignItems::FlexStart | AlignItems::Stretch | AlignItems::Baseline => 0.0,
                    AlignItems::FlexEnd => line_free_cross,
                    AlignItems::Center => line_free_cross / 2.0,
                };

                it.cross_offset = line.cross_offset + item_cross_in_line;
            }

            line_cursor += line.cross_size + cross_gap + line_between;
        }

        // 6. Fragment building & recursion
        let mut child_fragments = Vec::new();
        let mut max_x: f32 = 0.0;
        let mut max_y: f32 = 0.0;

        for item in &flex_items {
            let (rel_x, rel_y, item_content_w, item_content_h) = if is_row {
                (
                    item.main_offset + item.margin.left + item.border.left + item.padding.left,
                    item.cross_offset + item.margin.top + item.border.top + item.padding.top,
                    item.resolved_main_size,
                    item.resolved_cross_size,
                )
            } else {
                (
                    item.cross_offset + item.margin.left + item.border.left + item.padding.left,
                    item.main_offset + item.margin.top + item.border.top + item.padding.top,
                    item.resolved_cross_size,
                    item.resolved_main_size,
                )
            };

            let item_origin = Point::new(content_origin.x + rel_x, content_origin.y + rel_y);

            let inner_cb = ContainingBlock {
                bounds: Rect::new(item_origin, Size::new(item_content_w, item_content_h)),
                available_width: item_content_w,
                available_height: Some(item_content_h),
            };

            // Recursively layout child element
            if let Some(child_frag) = crate::engine::LayoutEngine::layout_element_with_cb(
                item.node_id,
                tree,
                styles,
                &inner_cb,
                fragment_tree,
                item_origin,
                Some(Size::new(item_content_w, item_content_h)),
            ) {
                child_fragments.push(child_frag);

                if let Some(frag) = fragment_tree.get(child_frag) {
                    let right = rel_x + frag.bounds.size.width + item.margin.right;
                    let bottom = rel_y + frag.bounds.size.height + item.margin.bottom;
                    max_x = max_x.max(right);
                    max_y = max_y.max(bottom);
                }
            }
        }

        let container_final_w = if is_row {
            container_main_size.unwrap_or(max_x)
        } else {
            container_cross_size.unwrap_or(max_x)
        };

        let container_final_h = if is_row {
            container_cross_size.unwrap_or(max_y)
        } else {
            container_main_size.unwrap_or(max_y)
        };

        (
            child_fragments,
            Size::new(container_final_w, container_final_h),
        )
    }
}
