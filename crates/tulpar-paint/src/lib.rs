//! Tulpar Engine Display List, Stacking Contexts, Paint Engine, 2D Rasterizer,
//! Canvas 2D, Image Decoders, Safe SVG, and Media Pipeline (M009).

pub mod accessibility;
pub mod canvas;
pub mod color;
pub mod compositor;
pub mod damage;
pub mod display_list;
pub mod effects;
pub mod frame_scheduler;
pub mod gpu;
pub mod gpu_blocklist;
pub mod gpu_compositor;
pub mod hit_test;
pub mod image;
pub mod media;
pub mod media_surface;
pub mod painter;
pub mod rasterizer;
pub mod stacking;
pub mod svg;
pub mod webgl;
pub mod webgpu;
pub mod wgpu_renderer;
pub mod window;

pub use accessibility::{AccessibleImageDescriptor, AccessibleMediaControlDescriptor};
pub use canvas::{CanvasRenderingContext2D, CanvasState, ImageData, Matrix2D, PathCommand};
pub use color::{linear_to_srgb, srgb_to_linear, ColorSpace, HighDpiManager};
pub use compositor::{CompositorBackend, CompositorError, GpuCompositorState, SoftwareCompositor};
pub use damage::{intersect_rect, DamageTracker};
pub use display_list::{DisplayItem, DisplayList};
pub use effects::{BlendMode, FilterEffect, Matrix4x4};
pub use frame_scheduler::{FramePacingMetrics, FrameScheduler, PresentMode};
pub use gpu::{DeviceLostReason, GpuBackendType, GpuDeviceManager};
pub use gpu_blocklist::{
    BlocklistAction, BlocklistError, BlocklistRule, GpuDeviceIdentifier, GpuDiagnosticsReport,
    GpuDriverBlocklist, GpuEvaluationResult, GpuFeature,
};
pub use gpu_compositor::{
    GpuCommandBuffer, GpuCompositor, GpuDrawBatch, GpuSubmitMetrics, GpuVertex,
    WGSL_COMPOSITOR_SHADER,
};
pub use hit_test::{HitTestOptions, HitTestResult, HitTester};
pub use image::{
    apply_exif_orientation, decode_image, parse_exif_orientation, sniff_image_format,
    DecodeCancellationToken, ExifOrientation, IccProfileMetadata, ImageDecodeError, ImageFormat,
    ImageFormatEntry, ImageFormatMatrix, ImageSecurityLimits,
};
pub use media::{
    CodecLicensingTier, MediaClock, MediaCodecEntry, MediaCodecMatrix, MediaContainerFormat,
    MediaElement, NetworkState, ReadyState,
};
pub use media_surface::{D3d11WgpuSurfaceBridge, VideoSurfaceSharingMode};
pub use painter::PaintEngine;
pub use rasterizer::{SoftwareSurface, VisualDiffResult};
pub use stacking::StackingContext;
pub use svg::{SvgDocument, SvgNode, SvgPathCommand, SvgSecurityPolicy, SvgSecurityViolation};
pub use webgl::{WebGL2RenderingContext, WebGLContextAttributes, WebGLError};
pub use webgpu::{Gpu, GpuAdapter, GpuCanvasContext, GpuDevice, GpuError};
pub use wgpu_renderer::{WgpuError, WgpuRenderer};
pub use window::LiveWinitWindow;
pub use wgpu;
pub use winit;
