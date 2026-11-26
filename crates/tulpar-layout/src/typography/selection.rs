//! Caret Geometry, Text Selection Range, and Character Hit-Testing.

use tulpar_core::{NodeId, Point, Rect, Size};

/// Caret geometry representing the cursor position in visual coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CaretGeometry {
    pub position: Point<f32>,
    pub height: f32,
    pub char_offset: usize,
    pub affinity_rtl: bool,
}

impl CaretGeometry {
    pub fn rect(&self, width: f32) -> Rect<f32> {
        Rect::new(self.position, Size::new(width, self.height))
    }
}

/// A selected range of text spanning from an anchor to a focus offset.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextSelection {
    pub node_id: Option<NodeId>,
    pub anchor_offset: usize,
    pub focus_offset: usize,
}

impl TextSelection {
    pub fn new(node_id: Option<NodeId>, anchor_offset: usize, focus_offset: usize) -> Self {
        Self {
            node_id,
            anchor_offset,
            focus_offset,
        }
    }

    pub fn is_collapsed(&self) -> bool {
        self.anchor_offset == self.focus_offset
    }

    pub fn start(&self) -> usize {
        self.anchor_offset.min(self.focus_offset)
    }

    pub fn end(&self) -> usize {
        self.anchor_offset.max(self.focus_offset)
    }

    pub fn contains(&self, offset: usize) -> bool {
        offset >= self.start() && offset < self.end()
    }
}

pub struct CaretCalculator;

impl CaretCalculator {
    /// Computes the visual caret geometry for a given character index in a text line.
    pub fn caret_at_offset(
        text: &str,
        offset: usize,
        origin: Point<f32>,
        font_size: f32,
        line_height: f32,
    ) -> CaretGeometry {
        let char_count = text.chars().count();
        let clamped = offset.min(char_count);
        let avg_char_w = font_size * 0.55;
        let x = origin.x + clamped as f32 * avg_char_w;
        let y = origin.y;

        CaretGeometry {
            position: Point::new(x, y),
            height: line_height,
            char_offset: clamped,
            affinity_rtl: false,
        }
    }

    /// Hit-tests a coordinate point against text to determine the nearest character offset.
    pub fn offset_at_point(text: &str, origin_x: f32, click_x: f32, font_size: f32) -> usize {
        let char_count = text.chars().count();
        if char_count == 0 || click_x <= origin_x {
            return 0;
        }

        let avg_char_w = font_size * 0.55;
        let relative_x = (click_x - origin_x).max(0.0);
        let index = ((relative_x + avg_char_w * 0.5) / avg_char_w) as usize;
        index.min(char_count)
    }
}
