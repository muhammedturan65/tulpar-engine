//! WPT Paint, Stacking Context, and Golden Rasterization Tests.
//! Reference Commit: WPT SHA 65f24dc (Pinned visual baseline)

use tulpar_core::{Rect, Size};
use tulpar_css::{CssParser, OriginKind};
use tulpar_dom::{DocumentTree, Namespace};
use tulpar_layout::LayoutEngine;
use tulpar_paint::{
    CompositorBackend, DisplayItem, GpuCompositorState, PaintEngine, SoftwareCompositor,
    SoftwareSurface,
};
use tulpar_style::{Color, StyleResolver};

#[test]
fn test_wpt_stacking_context_paint_order() {
    let mut tree = DocumentTree::new();
    let doc_id = tree.document_id();
    let html = tree.create_element("html", Namespace::Html);
    let body = tree.create_element("body", Namespace::Html);
    let normal_block = tree.create_element("div", Namespace::Html);
    let pos_box = tree.create_element("div", Namespace::Html);
    let neg_box = tree.create_element("div", Namespace::Html);

    if let Some(e) = tree.get_mut(normal_block).and_then(|n| n.data.as_element_mut()) {
        e.set_attribute("id", "normal");
    }
    if let Some(e) = tree.get_mut(pos_box).and_then(|n| n.data.as_element_mut()) {
        e.set_attribute("id", "pos");
    }
    if let Some(e) = tree.get_mut(neg_box).and_then(|n| n.data.as_element_mut()) {
        e.set_attribute("id", "neg");
    }

    tree.append_child(doc_id, html).unwrap();
    tree.append_child(html, body).unwrap();
    tree.append_child(body, normal_block).unwrap();
    tree.append_child(body, pos_box).unwrap();
    tree.append_child(body, neg_box).unwrap();

    let css = r#"
        html, body { margin: 0; background-color: #ffffff; }
        #normal {
            width: 200px;
            height: 100px;
            background-color: #0000ff; /* Blue */
        }
        #pos {
            position: relative;
            z-index: 10;
            width: 200px;
            height: 100px;
            background-color: #00ff00; /* Green */
        }
        #neg {
            position: relative;
            z-index: -5;
            width: 200px;
            height: 100px;
            background-color: #ff0000; /* Red */
        }
    "#;

    let sheet = CssParser::parse_stylesheet(css, OriginKind::Author);
    let styles = StyleResolver::resolve_document(&tree, &[sheet]);
    let layout = LayoutEngine::layout_document(&tree, &styles, Size::new(800.0, 600.0));
    let display_list = PaintEngine::build_display_list(&layout);

    // Filter FillRect items for our elements
    let fill_colors: Vec<Color> = display_list
        .items()
        .iter()
        .filter_map(|item| match item {
            DisplayItem::FillRect { color, .. } => Some(*color),
            _ => None,
        })
        .collect();

    let green_color = Color::rgb(0, 255, 0);

    // In CSS 2.1 Appendix E:
    // 1. Root background (White)
    // 2. Negative z-index (Red: #neg)
    // 3. Normal block (Blue: #normal)
    // 4. Positive z-index (Green: #pos)
    assert!(fill_colors.contains(&Color::WHITE));
    assert!(fill_colors.contains(&Color::RED));
    assert!(fill_colors.contains(&Color::BLUE));
    assert!(fill_colors.contains(&green_color));

    let red_idx = fill_colors.iter().position(|c| *c == Color::RED).unwrap();
    let blue_idx = fill_colors.iter().position(|c| *c == Color::BLUE).unwrap();
    let green_idx = fill_colors.iter().position(|c| *c == green_color).unwrap();

    // Negative z-index MUST be painted before normal in-flow block!
    assert!(red_idx < blue_idx, "Negative z-index (#neg) must paint before normal block (#normal)");
    // Positive z-index MUST be painted after normal in-flow block!
    assert!(blue_idx < green_idx, "Positive z-index (#pos) must paint after normal block (#normal)");
}

