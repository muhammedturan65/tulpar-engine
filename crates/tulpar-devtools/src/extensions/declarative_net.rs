//! DeclarativeNetRequest (DNR) Rules Engine.
//! Enables performant, privacy-preserving network blocking without exposing traffic to JS.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DnrActionType {
    Block,
    Redirect,
    Allow,
    UpgradeScheme,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DnrAction {
    pub action_type: DnrActionType,
    pub redirect_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DnrCondition {
    pub url_filter: String,
    pub is_url_filter_case_sensitive: bool,
    pub domains: Vec<String>,
    pub excluded_domains: Vec<String>,
    pub resource_types: Vec<String>, // "script", "image", "xmlhttprequest", "sub_frame"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DnrRule {
    pub id: u32,
    pub priority: u32,
    pub action: DnrAction,
    pub condition: DnrCondition,
}

pub struct DeclarativeNetRequestEngine {
    rules: Vec<DnrRule>,
    matched_rules_count: u64,
}

impl Default for DeclarativeNetRequestEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl DeclarativeNetRequestEngine {
    pub fn new() -> Self {
        Self {
            rules: Vec::new(),
            matched_rules_count: 0,
        }
    }

    /// Adds or updates declarative net rules.
    pub fn add_rule(&mut self, rule: DnrRule) {
        self.rules.retain(|r| r.id != rule.id);
        self.rules.push(rule);
        // Sort descending by priority so highest priority matches first
        self.rules.sort_by_key(|a| std::cmp::Reverse(a.priority));
    }

    /// Evaluates a network request against DNR rules. Returns matching action if any.
    pub fn evaluate_request(
        &mut self,
        url: &str,
        initiator_domain: &str,
        resource_type: &str,
    ) -> Option<DnrAction> {
        let lower_url = url.to_ascii_lowercase();
        let lower_initiator = initiator_domain.to_ascii_lowercase();
        let lower_type = resource_type.to_ascii_lowercase();

        for rule in &self.rules {
            let filter = if rule.condition.is_url_filter_case_sensitive {
                rule.condition.url_filter.clone()
            } else {
                rule.condition.url_filter.to_ascii_lowercase()
            };

            let target_url = if rule.condition.is_url_filter_case_sensitive {
                url
            } else {
                &lower_url
            };

            // URL filter substring or wildcard matching
            let url_matches = if filter.is_empty() || filter == "*" {
                true
            } else if let Some(domain_part) = filter.strip_prefix("||") {
                // Domain anchor prefix
                target_url.contains(domain_part)
            } else {
                target_url.contains(&filter)
            };

            if !url_matches {
                continue;
            }

            // Initiator domain filter
            if !rule.condition.domains.is_empty()
                && !rule
                    .condition
                    .domains
                    .iter()
                    .any(|d| d.to_ascii_lowercase() == lower_initiator)
            {
                continue;
            }

            // Excluded domains
            if rule
                .condition
                .excluded_domains
                .iter()
                .any(|d| d.to_ascii_lowercase() == lower_initiator)
            {
                continue;
            }

            // Resource types
            if !rule.condition.resource_types.is_empty()
                && !rule
                    .condition
                    .resource_types
                    .iter()
                    .any(|t| t.to_ascii_lowercase() == lower_type)
            {
                continue;
            }

            self.matched_rules_count += 1;
            return Some(rule.action.clone());
        }

        None
    }

    pub fn total_rules(&self) -> usize {
        self.rules.len()
    }

    pub fn total_matches(&self) -> u64 {
        self.matched_rules_count
    }
}
