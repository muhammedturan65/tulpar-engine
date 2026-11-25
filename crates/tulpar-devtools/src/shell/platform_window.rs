//! Platform Window Abstraction & Event Loop Integration (ADR-0005 & ADR-0008).
//!
//! Provides a decoupled window boundary isolating windowing system types (winit/OS)
//! from the internal browser engine, supporting both live desktop presentation and
//! deterministic headless/CI test environments.

use crate::shell::input_router::InputEvent;
use crate::shell::window::WindowId;
use std::collections::VecDeque;

/// Common interface for browser desktop window instances.
pub trait PlatformWindow: std::fmt::Debug {
    /// Returns the unique window ID.
    fn id(&self) -> WindowId;

    /// Returns window title.
    fn title(&self) -> &str;

    /// Updates window title.
    fn set_title(&mut self, title: &str);

    /// Returns physical dimensions (width, height) in pixels.
    fn size(&self) -> (u32, u32);

    /// Resizes the window surface.
    fn resize(&mut self, width: u32, height: u32);

    /// Returns the HiDPI scale factor / device pixel ratio.
    fn scale_factor(&self) -> f32;

    /// Returns visibility status.
    fn is_visible(&self) -> bool;

    /// Sets visibility status.
    fn set_visible(&mut self, visible: bool);

    /// Flags the window for a redraw pass in the next frame turn.
    fn request_redraw(&mut self);

    /// Checks if a redraw pass has been requested.
    fn is_redraw_requested(&self) -> bool;

    /// Clears the redraw request flag after rendering.
    fn clear_redraw_request(&mut self);

    /// Emits a platform input event into the window event queue.
    fn push_input_event(&mut self, event: InputEvent);

    /// Drains all queued input events for this frame.
    fn drain_input_events(&mut self) -> Vec<InputEvent>;
}

/// Headless / Virtual Platform Window for testing, CI, and CLI execution.
#[derive(Debug, Clone)]
pub struct HeadlessPlatformWindow {
    id: WindowId,
    title: String,
    width: u32,
    height: u32,
    scale_factor: f32,
    is_visible: bool,
    redraw_requested: bool,
    event_queue: VecDeque<InputEvent>,
}

impl HeadlessPlatformWindow {
    pub fn new(id: WindowId, width: u32, height: u32) -> Self {
        Self {
            id,
            title: "Tulpar Browser".to_string(),
            width,
            height,
            scale_factor: 1.0,
            is_visible: true,
            redraw_requested: true,
            event_queue: VecDeque::new(),
        }
    }

    pub fn with_scale_factor(mut self, scale: f32) -> Self {
        self.scale_factor = scale.max(0.5);
        self
    }
}

impl PlatformWindow for HeadlessPlatformWindow {
    fn id(&self) -> WindowId {
        self.id
    }

    fn title(&self) -> &str {
        &self.title
    }

    fn set_title(&mut self, title: &str) {
        self.title = title.to_string();
    }

    fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    fn resize(&mut self, width: u32, height: u32) {
        self.width = width;
        self.height = height;
        self.redraw_requested = true;
    }

    fn scale_factor(&self) -> f32 {
        self.scale_factor
    }

    fn is_visible(&self) -> bool {
        self.is_visible
    }

    fn set_visible(&mut self, visible: bool) {
        self.is_visible = visible;
    }

    fn request_redraw(&mut self) {
        self.redraw_requested = true;
    }

    fn is_redraw_requested(&self) -> bool {
        self.redraw_requested
    }

    fn clear_redraw_request(&mut self) {
        self.redraw_requested = false;
    }

    fn push_input_event(&mut self, event: InputEvent) {
        self.event_queue.push_back(event);
    }

    fn drain_input_events(&mut self) -> Vec<InputEvent> {
        self.event_queue.drain(..).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_headless_platform_window_lifecycle() {
        let mut window = HeadlessPlatformWindow::new(1, 1024, 768);
        assert_eq!(window.size(), (1024, 768));
        assert!(window.is_visible());
        assert!(window.is_redraw_requested());

        window.clear_redraw_request();
        assert!(!window.is_redraw_requested());

        window.resize(1280, 800);
        assert_eq!(window.size(), (1280, 800));
        assert!(window.is_redraw_requested());

        // Queue input events
        window.push_input_event(InputEvent::MouseMove { x: 100.0, y: 150.0 });
        window.push_input_event(InputEvent::MouseDown {
            x: 100.0,
            y: 150.0,
            button: 0,
        });

        let events = window.drain_input_events();
        assert_eq!(events.len(), 2);
        assert!(window.drain_input_events().is_empty());
    }
}
