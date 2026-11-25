//! Unified UI Shell Architecture.
//!
//! Glues WindowManager, TabStrip, Omnibox, and InputRouter together,
//! providing a complete browser UI state model and action dispatcher.

use crate::shell::input_router::{InputEvent, InputRouter};
use crate::shell::omnibox::{Omnibox, OmniboxAction};
use crate::shell::tab::TabId;
use crate::shell::window::{WindowId, WindowManager};

pub struct UiShell {
    pub window_manager: WindowManager,
    pub omnibox: Omnibox,
    pub input_router: InputRouter,
    pub url_history: Vec<String>,
}

impl Default for UiShell {
    fn default() -> Self {
        Self::new()
    }
}

impl UiShell {
    pub fn new() -> Self {
        let mut window_manager = WindowManager::new();
        // Create initial default window with a blank tab
        window_manager.create_window(1280, 800, "about:blank", 0);

        Self {
            window_manager,
            omnibox: Omnibox::new(),
            input_router: InputRouter::new(),
            url_history: Vec::new(),
        }
    }

    /// Handles an Omnibox submission in the active tab of the active window.
    pub fn submit_omnibox(&mut self, text: &str, timestamp: u64) -> Option<String> {
        let action = self.omnibox.parse_input(text);
        let target_url = match action {
            OmniboxAction::Navigate(url) => url,
            OmniboxAction::Search(search_url) => search_url,
        };

        if !self.url_history.contains(&target_url) {
            self.url_history.push(target_url.clone());
        }

        if let Some(win) = self.window_manager.active_window_mut() {
            if let Some(tab) = win.tab_strip.active_tab_mut() {
                tab.navigate(&target_url, &target_url, timestamp);
            }
        }

        Some(target_url)
    }

    /// Navigates the active tab backwards in history.
    pub fn go_back(&mut self) -> bool {
        if let Some(win) = self.window_manager.active_window_mut() {
            if let Some(tab) = win.tab_strip.active_tab_mut() {
                if let Some(entry) = tab.history.go_back().cloned() {
                    tab.url = entry.url;
                    tab.title = entry.title;
                    return true;
                }
            }
        }
        false
    }

    /// Navigates the active tab forwards in history.
    pub fn go_forward(&mut self) -> bool {
        if let Some(win) = self.window_manager.active_window_mut() {
            if let Some(tab) = win.tab_strip.active_tab_mut() {
                if let Some(entry) = tab.history.go_forward().cloned() {
                    tab.url = entry.url;
                    tab.title = entry.title;
                    return true;
                }
            }
        }
        false
    }

    /// Reloads the active tab.
    pub fn reload(&mut self) -> bool {
        if let Some(win) = self.window_manager.active_window_mut() {
            if let Some(tab) = win.tab_strip.active_tab_mut() {
                tab.is_loading = true;
                return true;
            }
        }
        false
    }

    /// Dispatches an input event to the focused window.
    pub fn dispatch_input(&mut self, event: InputEvent) {
        self.input_router.dispatch(event);
    }

    /// Opens a new tab in the active window.
    pub fn open_new_tab(&mut self, url: &str, timestamp: u64) -> Option<TabId> {
        let win = self.window_manager.active_window_mut()?;
        Some(win.tab_strip.open_tab(url, timestamp))
    }

    /// Closes the active tab in the active window.
    pub fn close_active_tab(&mut self) -> bool {
        let win = match self.window_manager.active_window_mut() {
            Some(w) => w,
            None => return false,
        };

        if let Some(active_tab) = win.tab_strip.active_tab() {
            let id = active_tab.id;
            win.tab_strip.close_tab(id)
        } else {
            false
        }
    }

    /// Returns the active tab ID across the active window.
    pub fn active_tab_id(&self) -> Option<TabId> {
        let win = self.window_manager.active_window()?;
        win.tab_strip.active_tab().map(|t| t.id)
    }

    /// Returns the active window ID.
    pub fn active_window_id(&self) -> Option<WindowId> {
        self.window_manager.active_window().map(|w| w.id)
    }
}
