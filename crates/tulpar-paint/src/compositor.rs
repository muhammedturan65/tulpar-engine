//! Compositing abstraction, wgpu GPU pipeline readiness, and device loss recovery.
//! Aligned with ADR-0003 and M004 Compositor specifications.

use crate::display_list::DisplayList;
use crate::rasterizer::SoftwareSurface;
use std::fmt;

/// Errors that can occur during compositing and frame presentation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CompositorError {
    DeviceLost,
    OutOfMemory,
    SurfaceUnsupported,
    ContextInvalidated(String),
}

impl fmt::Display for CompositorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DeviceLost => write!(f, "GPU device was lost or removed"),
            Self::OutOfMemory => write!(f, "Compositor ran out of GPU or system memory"),
            Self::SurfaceUnsupported => {
                write!(f, "Target window surface configuration is unsupported")
            }
            Self::ContextInvalidated(reason) => {
                write!(f, "Compositing context invalidated: {}", reason)
            }
        }
    }
}

/// Abstract compositor interface separating rasterization from surface presentation.
pub trait CompositorBackend {
    fn name(&self) -> &'static str;
    fn is_hardware_accelerated(&self) -> bool;
    fn render_frame(
        &mut self,
        list: &DisplayList,
        surface: &mut SoftwareSurface,
    ) -> Result<(), CompositorError>;
    fn recover_device_loss(&mut self) -> Result<(), CompositorError>;
}

/// Software rasterizer backend (CPU Fallback for CI/headless/testing).
#[derive(Debug, Clone, Default)]
pub struct SoftwareCompositor;

impl CompositorBackend for SoftwareCompositor {
    fn name(&self) -> &'static str {
        "Tulpar 2D Software Rasterizer (CPU Fallback)"
    }

    fn is_hardware_accelerated(&self) -> bool {
        false
    }

    fn render_frame(
        &mut self,
        list: &DisplayList,
        surface: &mut SoftwareSurface,
    ) -> Result<(), CompositorError> {
        surface.rasterize(list);
        Ok(())
    }

    fn recover_device_loss(&mut self) -> Result<(), CompositorError> {
        // CPU fallback does not lose GPU devices
        Ok(())
    }
}

/// GPU compositor state and device loss recovery manager (ADR-0003 / wgpu).
#[derive(Debug, Clone)]
pub struct GpuCompositorState {
    pub is_device_active: bool,
    pub recovery_attempts: usize,
    pub preferred_backend: &'static str,
}

impl Default for GpuCompositorState {
    fn default() -> Self {
        Self {
            is_device_active: true,
            recovery_attempts: 0,
            preferred_backend: "wgpu (Vulkan / D3D12 / Metal)",
        }
    }
}

impl GpuCompositorState {
    /// Simulates a GPU device loss condition (e.g. driver reset, TDR, unplugged external GPU).
    pub fn trigger_device_loss(&mut self) {
        self.is_device_active = false;
    }

    /// Recovers from a device loss event by recreating GPU adapter/device and pipeline state.
    pub fn recover(&mut self) -> Result<(), CompositorError> {
        self.recovery_attempts += 1;
        // In real wgpu execution, request_adapter and request_device are re-called here
        self.is_device_active = true;
        Ok(())
    }
}
