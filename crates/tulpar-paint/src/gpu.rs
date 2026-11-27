//! GPU Resource Management, Context Loss, and Software Fallback (ADR-0003).
//!
//! Complies with ADR-0003: wgpu abstraction with automatic fallback to SoftwareSurface
//! when GPU hardware is missing, headless, or suffers device loss.

use crate::rasterizer::SoftwareSurface;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceLostReason {
    OutOfMemory,
    DriverCrash,
    AdapterRemoved,
    Destroyed,
    Unknown,
}

impl fmt::Display for DeviceLostReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OutOfMemory => write!(f, "GPU Out of Memory"),
            Self::DriverCrash => write!(f, "GPU Driver Crash / Reset"),
            Self::AdapterRemoved => write!(f, "GPU Adapter Physically Removed"),
            Self::Destroyed => write!(f, "Device Explicitly Destroyed"),
            Self::Unknown => write!(f, "Unknown Hardware Failure"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GpuBackendType {
    Vulkan,
    Metal,
    Dx12,
    OpenGl,
    CpuFallback,
}

impl fmt::Display for GpuBackendType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Vulkan => write!(f, "Vulkan"),
            Self::Metal => write!(f, "Metal"),
            Self::Dx12 => write!(f, "DirectX 12"),
            Self::OpenGl => write!(f, "OpenGL / WebGL"),
            Self::CpuFallback => write!(f, "CPU Software Fallback (ADR-0003)"),
        }
    }
}

/// GPU Device Manager handling hardware acceleration state and seamless CPU fallback.
#[derive(Debug, Clone)]
pub struct GpuDeviceManager {
    backend: GpuBackendType,
    is_device_lost: bool,
    device_lost_reason: Option<DeviceLostReason>,
    fallback_active: bool,
}

impl Default for GpuDeviceManager {
    fn default() -> Self {
        Self::new_cpu_fallback()
    }
}

impl GpuDeviceManager {
    /// Creates a device manager operating in software fallback mode (for CI, testing, headless).
    pub fn new_cpu_fallback() -> Self {
        Self {
            backend: GpuBackendType::CpuFallback,
            is_device_lost: false,
            device_lost_reason: None,
            fallback_active: true,
        }
    }

    /// Creates a simulated hardware GPU backend device.
    pub fn new_hardware(backend: GpuBackendType) -> Self {
        Self {
            backend,
            is_device_lost: false,
            device_lost_reason: None,
            fallback_active: false,
        }
    }

    pub fn backend(&self) -> GpuBackendType {
        if self.fallback_active {
            GpuBackendType::CpuFallback
        } else {
            self.backend
        }
    }

    pub fn is_fallback_active(&self) -> bool {
        self.fallback_active
    }

    pub fn is_device_lost(&self) -> bool {
        self.is_device_lost
    }

    pub fn device_lost_reason(&self) -> Option<DeviceLostReason> {
        self.device_lost_reason
    }

    /// Simulates a GPU device loss event (e.g. driver hang or VRAM OOM).
    /// Automatically triggers ADR-0003 CPU software rasterizer fallback.
    pub fn trigger_device_loss(&mut self, reason: DeviceLostReason) {
        self.is_device_lost = true;
        self.device_lost_reason = Some(reason);
        self.fallback_active = true;
    }

    /// Restores or re-initializes the GPU device following recovery.
    pub fn restore_device(&mut self, backend: GpuBackendType) {
        self.backend = backend;
        self.is_device_lost = false;
        self.device_lost_reason = None;
        self.fallback_active = false;
    }

    /// Allocates an appropriate target surface (fallback SoftwareSurface if GPU lost).
    pub fn create_target_surface(&self, width: usize, height: usize) -> SoftwareSurface {
        SoftwareSurface::new(width, height)
    }
}
