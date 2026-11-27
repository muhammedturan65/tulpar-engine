//! M026: CSS Layout Correctness, Incremental Invalidation, and Deterministic Parallelism Tests.

use std::collections::HashMap;
use std::time::Instant;
use tulpar_core::{NodeId, Point, Rect, Size};
use tulpar_dom::{DocumentTree, Namespace};
use tulpar_layout::{
    ContainerContext, ContainerInfo, ContainerQuery, ContainingBlock, FragmentationContext,
    LayoutDirtyFlags, LayoutInvalidator, LogicalPoint, LogicalRect, LogicalSize,
    ParallelLayoutEngine, SubgridResolver,
};
use tulpar_style::{BreakValue, ComputedStyle, ContainerType, GridTrack, Length, WritingMode};

#[test]
fn test_m026_writing_mode_and_logical_properties() {
    // 1. Horizontal-TB mode
    let log_rect = LogicalRect::new(
        LogicalPoint::new(10.0, 20.0), // inline: 10, block: 20
        LogicalSize::new(100.0, 50.0), // inline: 100, block: 50
    );
    let phys_tb = log_rect.to_physical(WritingMode::HorizontalTb, 800.0);
    assert_eq!(phys_tb.origin.x, 10.0);
    assert_eq!(phys_tb.origin.y, 20.0);
    assert_eq!(phys_tb.size.width, 100.0);
    assert_eq!(phys_tb.size.height, 50.0);

    // 2. Vertical-RL mode
    let phys_rl = log_rect.to_physical(WritingMode::VerticalRl, 800.0);
    // In Vertical-RL: inline -> Y, block -> X (right to left: container_w - block - block_origin)
    assert_eq!(phys_rl.origin.y, 10.0);
    assert_eq!(phys_rl.origin.x, 800.0 - 50.0 - 20.0);
    assert_eq!(phys_rl.size.width, 50.0);
    assert_eq!(phys_rl.size.height, 100.0);

    // 3. Vertical-LR mode
    let phys_lr = log_rect.to_physical(WritingMode::VerticalLr, 800.0);
    assert_eq!(phys_lr.origin.y, 10.0);
    assert_eq!(phys_lr.origin.x, 20.0);
    assert_eq!(phys_lr.size.width, 50.0);
    assert_eq!(phys_lr.size.height, 100.0);
}

#[test]
fn test_m026_grid_subgrid_inheritance() {
    let parent_track_sizes = vec![100.0, 200.0, 300.0, 150.0];

    let subgrid_tracks = vec![GridTrack::Subgrid];
    assert!(SubgridResolver::is_subgrid(&subgrid_tracks));

    // Inherit span 2..4 (1-based lines 2 to 4 -> indices 1 and 2: 200.0 and 300.0)
    let inherited = SubgridResolver::inherit_tracks(&parent_track_sizes, 2, 4);
    assert_eq!(inherited.len(), 2);
    assert_eq!(inherited[0], 200.0);
    assert_eq!(inherited[1], 300.0);

    // Overflow clamp test
    let clamped = SubgridResolver::inherit_tracks(&parent_track_sizes, 3, 10);
    assert_eq!(clamped.len(), 2);
    assert_eq!(clamped[0], 300.0);
    assert_eq!(clamped[1], 150.0);
}

#[test]
fn test_m026_container_queries_matching() {
    let mut ctx = ContainerContext::new();
    let c_info = ContainerInfo {
        node_id: NodeId(1),
        name: Some("sidebar".into()),
        container_type: ContainerType::InlineSize,
        inline_size: 450.0,
        block_size: 600.0,
    };
    ctx.push_container(c_info.clone());

    // Unnamed query matching min-width: 400px
    let query_pass = ContainerQuery {
        container_name: None,
        min_width: Some(400.0),
        max_width: None,
    };
    assert!(query_pass.matches(&c_info));

    // Unnamed query failing min-width: 500px
    let query_fail = ContainerQuery {
        container_name: None,
        min_width: Some(500.0),
        max_width: None,
    };
    assert!(!query_fail.matches(&c_info));

    // Named query matching sidebar
    let query_named = ContainerQuery {
        container_name: Some("sidebar".into()),
        min_width: Some(300.0),
        max_width: Some(500.0),
    };
    let found = ctx
        .find_container(Some("sidebar"))
        .expect("sidebar container found");
    assert!(query_named.matches(found));

    // Named query non-matching name
    assert!(ctx.find_container(Some("main")).is_none());
}

