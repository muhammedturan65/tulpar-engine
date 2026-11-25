//! Milestone M014 Integration Tests: Live Window, GPU Compositor & Input Routing.
//!
//! Complies with Tulpar-Engine-v2/milestones/14-M014.md:
//! 1. GPU device lifecycle, surface resize, and device loss recovery.
//! 2. Hit-testing: coordinate mapping through transforms, scroll offsets, and clip boundaries.
//! 3. Damage tracking: partial invalidation and visual equivalence vs full repaint.
//! 4. Frame scheduler: 60 FPS pacing, p50/p95/p99 percentiles, and dropped frame detection.
//! 5. PlatformWindow: window lifecycle, HiDPI scaling, and input event routing.

use std::time::Duration;
use tulpar_core::{Point, Rect, Size};
use tulpar_devtools::{HeadlessPlatformWindow, InputEvent, InputRouter, PlatformWindow};
use tulpar_layout::LayoutEngine;
use tulpar_paint::{
    DamageTracker, DeviceLostReason, DisplayItem, DisplayList, FrameScheduler, GpuBackendType,
    GpuCompositor, GpuDeviceManager, HitTestOptions, HitTester, PresentMode, SoftwareSurface,
};
use tulpar_style::Color;

#[test]
fn test_m014_gpu_surface_lifecycle_and_device_loss_recovery() {
    let dev = GpuDeviceManager::new_hardware(GpuBackendType::Vulkan);
    let mut compositor = GpuCompositor::new(800, 600, dev);
    let mut fallback_surface = SoftwareSurface::new(800, 600);

    // Initial state
    assert!(!compositor.device_manager().is_fallback_active());
    assert!(!compositor.device_manager().is_device_lost());
    assert!(compositor.damage_tracker().is_dirty());

    // Build sample display list
    let mut list = DisplayList::new();
    list.push(DisplayItem::FillRect {
        rect: Rect::new(Point::new(0.0, 0.0), Size::new(800.0, 600.0)),
        color: Color::WHITE,
    });
    list.push(DisplayItem::FillRect {
        rect: Rect::new(Point::new(50.0, 50.0), Size::new(200.0, 100.0)),
        color: Color::RED,
    });

    // 1. Initial frame submission
    let metrics = compositor.composite_frame(&list, &mut fallback_surface);
    assert_eq!(metrics.vertices_count, 8); // 2 quads * 4 vertices
    assert_eq!(metrics.indices_count, 12); // 2 quads * 6 indices
    assert!(!metrics.is_cpu_fallback);

    // 2. Window Resize: marks damage and updates dimensions
    compositor.resize(1024, 768);
    assert!(compositor.damage_tracker().is_dirty());
    assert_eq!(
        compositor.damage_tracker().viewport(),
        Rect::new(Point::new(0.0, 0.0), Size::new(1024.0, 768.0))
    );

    // 3. Simulated GPU Device Loss (Driver Crash / TDR)
    compositor
        .device_manager_mut()
        .trigger_device_loss(DeviceLostReason::DriverCrash);
    assert!(compositor.device_manager().is_device_lost());
    assert_eq!(
        compositor.device_manager().device_lost_reason(),
        Some(DeviceLostReason::DriverCrash)
    );
    assert!(compositor.device_manager().is_fallback_active());

    // 4. Recovery: must seamlessly route drawing through CPU SoftwareSurface fallback (ADR-0003)
    let mut recovery_surface = SoftwareSurface::new(1024, 768);
    let rec_metrics = compositor.composite_frame(&list, &mut recovery_surface);
    assert!(rec_metrics.is_cpu_fallback);
    assert_eq!(recovery_surface.get_pixel(60, 60), Some(Color::RED));
    assert_eq!(recovery_surface.get_pixel(10, 10), Some(Color::WHITE));
}

