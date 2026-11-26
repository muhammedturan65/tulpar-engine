//! Formatting contexts and containing block geometry.

use crate::box_model::EdgeDimensions;
use tulpar_core::{Point, Rect, Size};
use tulpar_style::{Length, RectLengths};

/// Type of formatting context established by a container.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormattingContext {
    Block,
    Inline,
}

/// Geometric constraints established by the containing block for child elements.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ContainingBlock {
    pub bounds: Rect<f32>,
    pub available_width: f32,
    pub available_height: Option<f32>,
}

impl ContainingBlock {
    pub fn new(bounds: Rect<f32>) -> Self {
        Self {
            bounds,
            available_width: bounds.size.width,
            available_height: Some(bounds.size.height),
        }
    }

    pub fn viewport(viewport: Size<f32>) -> Self {
        Self {
            bounds: Rect::new(Point::new(0.0, 0.0), viewport),
            available_width: viewport.width,
            available_height: Some(viewport.height),
        }
    }

    /// Resolves horizontal lengths (px, %, em, rem) against the containing block width.
    pub fn resolve_horizontal(&self, len: &Length, font_size: f32, root_font_size: f32) -> f32 {
        match len {
            Length::Px(v) => *v,
            Length::Em(v) => *v * font_size,
            Length::Rem(v) => *v * root_font_size,
            Length::Percent(p) => self.available_width * (p / 100.0),
            Length::CalcMixed { percent, px } => self.available_width * (percent / 100.0) + px,
            Length::Auto | Length::MinContent | Length::MaxContent | Length::FitContent => 0.0,
        }
    }

    /// Resolves vertical lengths (px, %, em, rem) against containing block height if definite.
    pub fn resolve_vertical(
        &self,
        len: &Length,
        font_size: f32,
        root_font_size: f32,
    ) -> Option<f32> {
        match len {
            Length::Px(v) => Some(*v),
            Length::Em(v) => Some(*v * font_size),
            Length::Rem(v) => Some(*v * root_font_size),
            Length::Percent(p) => self.available_height.map(|h| h * (p / 100.0)),
            Length::CalcMixed { percent, px } => {
                self.available_height.map(|h| h * (percent / 100.0) + px)
            }
            Length::Auto | Length::MinContent | Length::MaxContent | Length::FitContent => None,
        }
    }

    /// Resolves edge lengths (e.g. padding, margin, border) into pixel dimensions.
    /// Note: According to CSS 2.1 §8.3 & §8.4, vertical padding/margin percentages are
    /// calculated relative to the containing block's WIDTH.
    pub fn resolve_edges(
        &self,
        edges: &RectLengths,
        font_size: f32,
        root_font_size: f32,
    ) -> EdgeDimensions {
        EdgeDimensions {
            top: match edges.top {
                Length::Percent(p) => self.available_width * (p / 100.0),
                _ => self
                    .resolve_vertical(&edges.top, font_size, root_font_size)
                    .unwrap_or(0.0),
            },
            right: self.resolve_horizontal(&edges.right, font_size, root_font_size),
            bottom: match edges.bottom {
                Length::Percent(p) => self.available_width * (p / 100.0),
                _ => self
                    .resolve_vertical(&edges.bottom, font_size, root_font_size)
                    .unwrap_or(0.0),
            },
            left: self.resolve_horizontal(&edges.left, font_size, root_font_size),
        }
    }
}
