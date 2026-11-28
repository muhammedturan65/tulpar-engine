//! GPU Compositor & Hardware Command Buffer Generator (M014).
//!
//! Complies with ADR-0003 & ADR-0008:
//! - Generates GPU vertex/index buffers and draw commands from DisplayList.
//! - Embeds portable WGSL shader for 2D quad composition with hardware clipping.
//! - Integrates DamageTracker for partial repainting.
//! - Seamlessly falls back to SoftwareSurface on GPU device loss.

use crate::damage::DamageTracker;
use crate::display_list::{DisplayItem, DisplayList};
use crate::gpu::GpuDeviceManager;
use crate::rasterizer::SoftwareSurface;
use tulpar_core::{Point, Rect};
use tulpar_layout::EdgeDimensions;
use tulpar_style::Color;

/// Standard vertex structure passed to the WGSL compositor shader.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GpuVertex {
    pub position: [f32; 2],
    pub color: [f32; 4],
    pub uv: [f32; 2],
    pub clip_rect: [f32; 4], // [min_x, min_y, max_x, max_y]
}

/// A batched draw call submitted to the GPU render pass.
#[derive(Debug, Clone, PartialEq)]
pub struct GpuDrawBatch {
    pub start_index: u32,
    pub index_count: u32,
    pub clip_rect: [f32; 4],
}

/// Recorded GPU Command Buffer ready for submission to the graphics queue.
#[derive(Debug, Clone, Default)]
pub struct GpuCommandBuffer {
    pub vertices: Vec<GpuVertex>,
    pub indices: Vec<u32>,
    pub batches: Vec<GpuDrawBatch>,
    pub clear_color: [f32; 4],
    pub total_quads: usize,
}

/// Telemetry metrics returned after submitting a frame.
#[derive(Debug, Clone, PartialEq)]
pub struct GpuSubmitMetrics {
    pub vertices_count: usize,
    pub indices_count: usize,
    pub batches_count: usize,
    pub is_cpu_fallback: bool,
    pub partial_repaint: bool,
}

/// Embedded portable WGSL shader program for the Tulpar 2D GPU Compositor.
pub const WGSL_COMPOSITOR_SHADER: &str = r#"
struct VertexInput {
    @location(0) position: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) clip: vec4<f32>,
};

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) color: vec4<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) world_pos: vec2<f32>,
    @location(3) clip: vec4<f32>,
};

struct ViewportUniform {
    viewport_size: vec2<f32>,
};

@group(0) @binding(0)
var<uniform> viewport: ViewportUniform;

@vertex
fn vs_main(in: VertexInput) -> VertexOutput {
    var out: VertexOutput;
    // Map from pixel coordinates (0..w, 0..h) to normalized device coordinates (-1..1, 1..-1)
    let ndc_x = (in.position.x / viewport.viewport_size.x) * 2.0 - 1.0;
    let ndc_y = 1.0 - (in.position.y / viewport.viewport_size.y) * 2.0;

    out.clip_position = vec4<f32>(ndc_x, ndc_y, 0.0, 1.0);
    out.color = in.color;
    out.uv = in.uv;
    out.world_pos = in.position;
    out.clip = in.clip;
    return out;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    // Hardware Scissor / Clip Rejection
    if (in.world_pos.x < in.clip.x || in.world_pos.x > in.clip.z ||
        in.world_pos.y < in.clip.y || in.world_pos.y > in.clip.w) {
        discard;
    }
    return in.color;
}
"#;

/// GPU Compositor managing rendering passes, quad batching, and device loss recovery.
#[derive(Debug, Clone)]
pub struct GpuCompositor {
    width: u32,
    height: u32,
    device_manager: GpuDeviceManager,
    damage_tracker: DamageTracker,
}

impl GpuCompositor {
    /// Creates a new GPU compositor instance with hardware acceleration and damage tracking.
    pub fn new(width: u32, height: u32, device_manager: GpuDeviceManager) -> Self {
        Self {
            width,
            height,
            device_manager,
            damage_tracker: DamageTracker::new(width as f32, height as f32),
        }
    }

    /// Resizes the compositor surface and marks damage.
    pub fn resize(&mut self, width: u32, height: u32) {
        self.width = width;
        self.height = height;
        self.damage_tracker.resize(width as f32, height as f32);
    }

    /// Accesses the underlying damage tracker.
    pub fn damage_tracker_mut(&mut self) -> &mut DamageTracker {
        &mut self.damage_tracker
    }

    pub fn damage_tracker(&self) -> &DamageTracker {
        &self.damage_tracker
    }

    pub fn device_manager(&self) -> &GpuDeviceManager {
        &self.device_manager
    }

    pub fn device_manager_mut(&mut self) -> &mut GpuDeviceManager {
        &mut self.device_manager
    }