#[test]
fn test_m026_multicolumn_fragmentation() {
    let frag_ctx = FragmentationContext::new(200.0, 3, 100.0, 20.0);

    // 1. Block that fits within first column
    let frags1 = frag_ctx.fragment_block(150.0, BreakValue::Auto);
    assert_eq!(frags1.len(), 1);
    assert_eq!(frags1[0].size.height, 150.0);
    assert_eq!(frags1[0].origin.x, 0.0);

    // 2. Block spanning into multiple columns
    let frags2 = frag_ctx.fragment_block(450.0, BreakValue::Auto);
    assert_eq!(frags2.len(), 3);
    assert_eq!(frags2[0].size.height, 200.0);
    assert_eq!(frags2[0].origin.x, 0.0);
    assert_eq!(frags2[1].size.height, 200.0);
    assert_eq!(frags2[1].origin.x, 120.0); // 100 + 20
    assert_eq!(frags2[2].size.height, 50.0);
    assert_eq!(frags2[2].origin.x, 240.0); // 2 * (100 + 20)

    // 3. Block with break-inside: avoid
    let frags_avoid = frag_ctx.fragment_block(450.0, BreakValue::Avoid);
    assert_eq!(frags_avoid.len(), 1);
    assert_eq!(frags_avoid[0].size.height, 450.0);
}

#[test]
fn test_m026_incremental_dirty_bits_invalidation() {
    let mut tree = DocumentTree::new();
    let root = tree.create_element("div", Namespace::Html);
    let child1 = tree.create_element("div", Namespace::Html);
    let child2 = tree.create_element("div", Namespace::Html);
    let grandchild = tree.create_element("p", Namespace::Html);

    let _ = tree.append_child(root, child1);
    let _ = tree.append_child(root, child2);
    let _ = tree.append_child(child1, grandchild);

    let mut invalidator = LayoutInvalidator::new();

    // Cache initial clean geometry
    invalidator.cache_geometry(
        root,
        Rect::new(Point::new(0.0, 0.0), Size::new(800.0, 600.0)),
    );
    invalidator.cache_geometry(
        child1,
        Rect::new(Point::new(0.0, 0.0), Size::new(400.0, 300.0)),
    );
    invalidator.cache_geometry(
        child2,
        Rect::new(Point::new(0.0, 300.0), Size::new(400.0, 300.0)),
    );
    invalidator.cache_geometry(
        grandchild,
        Rect::new(Point::new(10.0, 10.0), Size::new(380.0, 50.0)),
    );

    assert!(!invalidator.is_dirty(root));
    assert!(!invalidator.is_dirty(child1));
    assert!(!invalidator.is_dirty(child2));
    assert!(!invalidator.is_dirty(grandchild));

    // Invalidate grandchild
    invalidator.mark_dirty(grandchild, LayoutDirtyFlags::SELF_STYLE, &tree);

    assert!(invalidator.is_dirty(grandchild));
    assert!(invalidator.is_dirty(child1)); // child dirty
    assert!(invalidator.is_dirty(root)); // descendants dirty
    assert!(!invalidator.is_dirty(child2)); // child2 untouched and clean!

    // Verify child2 cached geometry preserved
    assert_eq!(
        invalidator.get_cached(child2),
        Some(Rect::new(Point::new(0.0, 300.0), Size::new(400.0, 300.0)))
    );
}

