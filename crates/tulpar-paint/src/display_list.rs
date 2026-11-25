//! Retained display list and drawing commands.

use tulpar_core::Rect;
use tulpar_layout::EdgeDimensions;
use tulpar_style::Color;

/// A discrete drawing instruction in the retained display list.
#[derive(Debug, Clone, PartialEq)]
pub enum DisplayItem {
    /// Fills a rectangle with a solid color.
    FillRect { rect: Rect<f32>, color: Color },
    /// Draws four borders around a rectangle.
    DrawBorder {
        rect: Rect<f32>,
        widths: EdgeDimensions,
        color: Color,
    },
    /// Draws rendered text within a bounding box.
    DrawText {
        rect: Rect<f32>,
        text: String,
        font_size: f32,
        color: Color,
    },
    /// Pushes a clipping rectangular region onto the clip stack.
    PushClip { rect: Rect<f32> },
    /// Pops the top clipping rectangular region.
    PopClip,
    /// Pushes an alpha opacity factor onto the opacity stack.
    PushOpacity { opacity: f32 },
    /// Pops the top opacity factor.
    PopOpacity,
}

/// An ordered sequence of paint instructions produced by the Paint Engine.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DisplayList {
    items: Vec<DisplayItem>,
}

impl DisplayList {
    pub fn new() -> Self {
        Self { items: Vec::new() }
    }

    pub fn push(&mut self, item: DisplayItem) {
        self.items.push(item);
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn items(&self) -> &[DisplayItem] {
        &self.items
    }

    /// Generates a human-readable list of display commands for inspection.
    pub fn to_debug_string(&self) -> String {
        let mut out = String::new();
        for (i, item) in self.items.iter().enumerate() {
            match item {
                DisplayItem::FillRect { rect, color } => {
                    out.push_str(&format!(
                        "[{:>3}] FillRect      ({:.1}, {:.1}) {:.1}x{:.1}  rgba({}, {}, {}, {})\n",
                        i,
                        rect.origin.x,
                        rect.origin.y,
                        rect.size.width,
                        rect.size.height,
                        color.r,
                        color.g,
                        color.b,
                        color.a
                    ));
                }
                DisplayItem::DrawBorder {
                    rect,
                    widths,
                    color,
                } => {
                    out.push_str(&format!(
                        "[{:>3}] DrawBorder    ({:.1}, {:.1}) {:.1}x{:.1}  borders=[T:{:.1}, R:{:.1}, B:{:.1}, L:{:.1}]  rgba({}, {}, {}, {})\n",
                        i, rect.origin.x, rect.origin.y, rect.size.width, rect.size.height,
                        widths.top, widths.right, widths.bottom, widths.left,
                        color.r, color.g, color.b, color.a
                    ));
                }
                DisplayItem::DrawText {
                    rect,
                    text,
                    font_size,
                    color,
                } => {
                    out.push_str(&format!(
                        "[{:>3}] DrawText      ({:.1}, {:.1}) {:.1}x{:.1}  \"{}\" (fs={:.1}) rgba({}, {}, {}, {})\n",
                        i, rect.origin.x, rect.origin.y, rect.size.width, rect.size.height,
                        text, font_size, color.r, color.g, color.b, color.a
                    ));
                }
                DisplayItem::PushClip { rect } => {
                    out.push_str(&format!(
                        "[{:>3}] PushClip      ({:.1}, {:.1}) {:.1}x{:.1}\n",
                        i, rect.origin.x, rect.origin.y, rect.size.width, rect.size.height
                    ));
                }
                DisplayItem::PopClip => {
                    out.push_str(&format!("[{:>3}] PopClip\n", i));
                }
                DisplayItem::PushOpacity { opacity } => {
                    out.push_str(&format!("[{:>3}] PushOpacity   {:.2}\n", i, opacity));
                }
                DisplayItem::PopOpacity => {
                    out.push_str(&format!("[{:>3}] PopOpacity\n", i));
                }
            }
        }
        out
    }
}