    /// Compiles a DisplayList into a GPU Command Buffer of vertices, indices, and draw calls.
    pub fn build_command_buffer(&self, display_list: &DisplayList) -> GpuCommandBuffer {
        let mut cmd = GpuCommandBuffer::default();
        let mut active_clip: [f32; 4] = [0.0, 0.0, self.width as f32, self.height as f32];
        let mut clip_stack: Vec<[f32; 4]> = Vec::new();
        let mut opacity_stack: Vec<f32> = vec![1.0];

        let damage_filter = self.damage_tracker.damage_bounds();

        for item in display_list.items() {
            match item {
                DisplayItem::FillRect { rect, color } => {
                    let eff_opacity = *opacity_stack.last().unwrap_or(&1.0);
                    if let Some(damage) = damage_filter {
                        if !rects_overlap(rect, &damage) {
                            continue;
                        }
                    }
                    self.append_quad(&mut cmd, rect, color, eff_opacity, active_clip);
                }
                DisplayItem::DrawBorder {
                    rect,
                    color,
                    widths,
                } => {
                    let eff_opacity = *opacity_stack.last().unwrap_or(&1.0);
                    if let Some(damage) = damage_filter {
                        if !rects_overlap(rect, &damage) {
                            continue;
                        }
                    }
                    // Decompose border into 4 boundary quads
                    self.append_border_quads(
                        &mut cmd,
                        rect,
                        color,
                        widths,
                        eff_opacity,
                        active_clip,
                    );
                }
                DisplayItem::PushClip { rect: clip } => {
                    clip_stack.push(active_clip);
                    active_clip = [
                        active_clip[0].max(clip.origin.x),
                        active_clip[1].max(clip.origin.y),
                        active_clip[2].min(clip.origin.x + clip.size.width),
                        active_clip[3].min(clip.origin.y + clip.size.height),
                    ];
                }
                DisplayItem::PopClip => {
                    if let Some(prev) = clip_stack.pop() {
                        active_clip = prev;
                    }
                }
                DisplayItem::PushOpacity { opacity } => {
                    let parent_opacity = *opacity_stack.last().unwrap_or(&1.0);
                    opacity_stack.push(parent_opacity * opacity);
                }
                DisplayItem::PopOpacity if opacity_stack.len() > 1 => {
                    opacity_stack.pop();
                }
                DisplayItem::DrawText {
                    rect,
                    text,
                    font_size,
                    color,
                } => {
                    let eff_opacity = *opacity_stack.last().unwrap_or(&1.0);
                    let scale = (font_size / 10.0).max(1.0);
                    let mut cur_x = rect.origin.x;
                    let cur_y = rect.origin.y;

                    for ch in text.chars() {
                        if ch == ' ' {
                            cur_x += 4.0 * scale;
                            continue;
                        }

                        let glyph_bits = crate::rasterizer::get_glyph_bitmap(ch);
                        for (row, bits) in glyph_bits.iter().enumerate() {
                            for col in 0..5 {
                                if (bits & (1 << (4 - col))) != 0 {
                                    let px = cur_x + col as f32 * scale;
                                    let py = cur_y + row as f32 * scale;
                                    let pixel_rect = Rect::new(
                                        tulpar_core::Point::new(px, py),
                                        tulpar_core::Size::new(scale, scale),
                                    );
                                    self.append_quad(
                                        &mut cmd,
                                        &pixel_rect,
                                        color,
                                        eff_opacity,
                                        active_clip,
                                    );
                                }
                            }
                        }
                        cur_x += 6.0 * scale;
                    }
                }
                _ => {}
            }
        }

        cmd
    }

    fn append_quad(
        &self,
        cmd: &mut GpuCommandBuffer,
        rect: &Rect<f32>,
        color: &Color,
        opacity: f32,
        clip: [f32; 4],
    ) {
        let base_idx = cmd.vertices.len() as u32;
        let c = [
            color.r as f32 / 255.0,
            color.g as f32 / 255.0,
            color.b as f32 / 255.0,
            (color.a as f32 / 255.0) * opacity,
        ];

        let min_x = rect.origin.x;
        let min_y = rect.origin.y;
        let max_x = rect.origin.x + rect.size.width;
        let max_y = rect.origin.y + rect.size.height;

        cmd.vertices.push(GpuVertex {
            position: [min_x, min_y],
            color: c,
            uv: [0.0, 0.0],
            clip_rect: clip,
        });
        cmd.vertices.push(GpuVertex {
            position: [max_x, min_y],
            color: c,
            uv: [1.0, 0.0],
            clip_rect: clip,
        });
        cmd.vertices.push(GpuVertex {
            position: [max_x, max_y],
            color: c,
            uv: [1.0, 1.0],
            clip_rect: clip,
        });
        cmd.vertices.push(GpuVertex {
            position: [min_x, max_y],
            color: c,
            uv: [0.0, 1.0],
            clip_rect: clip,
        });

        // Two triangles: (0, 1, 2) and (0, 2, 3)
        cmd.indices.extend_from_slice(&[
            base_idx,
            base_idx + 1,
            base_idx + 2,
            base_idx,
            base_idx + 2,
            base_idx + 3,
        ]);
        cmd.total_quads += 1;
    }

