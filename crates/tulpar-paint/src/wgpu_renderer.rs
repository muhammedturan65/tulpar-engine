//! Real wgpu Hardware Renderer and Presentation Pipeline (V2.1 Gate 1).
//!
//! Provides production-grade wgpu rendering pipeline:
//! - Hardware Instance, Adapter, Device, Queue initialization with CPU software fallback.
//! - WGSL shader pipeline compilation and vertex/index buffer management.
//! - Surface configuration, resize, acquire, present, and surface loss/outdated handling.
//! - Offscreen rendering and GPU pixel readback for CPU fallback equivalence comparison.

use crate::gpu_compositor::{GpuCommandBuffer, GpuVertex, WGSL_COMPOSITOR_SHADER};
use crate::rasterizer::SoftwareSurface;
use std::fmt;

#[derive(Debug)]
pub enum WgpuError {
    AdapterUnavailable(String),
    DeviceRequestFailed(String),
    SurfaceError(String),
    BufferMapFailed(String),
    InvalidDimensions,
}

impl fmt::Display for WgpuError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AdapterUnavailable(msg) => write!(f, "wgpu adapter unavailable: {msg}"),
            Self::DeviceRequestFailed(msg) => write!(f, "wgpu device request failed: {msg}"),
            Self::SurfaceError(msg) => write!(f, "wgpu surface error: {msg}"),
            Self::BufferMapFailed(msg) => write!(f, "wgpu buffer map failed: {msg}"),
            Self::InvalidDimensions => write!(f, "invalid viewport dimensions"),
        }
    }
}

impl std::error::Error for WgpuError {}

/// Hardware wgpu Renderer for Tulpar Compositor.
pub struct WgpuRenderer {
    instance: wgpu::Instance,
    adapter: wgpu::Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
    render_pipeline: wgpu::RenderPipeline,
    viewport_buffer: wgpu::Buffer,
    viewport_bind_group: wgpu::BindGroup,
    format: wgpu::TextureFormat,
    width: u32,
    height: u32,
}

impl fmt::Debug for WgpuRenderer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WgpuRenderer")
            .field("width", &self.width)
            .field("height", &self.height)
            .field("format", &self.format)
            .field("adapter_info", &self.adapter.get_info())
            .finish()
    }
}

