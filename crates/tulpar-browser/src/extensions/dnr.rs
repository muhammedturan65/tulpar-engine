//! DeclarativeNetRequest (DNR) Rule Engine (ADR-0030).
//!
//! Implements W3C / Chrome Manifest V3 DeclarativeNetRequest API:
//! - Guaranteed static and dynamic rule limits.
//! - Rule priority sorting and resolution.
//! - Actions: Block, Allow, Redirect, ModifyHeaders.
//! - Condition matching: URL filter (prefix, wildcard, domain inclusion/exclusion, resource types).

use serde::{Deserialize, Serialize};
use std::fmt;

pub const MAX_STATIC_RULES: usize = 30_000;
pub const MAX_DYNAMIC_RULES: usize = 5_000;
pub const MAX_SESSION_RULES: usize = 5_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResourceType {
    MainFrame,
    SubFrame,
    Stylesheet,
    Script,
    Image,
    Font,
    XmlHttpRequest,
    Ping,
    Other,
}

impl ResourceType {
    pub fn parse(s: &str) -> Option<Self> {
        match s.to_lowercase().as_str() {
            "main_frame" => Some(Self::MainFrame),
            "sub_frame" => Some(Self::SubFrame),
            "stylesheet" => Some(Self::Stylesheet),
            "script" => Some(Self::Script),
            "image" => Some(Self::Image),
            "font" => Some(Self::Font),
            "xmlhttprequest" => Some(Self::XmlHttpRequest),
            "ping" => Some(Self::Ping),
            "other" => Some(Self::Other),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum RuleAction {
    Block,
    Allow,
    Redirect { url: String },
    ModifyHeaders {
        #[serde(default)]
        response_headers: Vec<HeaderModification>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeaderModification {
    pub header: String,
    pub operation: HeaderOperation,
    pub value: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HeaderOperation {
    Append,
    Set,
    Remove,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuleCondition {
    #[serde(default)]
    pub url_filter: Option<String>,
    #[serde(default)]
    pub is_url_filter_case_sensitive: bool,
    #[serde(default)]
    pub domains: Vec<String>,
    #[serde(default)]
    pub excluded_domains: Vec<String>,
    #[serde(default)]
    pub resource_types: Vec<ResourceType>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DnrRule {
    pub id: u32,
    #[serde(default = "default_priority")]
    pub priority: u32,
    pub action: RuleAction,
    pub condition: RuleCondition,
}

fn default_priority() -> u32 {
    1
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DnrDecision {
    Pass,
    Block { rule_id: u32 },
    Allow { rule_id: u32 },
    Redirect { rule_id: u32, target_url: String },
    ModifyHeaders { rule_id: u32, modifications: Vec<HeaderModification> },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DnrError {
    QuotaExceeded { limit: usize, attempted: usize },
    DuplicateRuleId(u32),
    InvalidRule(String),
}

impl fmt::Display for DnrError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::QuotaExceeded { limit, attempted } => write!(
                f,
                "DNR Quota Exceeded: attempted rule count {} exceeds maximum allowed limit {}",
                attempted, limit
            ),
            Self::DuplicateRuleId(id) => write!(f, "Duplicate DNR rule id {}", id),
            Self::InvalidRule(msg) => write!(f, "Invalid DNR rule definition: {}", msg),
        }
    }
}

impl std::error::Error for DnrError {}

/// DeclarativeNetRequest Engine managing active rules and network interception.
#[derive(Debug, Clone, Default)]
pub struct DnrEngine {
    rules: Vec<DnrRule>,
}

impl DnrEngine {
    pub fn new() -> Self {
        Self { rules: Vec::new() }
    }

    pub fn rule_count(&self) -> usize {
        self.rules.len()
    }

    pub fn add_rule(&mut self, rule: DnrRule) -> Result<(), DnrError> {
        if self.rules.len() >= MAX_DYNAMIC_RULES {
            return Err(DnrError::QuotaExceeded {
                limit: MAX_DYNAMIC_RULES,
                attempted: self.rules.len() + 1,
            });
        }
        if self.rules.iter().any(|r| r.id == rule.id) {
            return Err(DnrError::DuplicateRuleId(rule.id));
        }
        self.rules.push(rule);
        // Keep rules sorted by priority descending so highest priority is evaluated first
        self.rules.sort_by(|a, b| b.priority.cmp(&a.priority));
        Ok(())
    }

    pub fn add_rules(&mut self, rules: Vec<DnrRule>) -> Result<(), DnrError> {
        for rule in rules {
            self.add_rule(rule)?;
        }
        Ok(())
    }

    /// Evaluates a candidate network request against active DNR rules.
    pub fn evaluate(
        &self,
        url: &str,
        resource_type: ResourceType,
        initiator_domain: Option<&str>,
    ) -> DnrDecision {
        for rule in &self.rules {
            if self.matches_condition(&rule.condition, url, resource_type, initiator_domain) {
                match &rule.action {
                    RuleAction::Allow => return DnrDecision::Allow { rule_id: rule.id },
                    RuleAction::Block => return DnrDecision::Block { rule_id: rule.id },
                    RuleAction::Redirect { url: target } => {
                        return DnrDecision::Redirect {
                            rule_id: rule.id,
                            target_url: target.clone(),
                        }
                    }
                    RuleAction::ModifyHeaders { response_headers } => {
                        return DnrDecision::ModifyHeaders {
                            rule_id: rule.id,
                            modifications: response_headers.clone(),
                        }
                    }
                }
            }
        }
        DnrDecision::Pass
    }

    fn matches_condition(
        &self,
        cond: &RuleCondition,
        url: &str,
        resource_type: ResourceType,
        initiator_domain: Option<&str>,
    ) -> bool {
        // 1. Resource type filter
        if !cond.resource_types.is_empty() && !cond.resource_types.contains(&resource_type) {
            return false;
        }

        // 2. Initiator domain filtering
        if let Some(domain) = initiator_domain {
            if !cond.excluded_domains.is_empty() && cond.excluded_domains.iter().any(|d| d == domain) {
                return false;
            }
            if !cond.domains.is_empty() && !cond.domains.iter().any(|d| d == domain) {
                return false;
            }
        }

        // 3. URL filter matching
        if let Some(ref filter) = cond.url_filter {
            let filter_str = if cond.is_url_filter_case_sensitive {
                filter.clone()
            } else {
                filter.to_lowercase()
            };
            let target_url = if cond.is_url_filter_case_sensitive {
                url.to_string()
            } else {
                url.to_lowercase()
            };

            if filter_str.starts_with("||") {
                // Hostname anchor (e.g. ||adservice.google.com)
                let host_pattern = filter_str.trim_start_matches("||").trim_end_matches('^');
                if !target_url.contains(host_pattern) {
                    return false;
                }
            } else if filter_str.contains('*') {
                // Wildcard matching
                let segments: Vec<&str> = filter_str.split('*').collect();
                let mut current_pos = 0;
                for seg in segments {
                    if seg.is_empty() {
                        continue;
                    }
                    if let Some(idx) = target_url[current_pos..].find(seg) {
                        current_pos += idx + seg.len();
                    } else {
                        return false;
                    }
                }
            } else if !target_url.contains(&filter_str) {
                return false;
            }
        }

        true
    }
}
