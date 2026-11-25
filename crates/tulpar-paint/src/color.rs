//! Color Management and High-DPI (Device Pixel Ratio) Scaling.
//!
//! Provides color space definitions (sRGB, Display P3, Linear RGB) and High-DPI
//! coordinate conversions between CSS logical pixels and physical device pixels.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorSpace {
    Srgb,
    DisplayP3,
    LinearRgb,
}

impl ColorSpace {
    pub fn name(&self) -> &'static str {
        match self {
            Self::Srgb => "srgb",
            Self::DisplayP3 => "display-p3",
            Self::LinearRgb => "linear-rgb",
        }
    }
}

/// Converts sRGB 0-255 component to linear float [0.0, 1.0].
pub fn srgb_to_linear(c: u8) -> f32 {
    let s = c as f32 / 255.0;
    if s <= 0.04045 {
        s / 12.92
    } else {
        ((s + 0.055) / 1.055).powf(2.4)
    }
}

/// Converts linear float [0.0, 1.0] to sRGB 0-255 component with gamma correction.
pub fn linear_to_srgb(l: f32) -> u8 {
    let s = if l <= 0.0031308 {
        l * 12.92
    } else {
        1.055 * l.powf(1.0 / 2.4) - 0.055
    };
    (s.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// High-DPI Scaling Manager converting between CSS pixels and Physical pixels.
#[derive(Debug, Clone, Copy)]
pub struct HighDpiManager {
    device_pixel_ratio: f32,
}

impl Default for HighDpiManager {
    fn default() -> Self {
        Self {
            device_pixel_ratio: 1.0,
        }
    }
}

impl HighDpiManager {
    pub fn new(dpr: f32) -> Self {
        Self {
            device_pixel_ratio: dpr.max(0.5).min(8.0),
        }
    }

    pub fn device_pixel_ratio(&self) -> f32 {
        self.device_pixel_ratio
    }

    pub fn css_to_physical_px(&self, css_px: f32) -> usize {
        (css_px * self.device_pixel_ratio).round().max(0.0) as usize
    }

    pub fn physical_to_css_px(&self, physical_px: usize) -> f32 {
        physical_px as f32 / self.device_pixel_ratio
    }
}