#[test]
fn test_wpt_clipping_and_opacity_display_items() {
    let mut tree = DocumentTree::new();
    let doc_id = tree.document_id();
    let html = tree.create_element("html", Namespace::Html);
    let body = tree.create_element("body", Namespace::Html);
    let overflow_div = tree.create_element("div", Namespace::Html);
    let transparent_div = tree.create_element("div", Namespace::Html);

    if let Some(e) = tree.get_mut(overflow_div).and_then(|n| n.data.as_element_mut()) {
        e.set_attribute("id", "clipped");
    }
    if let Some(e) = tree.get_mut(transparent_div).and_then(|n| n.data.as_element_mut()) {
        e.set_attribute("id", "opaque");
    }

    tree.append_child(doc_id, html).unwrap();
    tree.append_child(html, body).unwrap();
    tree.append_child(body, overflow_div).unwrap();
    tree.append_child(body, transparent_div).unwrap();

    let css = r#"
        body { margin: 0; }
        #clipped {
            width: 100px;
            height: 100px;
            overflow: hidden;
            background-color: blue;
        }
        #opaque {
            width: 100px;
            height: 100px;
            opacity: 0.5;
            background-color: red;
        }
    "#;

    let sheet = CssParser::parse_stylesheet(css, OriginKind::Author);
    let styles = StyleResolver::resolve_document(&tree, &[sheet]);
    let layout = LayoutEngine::layout_document(&tree, &styles, Size::new(800.0, 600.0));
    let display_list = PaintEngine::build_display_list(&layout);

    // Verify PushClip / PopClip presence
    let has_clip = display_list.items().iter().any(|item| matches!(item, DisplayItem::PushClip { .. }));
    let has_pop_clip = display_list.items().iter().any(|item| matches!(item, DisplayItem::PopClip));
    assert!(has_clip, "Must emit PushClip for overflow: hidden");
    assert!(has_pop_clip, "Must emit PopClip for overflow: hidden");

    // Verify PushOpacity / PopOpacity presence
    let has_opacity = display_list.items().iter().any(|item| matches!(item, DisplayItem::PushOpacity { opacity } if (*opacity - 0.5).abs() < 0.01));
    let has_pop_opacity = display_list.items().iter().any(|item| matches!(item, DisplayItem::PopOpacity));
    assert!(has_opacity, "Must emit PushOpacity for opacity: 0.5");
    assert!(has_pop_opacity, "Must emit PopOpacity for opacity: 0.5");
}

#[test]
fn test_wpt_software_rasterizer_and_pixel_golden_diff() {
    let mut surface1 = SoftwareSurface::new(100, 100);
    surface1.clear(Color::WHITE);

    // Draw red rectangle at (10, 10) size 40x40
    let red_rect = Rect::new(tulpar_core::Point::new(10.0, 10.0), Size::new(40.0, 40.0));
    surface1.fill_rect(red_rect, Color::RED, None, 1.0);

    // Verify pixels inside and outside the red rect
    assert_eq!(surface1.get_pixel(20, 20), Some(Color::RED));
    assert_eq!(surface1.get_pixel(5, 5), Some(Color::WHITE));
    assert_eq!(surface1.get_pixel(80, 80), Some(Color::WHITE));

    // Clone surface and verify identical visual diff
    let surface2 = surface1.clone();
    let diff = surface1.diff(&surface2, 0);
    assert!(diff.is_identical);
    assert_eq!(diff.diff_percentage, 0.0);
    assert_eq!(diff.mismatched_pixels, 0);

    // Modify a pixel in surface2 and verify diff detection
    let mut surface3 = surface2.clone();
    surface3.blend_pixel(80, 80, 0, 0, 0, 255);
    let diff3 = surface1.diff(&surface3, 0);
    assert!(!diff3.is_identical);
    assert_eq!(diff3.mismatched_pixels, 1);
}

#[test]
fn test_ppm_image_serialization() {
    let mut surface = SoftwareSurface::new(10, 10);
    surface.clear(Color::rgb(255, 0, 128));

    let ppm_bytes = surface.to_ppm();
    assert!(ppm_bytes.starts_with(b"P6\n10 10\n255\n"));
    // Header + 10 * 10 * 3 RGB bytes
    assert_eq!(ppm_bytes.len(), "P6\n10 10\n255\n".len() + 300);
}

