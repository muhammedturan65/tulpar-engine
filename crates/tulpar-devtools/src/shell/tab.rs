//! Tab and Navigation History Architecture.
//!
//! Models Tab lifecycle, forward/back history stacks, title & favicon state,
//! and tab strip operations (open, close, switch).

use serde::{Deserialize, Serialize};
use tulpar_process::ProcessId;

pub type TabId = u32;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NavigationEntry {
    pub url: String,
    pub title: String,
    pub timestamp_epoch_sec: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TabNavigationHistory {
    pub entries: Vec<NavigationEntry>,
    pub current_index: usize,
}

impl TabNavigationHistory {
    pub fn new(initial_url: &str, initial_title: &str, timestamp: u64) -> Self {
        Self {
            entries: vec![NavigationEntry {
                url: initial_url.to_string(),
                title: initial_title.to_string(),
                timestamp_epoch_sec: timestamp,
            }],
            current_index: 0,
        }
    }

    pub fn current(&self) -> Option<&NavigationEntry> {
        self.entries.get(self.current_index)
    }

    pub fn can_go_back(&self) -> bool {
        self.current_index > 0
    }

    pub fn can_go_forward(&self) -> bool {
        !self.entries.is_empty() && self.current_index + 1 < self.entries.len()
    }

    pub fn go_back(&mut self) -> Option<&NavigationEntry> {
        if self.can_go_back() {
            self.current_index -= 1;
            self.current()
        } else {
            None
        }
    }

    pub fn go_forward(&mut self) -> Option<&NavigationEntry> {
        if self.can_go_forward() {
            self.current_index += 1;
            self.current()
        } else {
            None
        }
    }

    pub fn navigate_to(&mut self, url: &str, title: &str, timestamp: u64) {
        // Truncate any forward history when navigating from a non-latest entry
        if !self.entries.is_empty() && self.current_index + 1 < self.entries.len() {
            self.entries.truncate(self.current_index + 1);
        }

        self.entries.push(NavigationEntry {
            url: url.to_string(),
            title: title.to_string(),
            timestamp_epoch_sec: timestamp,
        });
        self.current_index = self.entries.len() - 1;
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tab {
    pub id: TabId,
    pub target_id: String,
    pub url: String,
    pub title: String,
    pub is_loading: bool,
    pub history: TabNavigationHistory,
    pub process_id: Option<ProcessId>,
}

impl Tab {
    pub fn new(id: TabId, url: &str, timestamp: u64) -> Self {
        let target_id = format!("page-target-{}", id);
        let title = if url.is_empty() || url == "about:blank" {
            "New Tab".to_string()
        } else {
            url.to_string()
        };

        Self {
            id,
            target_id,
            url: url.to_string(),
            title: title.clone(),
            is_loading: false,
            history: TabNavigationHistory::new(url, &title, timestamp),
            process_id: None,
        }
    }

    pub fn navigate(&mut self, url: &str, title: &str, timestamp: u64) {
        self.url = url.to_string();
        self.title = title.to_string();
        self.is_loading = true;
        self.history.navigate_to(url, title, timestamp);
    }

    pub fn finish_loading(&mut self) {
        self.is_loading = false;
    }
}

#[derive(Debug, Clone, Default)]
pub struct TabStrip {
    tabs: Vec<Tab>,
    active_tab_id: Option<TabId>,
    next_tab_id: TabId,
}

impl TabStrip {
    pub fn new() -> Self {
        Self {
            tabs: Vec::new(),
            active_tab_id: None,
            next_tab_id: 1,
        }
    }

    pub fn open_tab(&mut self, url: &str, timestamp: u64) -> TabId {
        let id = self.next_tab_id;
        self.next_tab_id += 1;

        let tab = Tab::new(id, url, timestamp);
        self.tabs.push(tab);
        self.active_tab_id = Some(id);
        id
    }

    pub fn close_tab(&mut self, id: TabId) -> bool {
        if let Some(pos) = self.tabs.iter().position(|t| t.id == id) {
            self.tabs.remove(pos);

            // Reassign active tab if the closed tab was active
            if self.active_tab_id == Some(id) {
                if self.tabs.is_empty() {
                    self.active_tab_id = None;
                } else if pos < self.tabs.len() {
                    self.active_tab_id = Some(self.tabs[pos].id);
                } else {
                    self.active_tab_id = Some(self.tabs[pos - 1].id);
                }
            }
            true
        } else {
            false
        }
    }

    pub fn activate_tab(&mut self, id: TabId) -> bool {
        if self.tabs.iter().any(|t| t.id == id) {
            self.active_tab_id = Some(id);
            true
        } else {
            false
        }
    }

    pub fn active_tab(&self) -> Option<&Tab> {
        let active_id = self.active_tab_id?;
        self.tabs.iter().find(|t| t.id == active_id)
    }

    pub fn active_tab_mut(&mut self) -> Option<&mut Tab> {
        let active_id = self.active_tab_id?;
        self.tabs.iter_mut().find(|t| t.id == active_id)
    }

    pub fn get_tab(&self, id: TabId) -> Option<&Tab> {
        self.tabs.iter().find(|t| t.id == id)
    }

    pub fn get_tab_mut(&mut self, id: TabId) -> Option<&mut Tab> {
        self.tabs.iter_mut().find(|t| t.id == id)
    }

    pub fn get_tab_by_target(&self, target_id: &str) -> Option<&Tab> {
        self.tabs.iter().find(|t| t.target_id == target_id)
    }

    pub fn tab_count(&self) -> usize {
        self.tabs.len()
    }

    pub fn tabs(&self) -> &[Tab] {
        &self.tabs
    }
}
