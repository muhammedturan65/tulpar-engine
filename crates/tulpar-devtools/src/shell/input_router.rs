//! Focus and Input Routing Architecture.
//!
//! Routes keyboard, mouse, and wheel/scroll events to the currently focused
//! window, active tab, and web content.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum InputEvent {
    KeyDown {
        key: String,
        code: String,
        ctrl: bool,
        alt: bool,
        shift: bool,
    },
    KeyUp {
        key: String,
        code: String,
        ctrl: bool,
        alt: bool,
        shift: bool,
    },
    MouseDown {
        x: f32,
        y: f32,
        button: u8, // 0 = Left, 1 = Middle, 2 = Right
    },
    MouseUp {
        x: f32,
        y: f32,
        button: u8,
    },
    MouseMove {
        x: f32,
        y: f32,
    },
    Scroll {
        delta_x: f32,
        delta_y: f32,
    },
}

#[derive(Debug, Clone, Default)]
pub struct InputRouter {
    pub last_event: Option<InputEvent>,
    pub dispatched_count: usize,
}

impl InputRouter {
    pub fn new() -> Self {
        Self::default()
    }

    /// Dispatches an event to the targeted window/tab.
    pub fn dispatch(&mut self, event: InputEvent) {
        self.last_event = Some(event);
        self.dispatched_count += 1;
    }
}