#[test]
fn test_gpu_device_loss_recovery_workflow() {
    let mut gpu_state = GpuCompositorState::default();
    assert!(gpu_state.is_device_active);
    assert_eq!(gpu_state.recovery_attempts, 0);

    // Simulate driver crash or TDR
    gpu_state.trigger_device_loss();
    assert!(!gpu_state.is_device_active);

    // Execute ADR-0003 recovery workflow
    let res = gpu_state.recover();
    assert!(res.is_ok());
    assert!(gpu_state.is_device_active);
    assert_eq!(gpu_state.recovery_attempts, 1);

    // Software compositor verification
    let compositor = SoftwareCompositor;
    assert_eq!(compositor.name(), "Tulpar 2D Software Rasterizer (CPU Fallback)");
    assert!(!compositor.is_hardware_accelerated());
}

#[test]
fn test_wpt_text_painting_and_rasterization() {
    let mut tree = DocumentTree::new();
    let doc_id = tree.document_id();
    let html = tree.create_element("html", Namespace::Html);
    let body = tree.create_element("body", Namespace::Html);
    let p = tree.create_element("p", Namespace::Html);
    let text = tree.create_text("Tulpar");

    tree.append_child(doc_id, html).unwrap();
    tree.append_child(html, body).unwrap();
    tree.append_child(body, p).unwrap();
    tree.append_child(p, text).unwrap();

    let css = "body { margin: 0; background-color: white; } p { color: black; font-size: 20px; }";
    let sheet = CssParser::parse_stylesheet(css, OriginKind::Author);
    let styles = StyleResolver::resolve_document(&tree, &[sheet]);
    let layout = LayoutEngine::layout_document(&tree, &styles, Size::new(400.0, 300.0));
    let display_list = PaintEngine::build_display_list(&layout);

    // Verify DrawText exists
    let has_text = display_list.items().iter().any(|item| {
        matches!(item, DisplayItem::DrawText { text, .. } if text == "Tulpar")
    });
    assert!(has_text, "Display list must contain DrawText for Tulpar");

    // Rasterize onto surface and ensure black pixels are drawn
    let mut surface = SoftwareSurface::new(400, 300);
    surface.clear(Color::WHITE);
    surface.rasterize(&display_list);

    let has_black_pixels = surface.pixels.chunks_exact(4).any(|p| p[0] == 0 && p[1] == 0 && p[2] == 0 && p[3] == 255);
    assert!(has_black_pixels, "Text rasterization must draw text glyph pixels");
}

#[test]
fn test_border_painting_and_rendering() {
    let mut tree = DocumentTree::new();
    let doc_id = tree.document_id();
    let html = tree.create_element("html", Namespace::Html);
    let body = tree.create_element("body", Namespace::Html);
    let div = tree.create_element("div", Namespace::Html);

    tree.append_child(doc_id, html).unwrap();
    tree.append_child(html, body).unwrap();
    tree.append_child(body, div).unwrap();

    let css = "body { margin: 0; background-color: white; } div { width: 100px; height: 100px; border-width: 5px; color: red; }";
    let sheet = CssParser::parse_stylesheet(css, OriginKind::Author);
    let styles = StyleResolver::resolve_document(&tree, &[sheet]);
    let layout = LayoutEngine::layout_document(&tree, &styles, Size::new(400.0, 300.0));
    let display_list = PaintEngine::build_display_list(&layout);

    let has_border = display_list.items().iter().any(|item| {
        matches!(item, DisplayItem::DrawBorder { widths, color, .. } if widths.top == 5.0 && *color == Color::RED)
    });
    assert!(has_border, "Display list must contain DrawBorder with red color and 5px width");

    let mut surface = SoftwareSurface::new(400, 300);
    surface.clear(Color::WHITE);
    surface.rasterize(&display_list);

    // Border top edge at (0, 0) should be red
    assert_eq!(surface.get_pixel(10, 2), Some(Color::RED));
}
