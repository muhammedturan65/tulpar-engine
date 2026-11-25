//! Box model definitions: content, padding, border, and margin boxes.

use tulpar_core::{Point, Rect, Size};

/// Edge dimensions for padding, border, or margin.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct EdgeDimensions {
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    pub left: f32,
}

impl EdgeDimensions {
    pub const ZERO: Self = Self {
        top: 0.0,
        right: 0.0,
        bottom: 0.0,
        left: 0.0,
    };

    pub const fn new(top: f32, right: f32, bottom: f32, left: f32) -> Self {
        Self {
            top,
            right,
            bottom,
            left,
        }
    }

    pub const fn uniform(val: f32) -> Self {
        Self {
            top: val,
            right: val,
            bottom: val,
            left: val,
        }
    }

    pub fn horizontal_sum(&self) -> f32 {
        self.left + self.right
    }

    pub fn vertical_sum(&self) -> f32 {
        self.top + self.bottom
    }
}

/// 4-box layout model: content, padding, border, and margin.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Dimensions {
    /// Content area coordinates and size.
    pub content: Rect<f32>,
    /// Padding edges.
    pub padding: EdgeDimensions,
    /// Border edges.
    pub border: EdgeDimensions,
    /// Margin edges.
    pub margin: EdgeDimensions,
}

impl Dimensions {
    pub fn new(content: Rect<f32>) -> Self {
        Self {
            content,
            padding: EdgeDimensions::ZERO,
            border: EdgeDimensions::ZERO,
            margin: EdgeDimensions::ZERO,
        }
    }

    /// Returns the padding box rect (content + padding).
    pub fn padding_box(&self) -> Rect<f32> {
        Rect::new(
            Point::new(
                self.content.origin.x - self.padding.left,
                self.content.origin.y - self.padding.top,
            ),
            Size::new(
                self.content.size.width + self.padding.horizontal_sum(),
                self.content.size.height + self.padding.vertical_sum(),
            ),
        )
    }

    /// Returns the border box rect (padding box + border).
    pub fn border_box(&self) -> Rect<f32> {
        let p_box = self.padding_box();
        Rect::new(
            Point::new(
                p_box.origin.x - self.border.left,
                p_box.origin.y - self.border.top,
            ),
            Size::new(
                p_box.size.width + self.border.horizontal_sum(),
                p_box.size.height + self.border.vertical_sum(),
            ),
        )
    }

    /// Returns the margin box rect (border box + margin).
    pub fn margin_box(&self) -> Rect<f32> {
        let b_box = self.border_box();
        Rect::new(
            Point::new(
                b_box.origin.x - self.margin.left,
                b_box.origin.y - self.margin.top,
            ),
            Size::new(
                b_box.size.width + self.margin.horizontal_sum(),
                b_box.size.height + self.margin.vertical_sum(),
            ),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_box_model_calculations() {
        let mut dims = Dimensions::new(Rect::new(Point::new(50.0, 50.0), Size::new(100.0, 40.0)));
        dims.padding = EdgeDimensions::new(10.0, 15.0, 10.0, 15.0);
        dims.border = EdgeDimensions::uniform(2.0);
        dims.margin = EdgeDimensions::new(20.0, 0.0, 20.0, 0.0);

        let p_box = dims.padding_box();
        assert_eq!(p_box.origin.x, 35.0);
        assert_eq!(p_box.origin.y, 40.0);
        assert_eq!(p_box.size.width, 130.0);
        assert_eq!(p_box.size.height, 60.0);

        let b_box = dims.border_box();
        assert_eq!(b_box.origin.x, 33.0);
        assert_eq!(b_box.origin.y, 38.0);
        assert_eq!(b_box.size.width, 134.0);
        assert_eq!(b_box.size.height, 64.0);

        let m_box = dims.margin_box();
        assert_eq!(m_box.origin.x, 33.0);
        assert_eq!(m_box.origin.y, 18.0);
        assert_eq!(m_box.size.width, 134.0);
        assert_eq!(m_box.size.height, 104.0);
    }
}
