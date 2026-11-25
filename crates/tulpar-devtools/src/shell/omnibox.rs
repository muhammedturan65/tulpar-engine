//! Omnibox and Address Bar Navigation Parser.
//!
//! Classifies input as URL or Search Query, enforces scheme safety,
//! and produces autocompletion suggestions.

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OmniboxAction {
    Navigate(String),
    Search(String),
}

#[derive(Debug, Clone, Default)]
pub struct Omnibox {
    search_engine_url_template: String,
}

impl Omnibox {
    pub fn new() -> Self {
        Self {
            search_engine_url_template: "https://duckduckgo.com/?q={query}".to_string(),
        }
    }

    /// Parses user-typed text in the address bar into an action (Navigate or Search).
    pub fn parse_input(&self, input: &str) -> OmniboxAction {
        let trimmed = input.trim();
        if trimmed.is_empty() {
            return OmniboxAction::Navigate("about:blank".to_string());
        }

        // 1. Explicit standard schemes
        if trimmed.starts_with("http://")
            || trimmed.starts_with("https://")
            || trimmed.starts_with("about:")
            || trimmed.starts_with("file://")
        {
            return OmniboxAction::Navigate(trimmed.to_string());
        }

        // 2. Localhost or IP addresses
        if trimmed.starts_with("localhost")
            || trimmed.starts_with("127.0.0.1")
            || trimmed.starts_with("[::1]")
        {
            return OmniboxAction::Navigate(format!("http://{}", trimmed));
        }

        // 3. Domain detection (contains dot, no spaces, valid looking TLD)
        if !trimmed.contains(' ') && trimmed.contains('.') {
            let parts: Vec<&str> = trimmed.split('.').collect();
            if let Some(tld) = parts.last() {
                // Common TLD check or length check
                if tld.len() >= 2 && tld.chars().all(|c| c.is_alphabetic()) {
                    return OmniboxAction::Navigate(format!("https://{}", trimmed));
                }
            }
        }

        // 4. Default to search query
        let encoded_query = trimmed.replace(' ', "+");
        let search_url = self
            .search_engine_url_template
            .replace("{query}", &encoded_query);
        OmniboxAction::Search(search_url)
    }

    /// Generates autocompletion suggestions matching the prefix.
    pub fn generate_suggestions(&self, prefix: &str, history: &[String]) -> Vec<String> {
        let prefix_clean = prefix.trim().to_ascii_lowercase();
        if prefix_clean.is_empty() {
            return Vec::new();
        }

        let mut results = Vec::new();
        for item in history {
            if item.to_ascii_lowercase().contains(&prefix_clean) && !results.contains(item) {
                results.push(item.clone());
                if results.len() >= 5 {
                    break;
                }
            }
        }
        results
    }
}