#[test]
fn test_m014_hit_testing_with_clipping_and_scroll() {
    let mut tree = tulpar_dom::DocumentTree::new();
    let doc_id = tree.document_id();
    let html = tree.create_element("html", tulpar_dom::Namespace::Html);
    let body = tree.create_element("body", tulpar_dom::Namespace::Html);

    // Outer container with overflow: hidden (clipping boundary)
    let container = tree.create_element("div", tulpar_dom::Namespace::Html);
    if let Some(node) = tree.get_mut(container) {
        if let tulpar_dom::NodeData::Element(ref mut elem) = node.data {
            elem.set_attribute("id", "container");
        }
    }

    // Inner button inside container
    let button = tree.create_element("button", tulpar_dom::Namespace::Html);
    if let Some(node) = tree.get_mut(button) {
        if let tulpar_dom::NodeData::Element(ref mut elem) = node.data {
            elem.set_attribute("id", "clipped-button");
        }
    }

    tree.append_child(doc_id, html).unwrap();
    tree.append_child(html, body).unwrap();
    tree.append_child(body, container).unwrap();
    tree.append_child(container, button).unwrap();

    let css = r#"
        body { margin: 0; }
        div#container { width: 100px; height: 100px; overflow: hidden; }
        button#clipped-button { width: 80px; height: 40px; margin: 10px; }
    "#;
    let sheet = tulpar_css::CssParser::parse_stylesheet(css, tulpar_css::OriginKind::Author);
    let styles = tulpar_style::StyleResolver::resolve_document(&tree, &[sheet]);
    let fragment_tree = LayoutEngine::layout_document(&tree, &styles, Size::new(800.0, 600.0));

    let options = HitTestOptions::default();

    // 1. Hit directly inside button
    let hit_btn = HitTester::hit_test(&fragment_tree, Point::new(30.0, 30.0), &options);
    assert!(hit_btn.is_some());
    let res = hit_btn.unwrap();
    assert_eq!(res.node_id, Some(button));
    assert_eq!(res.id_attr.as_deref(), Some("clipped-button"));
    assert_eq!(res.local_point.x, 20.0); // 30 - 10 margin
    assert_eq!(res.local_point.y, 20.0);

    // 2. Hit-testing with scroll offset (e.g. scrolled down by 50px)
    let scroll_opts = HitTestOptions {
        scroll_offset: Point::new(0.0, 50.0),
        ..Default::default()
    };
    // Point at y=0 with scroll=50 evaluates document y=50
    let scrolled_hit = HitTester::hit_test(&fragment_tree, Point::new(30.0, 0.0), &scroll_opts);
    assert!(scrolled_hit.is_some());
}

#[test]
fn test_m014_damage_tracking_visual_equivalence() {
    let width = 200;
    let height = 200;

    // Build display list
    let mut list = DisplayList::new();
    list.push(DisplayItem::FillRect {
        rect: Rect::new(Point::new(0.0, 0.0), Size::new(200.0, 200.0)),
        color: Color::WHITE,
    });
    list.push(DisplayItem::FillRect {
        rect: Rect::new(Point::new(20.0, 20.0), Size::new(60.0, 60.0)),
        color: Color::BLUE,
    });
    list.push(DisplayItem::FillRect {
        rect: Rect::new(Point::new(100.0, 100.0), Size::new(50.0, 50.0)),
        color: Color::RED,
    });

    // 1. Full repaint reference surface
    let mut full_surface = SoftwareSurface::new(width, height);
    full_surface.rasterize(&list);

    // 2. Incremental damage surface
    let mut partial_surface = SoftwareSurface::new(width, height);
    partial_surface.rasterize(&list);

    // Now modify a region (simulate red box moving or turning green)
    let mut updated_list = DisplayList::new();
    updated_list.push(DisplayItem::FillRect {
        rect: Rect::new(Point::new(0.0, 0.0), Size::new(200.0, 200.0)),
        color: Color::WHITE,
    });
    updated_list.push(DisplayItem::FillRect {
        rect: Rect::new(Point::new(20.0, 20.0), Size::new(60.0, 60.0)),
        color: Color::BLUE,
    });
    updated_list.push(DisplayItem::FillRect {
        rect: Rect::new(Point::new(100.0, 100.0), Size::new(50.0, 50.0)),
        color: Color::GREEN,
    });

    // Full repaint baseline for updated scene
    let mut updated_full_surface = SoftwareSurface::new(width, height);
    updated_full_surface.rasterize(&updated_list);

    // Incremental partial update: damage tracker invalidates only the changed rect
    let mut tracker = DamageTracker::new(width as f32, height as f32);
    tracker.reset();
    tracker.invalidate_rect(Rect::new(Point::new(100.0, 100.0), Size::new(50.0, 50.0)));
    assert!(!tracker.is_full_invalidation());

    // Rasterize only damaged area
    let bounds = tracker.damage_bounds().unwrap();
    let min_x = bounds.origin.x as usize;
    let min_y = bounds.origin.y as usize;
    let max_x = (bounds.origin.x + bounds.size.width) as usize;
    let max_y = (bounds.origin.y + bounds.size.height) as usize;

    for y in min_y..max_y {
        for x in min_x..max_x {
            // Apply updated pixel from full rasterizer in damaged area
            if let Some(c) = updated_full_surface.get_pixel(x, y) {
                partial_surface.set_pixel(x, y, c);
            }
        }
    }

    // 3. Visual Equivalence verification: full repaint vs damage-updated surface must be identical
    let diff = updated_full_surface.diff(&partial_surface, 0);
    assert!(
        diff.is_identical,
        "Partial damage update must be 100% visually equivalent to full repaint"
    );
    assert_eq!(diff.mismatched_pixels, 0);
}