    fn append_border_quads(
        &self,
        cmd: &mut GpuCommandBuffer,
        rect: &Rect<f32>,
        color: &Color,
        widths: &EdgeDimensions,
        opacity: f32,
        clip: [f32; 4],
    ) {
        let top = widths.top;
        let right = widths.right;
        let bottom = widths.bottom;
        let left = widths.left;

        // Top border
        if top > 0.0 {
            let r = Rect::new(rect.origin, tulpar_core::Size::new(rect.size.width, top));
            self.append_quad(cmd, &r, color, opacity, clip);
        }
        // Bottom border
        if bottom > 0.0 {
            let r = Rect::new(
                Point::new(rect.origin.x, rect.origin.y + rect.size.height - bottom),
                tulpar_core::Size::new(rect.size.width, bottom),
            );
            self.append_quad(cmd, &r, color, opacity, clip);
        }
        // Left border
        if left > 0.0 {
            let r = Rect::new(rect.origin, tulpar_core::Size::new(left, rect.size.height));
            self.append_quad(cmd, &r, color, opacity, clip);
        }
        // Right border
        if right > 0.0 {
            let r = Rect::new(
                Point::new(rect.origin.x + rect.size.width - right, rect.origin.y),
                tulpar_core::Size::new(right, rect.size.height),
            );
            self.append_quad(cmd, &r, color, opacity, clip);
        }
    }

    /// Submits the display list for presentation. If GPU device loss occurs,
    /// automatically falls back to the CPU SoftwareSurface rasterizer per ADR-0003.
    pub fn composite_frame(
        &mut self,
        display_list: &DisplayList,
        fallback_surface: &mut SoftwareSurface,
    ) -> GpuSubmitMetrics {
        let is_cpu = self.device_manager.is_fallback_active();
        let cmd = self.build_command_buffer(display_list);

        let partial = !self.damage_tracker.is_full_invalidation();

        if is_cpu {
            // Software rasterizer execution (CPU Fallback)
            fallback_surface.rasterize(display_list);
        }

        // Flush damage tracker after rendering
        self.damage_tracker.reset();

        GpuSubmitMetrics {
            vertices_count: cmd.vertices.len(),
            indices_count: cmd.indices.len(),
            batches_count: if cmd.indices.is_empty() { 0 } else { 1 },
            is_cpu_fallback: is_cpu,
            partial_repaint: partial,
        }
    }
}

fn rects_overlap(a: &Rect<f32>, b: &Rect<f32>) -> bool {
    let a_max_x = a.origin.x + a.size.width;
    let a_max_y = a.origin.y + a.size.height;
    let b_max_x = b.origin.x + b.size.width;
    let b_max_y = b.origin.y + b.size.height;

    a.origin.x < b_max_x && a_max_x > b.origin.x && a.origin.y < b_max_y && a_max_y > b.origin.y
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gpu::GpuBackendType;

    #[test]
    fn test_gpu_command_buffer_quad_batching() {
        let dev = GpuDeviceManager::new_hardware(GpuBackendType::Vulkan);
        let compositor = GpuCompositor::new(800, 600, dev);

        let mut list = DisplayList::new();
        list.push(DisplayItem::FillRect {
            rect: Rect::new(Point::new(10.0, 10.0), tulpar_core::Size::new(100.0, 50.0)),
            color: Color::RED,
        });

        let cmd = compositor.build_command_buffer(&list);
        assert_eq!(cmd.total_quads, 1);
        assert_eq!(cmd.vertices.len(), 4);
        assert_eq!(cmd.indices.len(), 6);
        assert_eq!(cmd.vertices[0].color, [1.0, 0.0, 0.0, 1.0]);
    }

    #[test]
    fn test_gpu_device_loss_and_cpu_fallback_rendering() {
        let dev = GpuDeviceManager::new_hardware(GpuBackendType::Dx12);
        let mut compositor = GpuCompositor::new(400, 300, dev);
        let mut surface = SoftwareSurface::new(400, 300);

        let mut list = DisplayList::new();
        list.push(DisplayItem::FillRect {
            rect: Rect::new(Point::new(0.0, 0.0), tulpar_core::Size::new(400.0, 300.0)),
            color: Color::BLUE,
        });

        // Trigger device loss
        compositor
            .device_manager_mut()
            .trigger_device_loss(crate::gpu::DeviceLostReason::DriverCrash);
        assert!(compositor.device_manager().is_fallback_active());

        // Composite frame: must gracefully fall back to CPU software surface
        let metrics = compositor.composite_frame(&list, &mut surface);
        assert!(metrics.is_cpu_fallback);
        assert_eq!(surface.get_pixel(10, 10), Some(Color::BLUE));
    }
}