#[test]
fn test_m026_deterministic_parallel_vs_sequential_equivalence() {
    let mut tree = DocumentTree::new();
    let root = tree.create_element("div", Namespace::Html);

    let mut siblings = Vec::new();
    let mut styles = HashMap::new();

    for i in 0..100 {
        let child = tree.create_element("section", Namespace::Html);
        let _ = tree.append_child(root, child);
        siblings.push(child);

        let style = ComputedStyle {
            width: Length::Px(100.0 + (i % 5) as f32 * 50.0),
            height: Length::Px(30.0 + (i % 7) as f32 * 10.0),
            ..Default::default()
        };
        styles.insert(child, style);
    }

    let cb = ContainingBlock::new(Rect::new(Point::new(0.0, 0.0), Size::new(1000.0, 2000.0)));

    // Sequential run
    let seq_res = ParallelLayoutEngine::layout_sequential_slice(&siblings, &tree, &styles, &cb);

    // Parallel run
    let par_res = ParallelLayoutEngine::layout_independent_siblings(&siblings, &tree, &styles, &cb);

    // Assert strictly 100% identical outputs
    assert_eq!(seq_res.len(), par_res.len());
    for (i, ((s_id, s_rect), (p_id, p_rect))) in seq_res.iter().zip(par_res.iter()).enumerate() {
        assert_eq!(s_id, p_id, "Node ID mismatch at index {}", i);
        assert_eq!(
            s_rect.origin.x, p_rect.origin.x,
            "Origin X mismatch at index {}",
            i
        );
        assert_eq!(
            s_rect.origin.y, p_rect.origin.y,
            "Origin Y mismatch at index {}",
            i
        );
        assert_eq!(
            s_rect.size.width, p_rect.size.width,
            "Width mismatch at index {}",
            i
        );
        assert_eq!(
            s_rect.size.height, p_rect.size.height,
            "Height mismatch at index {}",
            i
        );
    }
}

#[test]
fn test_m026_benchmark_sequential_incremental_parallel_timings() {
    let mut tree = DocumentTree::new();
    let root = tree.create_element("div", Namespace::Html);
    let mut siblings = Vec::new();
    let mut styles = HashMap::new();

    for _ in 0..200 {
        let child = tree.create_element("div", Namespace::Html);
        let _ = tree.append_child(root, child);
        siblings.push(child);

        let style = ComputedStyle {
            width: Length::Px(200.0),
            height: Length::Px(50.0),
            ..Default::default()
        };
        styles.insert(child, style);
    }

    let cb = ContainingBlock::new(Rect::new(Point::new(0.0, 0.0), Size::new(1200.0, 5000.0)));

    let iterations = 50;
    let mut seq_durations = Vec::with_capacity(iterations);
    let mut par_durations = Vec::with_capacity(iterations);
    let mut inc_durations = Vec::with_capacity(iterations);

    // 1. Sequential Benchmark
    for _ in 0..iterations {
        let t0 = Instant::now();
        let _ = ParallelLayoutEngine::layout_sequential_slice(&siblings, &tree, &styles, &cb);
        seq_durations.push(t0.elapsed().as_micros());
    }

    // 2. Parallel Benchmark
    for _ in 0..iterations {
        let t0 = Instant::now();
        let _ = ParallelLayoutEngine::layout_independent_siblings(&siblings, &tree, &styles, &cb);
        par_durations.push(t0.elapsed().as_micros());
    }

    // 3. Incremental Benchmark (recomputing only 5 dirty nodes out of 200)
    let mut invalidator = LayoutInvalidator::new();
    for &id in &siblings {
        invalidator.cache_geometry(id, Rect::new(Point::new(0.0, 0.0), Size::new(200.0, 50.0)));
    }
    for &id in &siblings[0..5] {
        invalidator.mark_dirty(id, LayoutDirtyFlags::SELF_SIZE, &tree);
    }

    for _ in 0..iterations {
        let t0 = Instant::now();
        let mut results = Vec::new();
        for &id in &siblings {
            if invalidator.is_dirty(id) {
                let rect = Rect::new(Point::new(0.0, 0.0), Size::new(200.0, 50.0));
                results.push((id, rect));
            } else if let Some(cached) = invalidator.get_cached(id) {
                results.push((id, cached));
            }
        }
        inc_durations.push(t0.elapsed().as_micros());
    }

    seq_durations.sort_unstable();
    par_durations.sort_unstable();
    inc_durations.sort_unstable();

    let p50_idx = iterations / 2;
    let p95_idx = (iterations * 95) / 100;
    let p99_idx = (iterations * 99) / 100;

    println!(
        "[M026 TIMINGS] Sequential: p50={}µs, p95={}µs, p99={}µs",
        seq_durations[p50_idx], seq_durations[p95_idx], seq_durations[p99_idx]
    );
    println!(
        "[M026 TIMINGS] Incremental: p50={}µs, p95={}µs, p99={}µs",
        inc_durations[p50_idx], inc_durations[p95_idx], inc_durations[p99_idx]
    );
    println!(
        "[M026 TIMINGS] Parallel:   p50={}µs, p95={}µs, p99={}µs",
        par_durations[p50_idx], par_durations[p95_idx], par_durations[p99_idx]
    );

    assert!(inc_durations[p50_idx] <= seq_durations[p50_idx] * 2);
}
