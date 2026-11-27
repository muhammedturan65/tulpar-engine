//! Navigation history tracking, search, and clearing.
//! Conforms to M021 browser shell requirements.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub id: u64,
    pub url: String,
    pub title: String,
    pub visit_count: u32,
    pub last_visit_timestamp: u64,
}

pub struct HistoryManager {
    next_id: u64,
    entries: Vec<HistoryEntry>,
}

impl Default for HistoryManager {
    fn default() -> Self {
        Self::new()
    }
}

impl HistoryManager {
    pub fn new() -> Self {
        Self {
            next_id: 1,
            entries: Vec::new(),
        }
    }

    /// Records a URL visit. If URL already exists, increments visit count and updates title and timestamp.
    pub fn record_visit(&mut self, url: &str, title: &str, timestamp: u64) {
        if let Some(entry) = self.entries.iter_mut().find(|e| e.url == url) {
            entry.visit_count += 1;
            entry.last_visit_timestamp = timestamp;
            if !title.is_empty() {
                entry.title = title.to_string();
            }
        } else {
            let id = self.next_id;
            self.next_id += 1;
            self.entries.push(HistoryEntry {
                id,
                url: url.to_string(),
                title: title.to_string(),
                visit_count: 1,
                last_visit_timestamp: timestamp,
            });
        }
    }

    /// Searches history by URL or title substring.
    pub fn search(&self, query: &str) -> Vec<&HistoryEntry> {
        let q = query.to_lowercase();
        self.entries
            .iter()
            .filter(|e| e.url.to_lowercase().contains(&q) || e.title.to_lowercase().contains(&q))
            .collect()
    }

    /// Clears entries older than a specific timestamp.
    pub fn clear_range(&mut self, start_ts: u64, end_ts: u64) {
        self.entries
            .retain(|e| e.last_visit_timestamp < start_ts || e.last_visit_timestamp > end_ts);
    }

    /// Clears all history entries.
    pub fn clear_all(&mut self) {
        self.entries.clear();
    }

    pub fn total_entries(&self) -> usize {
        self.entries.len()
    }
}