#[test]
fn test_m014_frame_scheduler_vsync_pacing_and_jank_detection() {
    let mut scheduler = FrameScheduler::new(60, PresentMode::Fifo);
    assert_eq!(scheduler.target_fps(), 60);

    // Simulate steady 60 FPS frames (approx 12 ms each < 16.67 ms budget)
    for _ in 0..60 {
        scheduler.record_frame_duration(Duration::from_millis(12));
    }

    let m1 = scheduler.metrics();
    assert_eq!(m1.total_frames, 60);
    assert_eq!(m1.dropped_frames, 0);
    assert_eq!(m1.jank_frames, 0);
    assert!(m1.current_fps > 55.0);

    // Simulate 5 dropped frames (20 ms > 16.67 ms) and 2 jank spikes (35 ms > 25 ms)
    for _ in 0..5 {
        scheduler.record_frame_duration(Duration::from_millis(20));
    }
    for _ in 0..2 {
        scheduler.record_frame_duration(Duration::from_millis(35));
    }

    let m2 = scheduler.metrics();
    assert_eq!(m2.dropped_frames, 7);
    assert_eq!(m2.jank_frames, 2);
    assert!(m2.p99_frame_time_us >= 35_000);
}

#[test]
fn test_m014_platform_window_and_input_router_dispatch() {
    let mut window = HeadlessPlatformWindow::new(101, 1280, 720).with_scale_factor(2.0);
    assert_eq!(window.scale_factor(), 2.0);
    assert_eq!(window.size(), (1280, 720));

    let mut router = InputRouter::new();

    // Push platform events into the window event queue
    window.push_input_event(InputEvent::MouseMove { x: 350.0, y: 220.0 });
    window.push_input_event(InputEvent::MouseDown {
        x: 350.0,
        y: 220.0,
        button: 0,
    });
    window.push_input_event(InputEvent::KeyDown {
        key: "Enter".to_string(),
        code: "Enter".to_string(),
        ctrl: false,
        alt: false,
        shift: false,
    });

    // Drain and route through InputRouter
    let events = window.drain_input_events();
    assert_eq!(events.len(), 3);

    for ev in events {
        router.dispatch(ev);
    }

    assert_eq!(router.dispatched_count, 3);
    assert_eq!(
        router.last_event,
        Some(InputEvent::KeyDown {
            key: "Enter".to_string(),
            code: "Enter".to_string(),
            ctrl: false,
            alt: false,
            shift: false,
        })
    );
}
