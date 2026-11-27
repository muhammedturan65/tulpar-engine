//! V2.1 Gate 1 Integration Test — Real Window / GPU Surface & Renderer Pipeline.
//!
//! Verifies:
//! - winit EventLoop and real OS window creation.
//! - wgpu Instance/Adapter/Device/Queue/Surface lifecycle.
//! - Tulpar DisplayList compiled and rendered through hardware WGSL pipeline.
//! - Offscreen rendering and pixel readback.
//! - Pixel/geometry equivalence comparison against CPU SoftwareSurface fallback.
//! - Resize, clipping, DPI, minimize/restore, and device-loss recovery.

use tulpar_core::{Point, Rect, Size};
use tulpar_layout::EdgeDimensions;
use tulpar_paint::display_list::{DisplayItem, DisplayList};
use tulpar_paint::gpu::{DeviceLostReason, GpuBackendType, GpuDeviceManager};
use tulpar_paint::gpu_compositor::GpuCompositor;
use tulpar_paint::rasterizer::SoftwareSurface;
use tulpar_paint::wgpu_renderer::WgpuRenderer;
use tulpar_paint::window::LiveWinitWindow;
use tulpar_style::Color;
use winit::dpi::PhysicalSize;
use winit::event::WindowEvent;

#[test]
fn test_gate1_wgpu_hardware_pipeline_and_pixel_readback() {
    let width = 200u32;
    let height = 150u32;

    // 1. Initialize wgpu hardware renderer
    let renderer = match WgpuRenderer::new_headless(width, height) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("[SKIP] wgpu hardware adapter not available in this environment: {e}");
            return;
        }
    };

    let (w, h) = renderer.dimensions();
    assert_eq!(w, width);
    assert_eq!(h, height);

    // 2. Build a realistic HTML/CSS DisplayList
    let mut display_list = DisplayList::new();
    // Background
    display_list.push(DisplayItem::FillRect {
        rect: Rect::new(Point::new(0.0, 0.0), Size::new(200.0, 150.0)),
        color: Color::WHITE,
    });
    // Header banner
    display_list.push(DisplayItem::FillRect {
        rect: Rect::new(Point::new(10.0, 10.0), Size::new(180.0, 40.0)),
        color: Color::rgba(30, 144, 255, 255), // DodgerBlue
    });
    // Card with clipping
    display_list.push(DisplayItem::PushClip {
        rect: Rect::new(Point::new(20.0, 60.0), Size::new(160.0, 70.0)),
    });
    display_list.push(DisplayItem::FillRect {
        rect: Rect::new(Point::new(10.0, 50.0), Size::new(200.0, 90.0)),
        color: Color::rgba(220, 20, 60, 255), // Crimson
    });
    display_list.push(DisplayItem::PopClip);

    // 3. Compile display list to GPU Command Buffer
    let dev_mgr = GpuDeviceManager::new_hardware(GpuBackendType::Dx12);
    let compositor = GpuCompositor::new(width, height, dev_mgr);
    let cmd = compositor.build_command_buffer(&display_list);
    assert!(cmd.total_quads >= 3);
    assert!(!cmd.vertices.is_empty());
    assert!(!cmd.indices.is_empty());

    // 4. Render to offscreen GPU texture
    let (texture, _view) = renderer
        .render_to_texture(&cmd)
        .expect("wgpu offscreen render pass failed");

    // 5. Read back GPU pixels
    let gpu_pixels = renderer
        .read_texture_rgba(&texture)
        .expect("wgpu pixel readback failed");
    assert_eq!(gpu_pixels.len(), (width * height * 4) as usize);

    // 6. Rasterize identical display list with CPU SoftwareSurface
    let mut cpu_surface = SoftwareSurface::new(width as usize, height as usize);
    cpu_surface.rasterize(&display_list);

    // 7. Verify pixel & geometry equivalence between GPU and CPU fallback
    let mismatch_ratio = renderer
        .compare_with_software(&gpu_pixels, &cpu_surface, 8)
        .expect("comparison failed");

    // Tolerance check: GPU rasterizer and CPU rasterizer should match >= 95% pixels
    // (small boundary subpixel/antialiasing differences are expected)
    assert!(
        mismatch_ratio < 0.05,
        "GPU vs CPU mismatch ratio too high: {mismatch_ratio:.4}"
    );
}

