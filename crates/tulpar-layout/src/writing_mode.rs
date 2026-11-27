//! CSS Writing Modes Level 3: Logical to Physical Geometry Translation.
//!
//! Maps inline-size / block-size to width / height based on WritingMode:
//! - HorizontalTb: inline = x (width), block = y (height)
//! - VerticalRl: inline = y (height), block = x (width, right-to-left)
//! - VerticalLr: inline = y (height), block = x (width, left-to-right)

use tulpar_core::{Point, Rect, Size};
use tulpar_style::WritingMode;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LogicalSize {
    pub inline: f32,
    pub block: f32,
}

impl LogicalSize {
    pub fn new(inline: f32, block: f32) -> Self {
        Self { inline, block }
    }

    pub fn to_physical(&self, mode: WritingMode) -> Size<f32> {
        match mode {
            WritingMode::HorizontalTb => Size::new(self.inline, self.block),
            WritingMode::VerticalRl | WritingMode::VerticalLr => Size::new(self.block, self.inline),
        }
    }

    pub fn from_physical(size: Size<f32>, mode: WritingMode) -> Self {
        match mode {
            WritingMode::HorizontalTb => Self::new(size.width, size.height),
            WritingMode::VerticalRl | WritingMode::VerticalLr => Self::new(size.height, size.width),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LogicalPoint {
    pub inline: f32,
    pub block: f32,
}

impl LogicalPoint {
    pub fn new(inline: f32, block: f32) -> Self {
        Self { inline, block }
    }

    pub fn to_physical(&self, mode: WritingMode, container_width: f32) -> Point<f32> {
        match mode {
            WritingMode::HorizontalTb => Point::new(self.inline, self.block),
            WritingMode::VerticalLr => Point::new(self.block, self.inline),
            WritingMode::VerticalRl => Point::new(container_width - self.block, self.inline),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LogicalRect {
    pub origin: LogicalPoint,
    pub size: LogicalSize,
}

impl LogicalRect {
    pub fn new(origin: LogicalPoint, size: LogicalSize) -> Self {
        Self { origin, size }
    }

    pub fn to_physical(&self, mode: WritingMode, container_width: f32) -> Rect<f32> {
        let p_size = self.size.to_physical(mode);
        let p_origin = match mode {
            WritingMode::HorizontalTb => Point::new(self.origin.inline, self.origin.block),
            WritingMode::VerticalLr => Point::new(self.origin.block, self.origin.inline),
            WritingMode::VerticalRl => Point::new(
                container_width - self.origin.block - p_size.width,
                self.origin.inline,
            ),
        };
        Rect::new(p_origin, p_size)
    }
}
