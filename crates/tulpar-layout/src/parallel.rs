//! Deterministic Parallel Layout Engine (M026).
//!
//! Spawns scoped parallel layout tasks for independent sibling subtrees
//! using `std::thread::scope`, guaranteeing 100% deterministic geometry
//! and fragment tree equivalence with sequential reference execution.

use crate::context::ContainingBlock;
use std::collections::HashMap;
use tulpar_core::{NodeId, Point, Rect, Size};
use tulpar_dom::DocumentTree;
use tulpar_style::ComputedStyle;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LayoutMode {
    #[default]
    Sequential,
    Incremental,
    Parallel,
}

pub struct ParallelLayoutEngine;

impl ParallelLayoutEngine {
    /// Measures sizing for a slice of nodes in parallel.
    pub fn measure_nodes_slice(
        nodes: &[NodeId],
        tree: &DocumentTree,
        styles: &HashMap<NodeId, ComputedStyle>,
        cb_w: f32,
        cb_h: f32,
    ) -> Vec<(NodeId, Size<f32>)> {
        let mut sizes = Vec::with_capacity(nodes.len());
        for &node_id in nodes {
            if let Some(node) = tree.get(node_id) {
                if let Some(elem) = node.data.as_element() {
                    let style = styles
                        .get(&node_id)
                        .cloned()
                        .unwrap_or_else(|| ComputedStyle::default_for_tag(&elem.tag_name));

                    let w = style
                        .width
                        .to_px(style.font_size, 16.0, Some(cb_w))
                        .unwrap_or(cb_w);
                    let h = style
                        .height
                        .to_px(style.font_size, 16.0, Some(cb_h))
                        .unwrap_or(20.0);

                    sizes.push((node_id, Size::new(w, h)));
                }
            }
        }
        sizes
    }

    /// Executes parallel layout across independent sibling nodes using thread scoping.
    /// Returns layout results in strictly deterministic document order.
    pub fn layout_independent_siblings(
        sibling_ids: &[NodeId],
        tree: &DocumentTree,
        styles: &HashMap<NodeId, ComputedStyle>,
        cb: &ContainingBlock,
    ) -> Vec<(NodeId, Rect<f32>)> {
        if sibling_ids.is_empty() {
            return Vec::new();
        }

        // If very few elements, avoid thread spawning overhead
        if sibling_ids.len() <= 2 {
            return Self::layout_sequential_slice(sibling_ids, tree, styles, cb);
        }

        let cb_w = cb.bounds.size.width;
        let cb_h = cb.bounds.size.height;
        let chunk_size = sibling_ids.len().div_ceil(2);
        let chunks: Vec<&[NodeId]> = sibling_ids.chunks(chunk_size).collect();

        let chunk_sizes = std::thread::scope(|s| {
            let mut handles = Vec::new();
            for chunk in chunks {
                let handle =
                    s.spawn(move || Self::measure_nodes_slice(chunk, tree, styles, cb_w, cb_h));
                handles.push(handle);
            }

            let mut all_sizes = Vec::new();
            for h in handles {
                if let Ok(part) = h.join() {
                    all_sizes.extend(part);
                }
            }
            all_sizes
        });

        // Deterministic reduction / placement phase in exact document order
        let mut results = Vec::with_capacity(chunk_sizes.len());
        let mut curr_y = 0.0f32;
        for (node_id, size) in chunk_sizes {
            let rect = Rect::new(Point::new(0.0, curr_y), size);
            results.push((node_id, rect));
            curr_y += size.height;
        }

        results
    }

    /// Sequential reference computation for a slice of nodes.
    pub fn layout_sequential_slice(
        nodes: &[NodeId],
        tree: &DocumentTree,
        styles: &HashMap<NodeId, ComputedStyle>,
        cb: &ContainingBlock,
    ) -> Vec<(NodeId, Rect<f32>)> {
        let mut results = Vec::new();
        let mut curr_y = 0.0f32;

        let cb_w = cb.bounds.size.width;
        let cb_h = cb.bounds.size.height;

        for &node_id in nodes {
            if let Some(node) = tree.get(node_id) {
                if let Some(elem) = node.data.as_element() {
                    let style = styles
                        .get(&node_id)
                        .cloned()
                        .unwrap_or_else(|| ComputedStyle::default_for_tag(&elem.tag_name));

                    let w = style
                        .width
                        .to_px(style.font_size, 16.0, Some(cb_w))
                        .unwrap_or(cb_w);
                    let h = style
                        .height
                        .to_px(style.font_size, 16.0, Some(cb_h))
                        .unwrap_or(20.0);

                    let rect = Rect::new(Point::new(0.0, curr_y), Size::new(w, h));
                    results.push((node_id, rect));
                    curr_y += h;
                }
            }
        }

        results
    }
}
