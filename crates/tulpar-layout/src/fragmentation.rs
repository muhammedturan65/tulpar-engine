//! CSS Fragmentation Level 3: Multicolumn Layout and Box Slicing.
//!
//! Handles dividing content across columns and fragmentation containers,
//! honoring break-before, break-after, and break-inside: avoid rules.

use tulpar_core::{Point, Rect, Size};
use tulpar_style::BreakValue;

#[derive(Debug, Clone, PartialEq)]
pub struct FragmentationContext {
    pub available_block_size: f32,
    pub column_count: usize,
    pub column_width: f32,
    pub column_gap: f32,
}

impl FragmentationContext {
    pub fn new(
        available_block_size: f32,
        column_count: usize,
        column_width: f32,
        column_gap: f32,
    ) -> Self {
        Self {
            available_block_size: available_block_size.max(1.0),
            column_count: column_count.max(1),
            column_width: column_width.max(0.0),
            column_gap: column_gap.max(0.0),
        }
    }

    /// Splits a given block height across column fragments.
    pub fn fragment_block(&self, total_height: f32, break_inside: BreakValue) -> Vec<Rect<f32>> {
        let mut fragments = Vec::new();

        if self.column_count <= 1
            || total_height <= self.available_block_size
            || break_inside == BreakValue::Avoid
        {
            // Cannot or should not fragment
            fragments.push(Rect::new(
                Point::new(0.0, 0.0),
                Size::new(self.column_width, total_height),
            ));
            return fragments;
        }

        let mut remaining_height = total_height;
        let mut col_idx = 0;

        while remaining_height > 0.0 && col_idx < self.column_count {
            let chunk = remaining_height.min(self.available_block_size);
            let col_x = (col_idx as f32) * (self.column_width + self.column_gap);
            fragments.push(Rect::new(
                Point::new(col_x, 0.0),
                Size::new(self.column_width, chunk),
            ));
            remaining_height -= chunk;
            col_idx += 1;
        }

        // If content still remains, overflow into last column
        if remaining_height > 0.0 {
            if let Some(last) = fragments.last_mut() {
                last.size.height += remaining_height;
            }
        }

        fragments
    }
}
