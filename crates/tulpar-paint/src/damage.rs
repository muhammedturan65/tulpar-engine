//! Damage Tracking and Invalidation Engine for Tulpar Compositor (M014).
//!
//! Complies with ADR-0008: Tracks dirty rectangles, merges overlapping damage,
//! and enables partial repainting to minimize unnecessary GPU/CPU drawing.

use tulpar_core::{Point, Rect, Size};

/// Damage tracking state for a rendering surface.
#[derive(Debug, Clone)]
pub struct DamageTracker {
    viewport: Rect<f32>,
    dirty_rects: Vec<Rect<f32>>,
    full_invalidation: bool,
}

impl DamageTracker {
    /// Creates a new damage tracker for the given viewport dimensions.
    pub fn new(width: f32, height: f32) -> Self {
        Self {
            viewport: Rect::new(Point::new(0.0, 0.0), Size::new(width, height)),
            dirty_rects: Vec::new(),
            full_invalidation: true, // Initially fully dirty on creation
        }
    }

    /// Sets the viewport dimensions, triggering full invalidation if resized.
    pub fn resize(&mut self, width: f32, height: f32) {
        if (self.viewport.size.width - width).abs() > f32::EPSILON
            || (self.viewport.size.height - height).abs() > f32::EPSILON
        {
            self.viewport = Rect::new(Point::new(0.0, 0.0), Size::new(width, height));
            self.invalidate_full();
        }
    }

    /// Marks the entire viewport as dirty.
    pub fn invalidate_full(&mut self) {
        self.full_invalidation = true;
        self.dirty_rects.clear();
        self.dirty_rects.push(self.viewport);
    }

    /// Adds a damaged rectangular region to the invalidation list.
    pub fn invalidate_rect(&mut self, rect: Rect<f32>) {
        if self.full_invalidation {
            return;
        }

        // Clip the rect against the viewport
        if let Some(clipped) = intersect_rect(&rect, &self.viewport) {
            if clipped.size.width > 0.0 && clipped.size.height > 0.0 {
                self.dirty_rects.push(clipped);
                // If dirty rect count exceeds threshold, merge into bounding box
                if self.dirty_rects.len() > 16 {
                    self.coalesce_damage();
                }
            }
        }
    }

    /// Returns whether any damage has occurred since the last flush.
    pub fn is_dirty(&self) -> bool {
        self.full_invalidation || !self.dirty_rects.is_empty()
    }

    /// Returns whether the entire viewport is invalidated.
    pub fn is_full_invalidation(&self) -> bool {
        self.full_invalidation
    }

    /// Computes the minimal bounding rectangle enclosing all dirty regions.
    pub fn damage_bounds(&self) -> Option<Rect<f32>> {
        if self.full_invalidation {
            return Some(self.viewport);
        }
        if self.dirty_rects.is_empty() {
            return None;
        }

        let mut min_x = f32::MAX;
        let mut min_y = f32::MAX;
        let mut max_x = f32::MIN;
        let mut max_y = f32::MIN;

        for r in &self.dirty_rects {
            min_x = min_x.min(r.origin.x);
            min_y = min_y.min(r.origin.y);
            max_x = max_x.max(r.origin.x + r.size.width);
            max_y = max_y.max(r.origin.y + r.size.height);
        }

        Some(Rect::new(
            Point::new(min_x, min_y),
            Size::new(max_x - min_x, max_y - min_y),
        ))
    }

    /// Coalesces overlapping or adjacent damaged regions into their union bounding box.
    pub fn coalesce_damage(&mut self) {
        if let Some(bounds) = self.damage_bounds() {
            self.dirty_rects.clear();
            self.dirty_rects.push(bounds);
        }
    }

    /// Returns the active list of dirty rects.
    pub fn dirty_rects(&self) -> &[Rect<f32>] {
        if self.full_invalidation {
            std::slice::from_ref(&self.viewport)
        } else {
            &self.dirty_rects
        }
    }

    /// Flushes and resets the damage tracker after painting a frame.
    pub fn reset(&mut self) {
        self.dirty_rects.clear();
        self.full_invalidation = false;
    }

    pub fn viewport(&self) -> Rect<f32> {
        self.viewport
    }
}

/// Helper function to compute the intersection of two rectangles.
pub fn intersect_rect(a: &Rect<f32>, b: &Rect<f32>) -> Option<Rect<f32>> {
    let min_x = a.origin.x.max(b.origin.x);
    let min_y = a.origin.y.max(b.origin.y);
    let max_x = (a.origin.x + a.size.width).min(b.origin.x + b.size.width);
    let max_y = (a.origin.y + a.size.height).min(b.origin.y + b.size.height);

    if max_x > min_x && max_y > min_y {
        Some(Rect::new(
            Point::new(min_x, min_y),
            Size::new(max_x - min_x, max_y - min_y),
        ))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_damage_tracker_initial_state() {
        let tracker = DamageTracker::new(800.0, 600.0);
        assert!(tracker.is_dirty());
        assert!(tracker.is_full_invalidation());
        assert_eq!(
            tracker.damage_bounds(),
            Some(Rect::new(Point::new(0.0, 0.0), Size::new(800.0, 600.0)))
        );
    }

    #[test]
    fn test_damage_tracker_reset_and_partial_invalidation() {
        let mut tracker = DamageTracker::new(800.0, 600.0);
        tracker.reset();
        assert!(!tracker.is_dirty());
        assert!(!tracker.is_full_invalidation());

        tracker.invalidate_rect(Rect::new(Point::new(10.0, 20.0), Size::new(50.0, 30.0)));
        assert!(tracker.is_dirty());
        assert!(!tracker.is_full_invalidation());
        assert_eq!(tracker.dirty_rects().len(), 1);

        tracker.invalidate_rect(Rect::new(Point::new(40.0, 40.0), Size::new(60.0, 40.0)));
        assert_eq!(tracker.dirty_rects().len(), 2);

        let bounds = tracker.damage_bounds().unwrap();
        assert_eq!(bounds.origin.x, 10.0);
        assert_eq!(bounds.origin.y, 20.0);
        assert_eq!(bounds.size.width, 90.0); // 100.0 - 10.0
        assert_eq!(bounds.size.height, 60.0); // 80.0 - 20.0
    }

    #[test]
    fn test_damage_tracker_clipping_outside_viewport() {
        let mut tracker = DamageTracker::new(800.0, 600.0);
        tracker.reset();

        // Completely outside viewport
        tracker.invalidate_rect(Rect::new(Point::new(900.0, 900.0), Size::new(100.0, 100.0)));
        assert!(!tracker.is_dirty());

        // Partially outside viewport
        tracker.invalidate_rect(Rect::new(Point::new(750.0, 550.0), Size::new(100.0, 100.0)));
        assert!(tracker.is_dirty());
        let bounds = tracker.damage_bounds().unwrap();
        assert_eq!(bounds.origin.x, 750.0);
        assert_eq!(bounds.origin.y, 550.0);
        assert_eq!(bounds.size.width, 50.0); // Clipped at 800
        assert_eq!(bounds.size.height, 50.0); // Clipped at 600
    }
}
