//! Browser Session History and Navigation Lifecycle Controller.

use crate::url::TulparUrl;

/// Lifecycle state of a document navigation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NavigationState {
    #[default]
    Initial,
    Loading,
    Committed,
    Aborted,
    Failed,
}

/// An individual entry in the session history stack.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryEntry {
    pub url: TulparUrl,
    pub title: String,
    pub document_id: Option<u64>,
}

impl HistoryEntry {
    pub fn new(url: TulparUrl, title: impl Into<String>) -> Self {
        Self {
            url,
            title: title.into(),
            document_id: None,
        }
    }
}

/// Manages joint session history traversal and navigation states.
#[derive(Debug, Clone, Default)]
pub struct NavigationController {
    entries: Vec<HistoryEntry>,
    current_index: Option<usize>,
    state: NavigationState,
}

impl NavigationController {
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
            current_index: None,
            state: NavigationState::Initial,
        }
    }

    pub fn state(&self) -> NavigationState {
        self.state
    }

    pub fn set_state(&mut self, state: NavigationState) {
        self.state = state;
    }

    pub fn current_entry(&self) -> Option<&HistoryEntry> {
        self.current_index.and_then(|idx| self.entries.get(idx))
    }

    pub fn current_url(&self) -> Option<&TulparUrl> {
        self.current_entry().map(|e| &e.url)
    }

    pub fn history_length(&self) -> usize {
        self.entries.len()
    }

    pub fn abort(&mut self) {
        self.state = NavigationState::Aborted;
    }

    pub fn current_index(&self) -> Option<usize> {
        self.current_index
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Pushes a new navigation target, discarding any existing forward history entries per HTML §7.5.
    pub fn navigate_to(&mut self, url: TulparUrl, title: impl Into<String>) {
        if let Some(idx) = self.current_index {
            // Truncate any forward history entries
            self.entries.truncate(idx + 1);
        }

        self.entries.push(HistoryEntry::new(url, title));
        self.current_index = Some(self.entries.len() - 1);
        self.state = NavigationState::Committed;
    }

    pub fn can_go_back(&self) -> bool {
        match self.current_index {
            Some(idx) => idx > 0,
            None => false,
        }
    }

    pub fn can_go_forward(&self) -> bool {
        match self.current_index {
            Some(idx) => idx + 1 < self.entries.len(),
            None => false,
        }
    }

    /// Moves one step back in session history.
    pub fn go_back(&mut self) -> Option<&HistoryEntry> {
        if self.can_go_back() {
            let idx = self.current_index.unwrap() - 1;
            self.current_index = Some(idx);
            self.state = NavigationState::Committed;
            Some(&self.entries[idx])
        } else {
            None
        }
    }

    /// Moves one step forward in session history.
    pub fn go_forward(&mut self) -> Option<&HistoryEntry> {
        if self.can_go_forward() {
            let idx = self.current_index.unwrap() + 1;
            self.current_index = Some(idx);
            self.state = NavigationState::Committed;
            Some(&self.entries[idx])
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_navigation_history_back_forward_and_truncation() {
        let mut nav = NavigationController::new();
        assert!(!nav.can_go_back());
        assert!(!nav.can_go_forward());

        let u1 = TulparUrl::parse("https://example.com/page1").unwrap();
        let u2 = TulparUrl::parse("https://example.com/page2").unwrap();
        let u3 = TulparUrl::parse("https://example.com/page3").unwrap();

        nav.navigate_to(u1, "Page 1");
        nav.navigate_to(u2, "Page 2");
        nav.navigate_to(u3, "Page 3");

        assert_eq!(nav.len(), 3);
        assert_eq!(nav.current_entry().unwrap().title, "Page 3");
        assert!(nav.can_go_back());
        assert!(!nav.can_go_forward());

        // Back to Page 2
        let back1 = nav.go_back().unwrap();
        assert_eq!(back1.title, "Page 2");
        assert!(nav.can_go_back());
        assert!(nav.can_go_forward());

        // Navigate to new Page 4 -> drops Page 3 from forward history!
        let u4 = TulparUrl::parse("https://example.com/page4").unwrap();
        nav.navigate_to(u4, "Page 4");

        assert_eq!(nav.len(), 3); // [Page 1, Page 2, Page 4]
        assert_eq!(nav.current_entry().unwrap().title, "Page 4");
        assert!(!nav.can_go_forward());
    }
}
