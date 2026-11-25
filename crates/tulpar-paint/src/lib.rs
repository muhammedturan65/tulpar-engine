//! Tulpar Engine Display List, Stacking Contexts, Paint Engine, 2D Rasterizer,
//! Canvas 2D, Image Decoders, Safe SVG, and Media Pipeline (M009).

pub mod accessibility;
pub mod canvas;
pub mod color;
pub mod compositor;
pub mod display_list;
pub mod gpu;
pub mod image;
pub mod media;
pub mod painter;
pub mod rasterizer;
pub mod stacking;
pub mod svg;

pub use accessibility::{AccessibleImageDescriptor, AccessibleMediaControlDescriptor};
pub use canvas::{
    CanvasRenderingContext2D, CanvasState, ImageData, Matrix2D, PathCommand,
};
pub use color::{linear_to_srgb, srgb_to_linear, ColorSpace, HighDpiManager};
pub use compositor::{CompositorBackend, CompositorError, GpuCompositorState, SoftwareCompositor};
pub use display_list::{DisplayItem, DisplayList};
pub use gpu::{DeviceLostReason, GpuBackendType, GpuDeviceManager};
pub use image::{
    decode_image, sniff_image_format, ImageDecodeError, ImageFormat, ImageFormatEntry,
    ImageFormatMatrix, ImageSecurityLimits,
};
pub use media::{
    CodecLicensingTier, MediaClock, MediaCodecEntry, MediaCodecMatrix, MediaContainerFormat,
    MediaElement, NetworkState, ReadyState,
};
pub use painter::PaintEngine;
pub use rasterizer::{SoftwareSurface, VisualDiffResult};
pub use stacking::StackingContext;
pub use svg::{
    SvgDocument, SvgNode, SvgPathCommand, SvgSecurityPolicy, SvgSecurityViolation,
};