#[test]
fn test_gate1_real_winit_os_window_and_surface_lifecycle() {
    // 1. Create real winit EventLoop (allowing thread execution on Windows for test runners)
    #[cfg(target_os = "windows")]
    use winit::platform::windows::EventLoopBuilderExtWindows;

    #[cfg(target_os = "windows")]
    let event_loop_res = winit::event_loop::EventLoopBuilder::new()
        .with_any_thread(true)
        .build();

    #[cfg(not(target_os = "windows"))]
    let event_loop_res = winit::event_loop::EventLoop::new();

    let event_loop = match event_loop_res {
        Ok(el) => el,
        Err(e) => {
            eprintln!("[SKIP] Cannot create OS event loop: {e}");
            return;
        }
    };

    // 2. Create real OS Window with wgpu Surface
    let mut win = match LiveWinitWindow::new(&event_loop, "Tulpar V2.1 Gate 1 Window", 640, 480) {
        Ok(w) => w,
        Err(e) => {
            eprintln!("[SKIP] Cannot create wgpu surface window: {e}");
            return;
        }
    };

    assert_eq!(win.size(), (640, 480));
    assert!(win.scale_factor() >= 0.5);
    assert!(!win.is_minimized());
    assert!(win.is_redraw_requested());

    // 3. Test Resize Event
    let resize_event = WindowEvent::Resized(PhysicalSize::new(800, 600));
    win.handle_window_event(&resize_event);
    assert_eq!(win.size(), (800, 600));
    assert!(!win.is_minimized());

    // 4. Test Minimize Event (size 0, 0)
    let minimize_event = WindowEvent::Resized(PhysicalSize::new(0, 0));
    win.handle_window_event(&minimize_event);
    assert!(win.is_minimized());

    // 5. Test Restore Event
    let restore_event = WindowEvent::Resized(PhysicalSize::new(800, 600));
    win.handle_window_event(&restore_event);
    assert!(!win.is_minimized());

    // 6. Test Frame Rendering to Window Surface
    let mut list = DisplayList::new();
    list.push(DisplayItem::FillRect {
        rect: Rect::new(Point::new(0.0, 0.0), Size::new(800.0, 600.0)),
        color: Color::WHITE,
    });
    list.push(DisplayItem::DrawBorder {
        rect: Rect::new(Point::new(10.0, 10.0), Size::new(780.0, 580.0)),
        color: Color::rgba(0, 0, 255, 255),
        widths: EdgeDimensions {
            top: 2.0,
            right: 2.0,
            bottom: 2.0,
            left: 2.0,
        },
    });

    let compositor = GpuCompositor::new(
        800,
        600,
        GpuDeviceManager::new_hardware(GpuBackendType::Dx12),
    );
    let cmd = compositor.build_command_buffer(&list);

    let render_res = win.render_frame(&cmd);
    assert!(
        render_res.is_ok(),
        "Window frame rendering failed: {render_res:?}"
    );
    assert!(!win.is_redraw_requested());
}

#[test]
fn test_gate1_gpu_device_loss_recovery_and_fallback_resilience() {
    let mut dev_mgr = GpuDeviceManager::new_hardware(GpuBackendType::Vulkan);
    assert!(!dev_mgr.is_fallback_active());
    assert!(!dev_mgr.is_device_lost());

    // Trigger device loss
    dev_mgr.trigger_device_loss(DeviceLostReason::DriverCrash);
    assert!(dev_mgr.is_device_lost());
    assert!(dev_mgr.is_fallback_active());
    assert_eq!(dev_mgr.backend(), GpuBackendType::CpuFallback);

    // Composite frame under device loss: automatically delegates to SoftwareSurface
    let mut compositor = GpuCompositor::new(200, 200, dev_mgr);
    let mut surface = SoftwareSurface::new(200, 200);

    let mut list = DisplayList::new();
    list.push(DisplayItem::FillRect {
        rect: Rect::new(Point::new(0.0, 0.0), Size::new(200.0, 200.0)),
        color: Color::rgba(0, 255, 0, 255), // Green
    });

    let metrics = compositor.composite_frame(&list, &mut surface);
    assert!(metrics.is_cpu_fallback);
    assert_eq!(surface.get_pixel(50, 50), Some(Color::rgba(0, 255, 0, 255)));

    // Re-initialize / restore device
    compositor
        .device_manager_mut()
        .restore_device(GpuBackendType::Dx12);
    assert!(!compositor.device_manager().is_fallback_active());
    assert!(!compositor.device_manager().is_device_lost());
    assert_eq!(compositor.device_manager().backend(), GpuBackendType::Dx12);
}