impl WgpuRenderer {
    /// Creates a headless wgpu renderer (for offscreen rendering, CI, and pixel testing).
    pub fn new_headless(width: u32, height: u32) -> Result<Self, WgpuError> {
        if width == 0 || height == 0 {
            return Err(WgpuError::InvalidDimensions);
        }

        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::all(),
            ..Default::default()
        });

        let adapter = futures_lite::future::block_on(instance.request_adapter(
            &wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: None,
                force_fallback_adapter: false,
            },
        ))
        .or_else(|| {
            // Try fallback adapter if high performance hardware is not detected
            futures_lite::future::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::LowPower,
                compatible_surface: None,
                force_fallback_adapter: true,
            }))
        })
        .ok_or_else(|| WgpuError::AdapterUnavailable("No suitable wgpu adapter found".into()))?;

        let (device, queue) = futures_lite::future::block_on(adapter.request_device(
            &wgpu::DeviceDescriptor {
                label: Some("Tulpar-Wgpu-Device"),
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits::default(),
            },
            None,
        ))
        .map_err(|e| WgpuError::DeviceRequestFailed(e.to_string()))?;

        let format = wgpu::TextureFormat::Rgba8Unorm;
        let (pipeline, viewport_buffer, viewport_bind_group) =
            Self::create_pipeline_resources(&device, format, width, height)?;

        Ok(Self {
            instance,
            adapter,
            device,
            queue,
            render_pipeline: pipeline,
            viewport_buffer,
            viewport_bind_group,
            format,
            width,
            height,
        })
    }

    /// Creates a wgpu renderer attached to a window surface.
    pub fn new_with_surface(
        instance: wgpu::Instance,
        surface: &wgpu::Surface<'_>,
        width: u32,
        height: u32,
    ) -> Result<Self, WgpuError> {
        if width == 0 || height == 0 {
            return Err(WgpuError::InvalidDimensions);
        }

        let adapter = futures_lite::future::block_on(instance.request_adapter(
            &wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: Some(surface),
                force_fallback_adapter: false,
            },
        ))
        .or_else(|| {
            futures_lite::future::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::LowPower,
                compatible_surface: Some(surface),
                force_fallback_adapter: true,
            }))
        })
        .ok_or_else(|| {
            WgpuError::AdapterUnavailable("No surface-compatible wgpu adapter found".into())
        })?;

        let (device, queue) = futures_lite::future::block_on(adapter.request_device(
            &wgpu::DeviceDescriptor {
                label: Some("Tulpar-Wgpu-Surface-Device"),
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits::default(),
            },
            None,
        ))
        .map_err(|e| WgpuError::DeviceRequestFailed(e.to_string()))?;

        let caps = surface.get_capabilities(&adapter);
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| f.is_srgb())
            .unwrap_or(caps.formats[0]);

        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width,
            height,
            present_mode: wgpu::PresentMode::Fifo,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&device, &config);

        let (pipeline, viewport_buffer, viewport_bind_group) =
            Self::create_pipeline_resources(&device, format, width, height)?;

        Ok(Self {
            instance,
            adapter,
            device,
            queue,
            render_pipeline: pipeline,
            viewport_buffer,
            viewport_bind_group,
            format,
            width,
            height,
        })
    }

    fn create_pipeline_resources(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        width: u32,
        height: u32,
    ) -> Result<(wgpu::RenderPipeline, wgpu::Buffer, wgpu::BindGroup), WgpuError> {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Tulpar-Compositor-Shader"),
            source: wgpu::ShaderSource::Wgsl(WGSL_COMPOSITOR_SHADER.into()),
        });

        // Viewport uniform buffer (size: vec2<f32> padded to 16 bytes for std140 / WGSL)
        let viewport_data: [f32; 4] = [width as f32, height as f32, 0.0, 0.0];
        let viewport_bytes: &[u8] = bytemuck_cast_slice(&viewport_data);

        use wgpu::util::DeviceExt;
        let viewport_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Tulpar-Viewport-Uniform"),
            contents: viewport_bytes,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Tulpar-Compositor-BindGroupLayout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });

        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Tulpar-Compositor-BindGroup"),
            layout: &bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: viewport_buffer.as_entire_binding(),
            }],
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Tulpar-PipelineLayout"),
            bind_group_layouts: &[&bind_group_layout],
            push_constant_ranges: &[],
        });

        let vertex_buffer_layout = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<GpuVertex>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &[
                wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32x2,
                    offset: 0,
                    shader_location: 0,
                },
                wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32x4,
                    offset: 8,
                    shader_location: 1,
                },
                wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32x2,
                    offset: 24,
                    shader_location: 2,
                },
                wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32x4,
                    offset: 32,
                    shader_location: 3,
                },
            ],
        };

        let render_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Tulpar-RenderPipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: "vs_main",
                buffers: &[vertex_buffer_layout],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: "fs_main",
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: None,
                polygon_mode: wgpu::PolygonMode::Fill,
                unclipped_depth: false,
                conservative: false,
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
        });

        Ok((render_pipeline, viewport_buffer, bind_group))
    }

    pub fn instance(&self) -> &wgpu::Instance {
        &self.instance
    }

    pub fn adapter(&self) -> &wgpu::Adapter {
        &self.adapter
    }

    pub fn device(&self) -> &wgpu::Device {
        &self.device
    }

    pub fn queue(&self) -> &wgpu::Queue {
        &self.queue
    }

    pub fn dimensions(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// Resizes the viewport and updates uniform buffer.
    pub fn resize(&mut self, width: u32, height: u32, surface: Option<&wgpu::Surface<'_>>) {
        if width == 0 || height == 0 {
            return;
        }
        self.width = width;
        self.height = height;

        let viewport_data: [f32; 4] = [width as f32, height as f32, 0.0, 0.0];
        let viewport_bytes: &[u8] = bytemuck_cast_slice(&viewport_data);
        self.queue
            .write_buffer(&self.viewport_buffer, 0, viewport_bytes);

        if let Some(surf) = surface {
            let config = wgpu::SurfaceConfiguration {
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                format: self.format,
                width,
                height,
                present_mode: wgpu::PresentMode::Fifo,
                alpha_mode: wgpu::CompositeAlphaMode::Auto,
                view_formats: vec![],
                desired_maximum_frame_latency: 2,
            };
            surf.configure(&self.device, &config);
        }
    }

    /// Renders a GPU command buffer into an offscreen render target.
    pub fn render_to_texture(
        &self,
        cmd: &GpuCommandBuffer,
    ) -> Result<(wgpu::Texture, wgpu::TextureView), WgpuError> {
        let texture_desc = wgpu::TextureDescriptor {
            label: Some("Tulpar-Offscreen-Target"),
            size: wgpu::Extent3d {
                width: self.width,
                height: self.height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        };
        let texture = self.device.create_texture(&texture_desc);
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());

        self.execute_render_pass(&view, cmd)?;

        Ok((texture, view))
    }

    /// Renders a GPU command buffer directly to the window surface and presents the frame.
    pub fn render_to_surface(
        &self,
        surface: &wgpu::Surface<'_>,
        cmd: &GpuCommandBuffer,
    ) -> Result<(), WgpuError> {
        let output = match surface.get_current_texture() {
            Ok(frame) => frame,
            Err(wgpu::SurfaceError::Lost) => {
                let config = wgpu::SurfaceConfiguration {
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                    format: self.format,
                    width: self.width,
                    height: self.height,
                    present_mode: wgpu::PresentMode::Fifo,
                    alpha_mode: wgpu::CompositeAlphaMode::Auto,
                    view_formats: vec![],
                    desired_maximum_frame_latency: 2,
                };
                surface.configure(&self.device, &config);
                surface
                    .get_current_texture()
                    .map_err(|e| WgpuError::SurfaceError(format!("Surface lost recovery: {e:?}")))?
            }
            Err(wgpu::SurfaceError::Outdated) => {
                let config = wgpu::SurfaceConfiguration {
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                    format: self.format,
                    width: self.width,
                    height: self.height,
                    present_mode: wgpu::PresentMode::Fifo,
                    alpha_mode: wgpu::CompositeAlphaMode::Auto,
                    view_formats: vec![],
                    desired_maximum_frame_latency: 2,
                };
                surface.configure(&self.device, &config);
                surface.get_current_texture().map_err(|e| {
                    WgpuError::SurfaceError(format!("Surface outdated recovery: {e:?}"))
                })?
            }
            Err(e) => return Err(WgpuError::SurfaceError(format!("{e:?}"))),
        };

        let view = output
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        self.execute_render_pass(&view, cmd)?;
        output.present();

        Ok(())
    }

    fn execute_render_pass(
        &self,
        view: &wgpu::TextureView,
        cmd: &GpuCommandBuffer,
    ) -> Result<(), WgpuError> {
        use wgpu::util::DeviceExt;

        let vertex_buf = if !cmd.vertices.is_empty() {
            let vertex_bytes: &[u8] = bytemuck_cast_slice(&cmd.vertices);
            Some(
                self.device
                    .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some("Tulpar-Dynamic-Vertices"),
                        contents: vertex_bytes,
                        usage: wgpu::BufferUsages::VERTEX,
                    }),
            )
        } else {
            None
        };

        let index_buf = if !cmd.indices.is_empty() {
            let index_bytes: &[u8] = bytemuck_cast_slice(&cmd.indices);
            Some(
                self.device
                    .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some("Tulpar-Dynamic-Indices"),
                        contents: index_bytes,
                        usage: wgpu::BufferUsages::INDEX,
                    }),
            )
        } else {
            None
        };

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Tulpar-Compositor-Pass-Encoder"),
            });

        {
            let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Tulpar-Main-Render-Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: cmd.clear_color[0] as f64,
                            g: cmd.clear_color[1] as f64,
                            b: cmd.clear_color[2] as f64,
                            a: cmd.clear_color[3] as f64,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });

            if let (Some(vbuf), Some(ibuf)) = (&vertex_buf, &index_buf) {
                render_pass.set_pipeline(&self.render_pipeline);
                render_pass.set_bind_group(0, &self.viewport_bind_group, &[]);
                render_pass.set_vertex_buffer(0, vbuf.slice(..));
                render_pass.set_index_buffer(ibuf.slice(..), wgpu::IndexFormat::Uint32);
                render_pass.draw_indexed(0..cmd.indices.len() as u32, 0, 0..1);
            }
        }

        self.queue.submit(Some(encoder.finish()));
        Ok(())
    }

    /// Reads back raw RGBA pixels from an offscreen texture.
    pub fn read_texture_rgba(&self, texture: &wgpu::Texture) -> Result<Vec<u8>, WgpuError> {
        let u32_size = 4u32;
        let bytes_per_pixel = 4u32;
        let unpadded_bytes_per_row = self.width * bytes_per_pixel;
        let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT; // 256
        let padded_bytes_per_row_padding = (align - unpadded_bytes_per_row % align) % align;
        let padded_bytes_per_row = unpadded_bytes_per_row + padded_bytes_per_row_padding;

        let buffer_size = (padded_bytes_per_row * self.height) as wgpu::BufferAddress;
        let output_buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Tulpar-Readback-Buffer"),
            size: buffer_size,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Tulpar-Readback-Encoder"),
            });

        encoder.copy_texture_to_buffer(
            wgpu::ImageCopyTexture {
                texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::ImageCopyBuffer {
                buffer: &output_buffer,
                layout: wgpu::ImageDataLayout {
                    offset: 0,
                    bytes_per_row: Some(padded_bytes_per_row),
                    rows_per_image: Some(self.height),
                },
            },
            wgpu::Extent3d {
                width: self.width,
                height: self.height,
                depth_or_array_layers: 1,
            },
        );

        self.queue.submit(Some(encoder.finish()));

        // Map buffer to host memory
        let buffer_slice = output_buffer.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        buffer_slice.map_async(wgpu::MapMode::Read, move |result| {
            let _ = tx.send(result);
        });

        self.device.poll(wgpu::Maintain::Wait);

        rx.recv()
            .map_err(|e| WgpuError::BufferMapFailed(format!("channel recv failed: {e}")))?
            .map_err(|e| WgpuError::BufferMapFailed(format!("map_async error: {e:?}")))?;

        let padded_data = buffer_slice.get_mapped_range();
        let mut pixels = Vec::with_capacity((self.width * self.height * u32_size) as usize);

        for chunk in padded_data.chunks(padded_bytes_per_row as usize) {
            pixels.extend_from_slice(&chunk[..unpadded_bytes_per_row as usize]);
        }

        drop(padded_data);
        output_buffer.unmap();

        Ok(pixels)
    }

    /// Compares GPU rendered RGBA pixels against CPU SoftwareSurface, returning mismatch ratio (0.0 = identical).
    pub fn compare_with_software(
        &self,
        gpu_pixels: &[u8],
        cpu_surface: &SoftwareSurface,
        pixel_tolerance: u8,
    ) -> Result<f32, String> {
        let expected_len = (self.width * self.height * 4) as usize;
        if gpu_pixels.len() != expected_len {
            return Err(format!(
                "GPU pixel buffer size mismatch: got {}, expected {}",
                gpu_pixels.len(),
                expected_len
            ));
        }

        let mut mismatched_pixels = 0usize;
        let total_pixels = (self.width * self.height) as usize;

        for y in 0..self.height {
            for x in 0..self.width {
                let idx = ((y * self.width + x) * 4) as usize;
                let gr = gpu_pixels[idx];
                let gg = gpu_pixels[idx + 1];
                let gb = gpu_pixels[idx + 2];
                let ga = gpu_pixels[idx + 3];

                let cpu_col =
                    cpu_surface
                        .get_pixel(x as usize, y as usize)
                        .unwrap_or(tulpar_style::Color {
                            r: 0,
                            g: 0,
                            b: 0,
                            a: 0,
                        });

                let dr = (gr as i16 - cpu_col.r as i16).unsigned_abs() as u8;
                let dg = (gg as i16 - cpu_col.g as i16).unsigned_abs() as u8;
                let db = (gb as i16 - cpu_col.b as i16).unsigned_abs() as u8;
                let da = (ga as i16 - cpu_col.a as i16).unsigned_abs() as u8;

                if dr > pixel_tolerance
                    || dg > pixel_tolerance
                    || db > pixel_tolerance
                    || da > pixel_tolerance
                {
                    mismatched_pixels += 1;
                }
            }
        }

        Ok(mismatched_pixels as f32 / total_pixels as f32)
    }
}

/// Helper function to cast any struct/primitive slice to byte slice without unsafe in caller.
fn bytemuck_cast_slice<T: Copy>(data: &[T]) -> &[u8] {
    let len = std::mem::size_of_val(data);
    let ptr = data.as_ptr() as *const u8;
    // SAFETY: T is Copy and we create a slice over its exact byte representation for the lifetime of data.
    unsafe { std::slice::from_raw_parts(ptr, len) }
}
