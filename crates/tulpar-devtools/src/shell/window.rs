//! Multi-Window Management Architecture.
//!
//! Handles multiple top-level browser windows, window state (normal, maximized,
//! minimized, fullscreen), geometry (width, height), focus, and attached tab strips.

use crate::shell::tab::TabStrip;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub type WindowId = u32;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WindowState {
    Normal,
    Maximized,
    Minimized,
    Fullscreen,
}

#[derive(Debug)]
pub struct BrowserWindow {
    pub id: WindowId,
    pub title: String,
    pub width: u32,
    pub height: u32,
    pub state: WindowState,
    pub is_focused: bool,
    pub tab_strip: TabStrip,
}

impl BrowserWindow {
    pub fn new(id: WindowId, width: u32, height: u32, initial_url: &str, timestamp: u64) -> Self {
        let mut tab_strip = TabStrip::new();
        tab_strip.open_tab(initial_url, timestamp);

        Self {
            id,
            title: "Tulpar Browser".to_string(),
            width,
            height,
            state: WindowState::Normal,
            is_focused: true,
            tab_strip,
        }
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        self.width = width;
        self.height = height;
    }

    pub fn set_state(&mut self, state: WindowState) {
        self.state = state;
    }
}

#[derive(Debug, Default)]
pub struct WindowManager {
    windows: HashMap<WindowId, BrowserWindow>,
    active_window_id: Option<WindowId>,
    next_window_id: WindowId,
}

impl WindowManager {
    pub fn new() -> Self {
        Self {
            windows: HashMap::new(),
            active_window_id: None,
            next_window_id: 1,
        }
    }

    pub fn create_window(
        &mut self,
        width: u32,
        height: u32,
        initial_url: &str,
        timestamp: u64,
    ) -> WindowId {
        let id = self.next_window_id;
        self.next_window_id += 1;

        let window = BrowserWindow::new(id, width, height, initial_url, timestamp);
        self.windows.insert(id, window);
        self.set_active_window(id);
        id
    }

    pub fn close_window(&mut self, id: WindowId) -> bool {
        if self.windows.remove(&id).is_some() {
            if self.active_window_id == Some(id) {
                self.active_window_id = self.windows.keys().next().copied();
            }
            true
        } else {
            false
        }
    }

    pub fn set_active_window(&mut self, id: WindowId) -> bool {
        if self.windows.contains_key(&id) {
            for (w_id, win) in self.windows.iter_mut() {
                win.is_focused = *w_id == id;
            }
            self.active_window_id = Some(id);
            true
        } else {
            false
        }
    }

    pub fn active_window(&self) -> Option<&BrowserWindow> {
        let id = self.active_window_id?;
        self.windows.get(&id)
    }

    pub fn active_window_mut(&mut self) -> Option<&mut BrowserWindow> {
        let id = self.active_window_id?;
        self.windows.get_mut(&id)
    }

    pub fn get_window(&self, id: WindowId) -> Option<&BrowserWindow> {
        self.windows.get(&id)
    }

    pub fn get_window_mut(&mut self, id: WindowId) -> Option<&mut BrowserWindow> {
        self.windows.get_mut(&id)
    }

    pub fn window_count(&self) -> usize {
        self.windows.len()
    }
}
