//! Real OS Window Integration via winit (V2.1 Gate 1).
//!
//! Provides production-grade windowing support:
//! - Window creation via winit EventLoop and WindowBuilder.
//! - DPI scale factor querying and dynamic resizing.
//! - Integration with wgpu::Surface and lifecycle event handling (resize, redraw, minimize/restore).

use crate::wgpu_renderer::{WgpuError, WgpuRenderer};
use std::sync::Arc;
use winit::dpi::PhysicalSize;
use winit::event::WindowEvent;
use winit::event_loop::EventLoopWindowTarget;
use winit::window::{Window, WindowBuilder, WindowId};

/// Real desktop OS platform window backed by winit and hardware wgpu surface.
pub struct LiveWinitWindow {
    window: Arc<Window>,
    renderer: WgpuRenderer,
    surface: wgpu::Surface<'static>,
    width: u32,
    height: u32,
    scale_factor: f64,
    is_minimized: bool,
    redraw_requested: bool,
}

impl LiveWinitWindow {
    /// Creates a new real OS window and binds a hardware wgpu surface pipeline.
    pub fn new<T>(
        event_loop: &EventLoopWindowTarget<T>,
        title: &str,
        width: u32,
        height: u32,
    ) -> Result<Self, WgpuError> {
        let win = WindowBuilder::new()
            .with_title(title)
            .with_inner_size(PhysicalSize::new(width, height))
            .with_visible(false) // Start hidden for tests / explicit show
            .build(event_loop)
            .map_err(|e| WgpuError::SurfaceError(format!("Failed to create OS window: {e}")))?;

        let window = Arc::new(win);
        let scale_factor = window.scale_factor();
        let size = window.inner_size();
        let eff_w = size.width.max(1);
        let eff_h = size.height.max(1);

        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::all(),
            ..Default::default()
        });

        let surface = instance
            .create_surface(window.clone())
            .map_err(|e| WgpuError::SurfaceError(format!("Surface creation failed: {e}")))?;

        let renderer = WgpuRenderer::new_with_surface(instance, &surface, eff_w, eff_h)?;

        Ok(Self {
            window,
            renderer,
            surface,
            width: eff_w,
            height: eff_h,
            scale_factor,
            is_minimized: false,
            redraw_requested: true,
        })
    }

    pub fn window(&self) -> &Arc<Window> {
        &self.window
    }

    pub fn id(&self) -> WindowId {
        self.window.id()
    }

    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    pub fn scale_factor(&self) -> f64 {
        self.scale_factor
    }

    pub fn is_minimized(&self) -> bool {
        self.is_minimized
    }

    pub fn is_redraw_requested(&self) -> bool {
        self.redraw_requested
    }

    pub fn request_redraw(&mut self) {
        self.redraw_requested = true;
        self.window.request_redraw();
    }

    pub fn clear_redraw_request(&mut self) {
        self.redraw_requested = false;
    }

    pub fn set_visible(&self, visible: bool) {
        self.window.set_visible(visible);
    }

    /// Handles a winit WindowEvent, updating geometry, scale, and minimization state.
    pub fn handle_window_event(&mut self, event: &WindowEvent) {
        match event {
            WindowEvent::Resized(new_size) => {
                if new_size.width > 0 && new_size.height > 0 {
                    self.is_minimized = false;
                    self.width = new_size.width;
                    self.height = new_size.height;
                    self.renderer
                        .resize(self.width, self.height, Some(&self.surface));
                    self.redraw_requested = true;
                } else {
                    self.is_minimized = true;
                }
            }
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                self.scale_factor = *scale_factor;
                let cur_size = self.window.inner_size();
                self.width = cur_size.width.max(1);
                self.height = cur_size.height.max(1);
                self.renderer
                    .resize(self.width, self.height, Some(&self.surface));
                self.redraw_requested = true;
            }
            WindowEvent::RedrawRequested => {
                self.redraw_requested = true;
            }
            _ => {}
        }
    }

    /// Renders a display list command buffer to the OS window surface.
    pub fn render_frame(
        &mut self,
        cmd: &crate::gpu_compositor::GpuCommandBuffer,
    ) -> Result<(), WgpuError> {
        if self.is_minimized {
            return Ok(()); // Skip presenting to minimized surface
        }
        self.renderer.render_to_surface(&self.surface, cmd)?;
        self.redraw_requested = false;
        Ok(())
    }

    pub fn renderer(&self) -> &WgpuRenderer {
        &self.renderer
    }

    pub fn renderer_mut(&mut self) -> &mut WgpuRenderer {
        &mut self.renderer
    }
}
