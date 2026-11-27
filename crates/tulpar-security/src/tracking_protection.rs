//! Tracking Protection and Third-Party Cookie Partitioning Policy.
//! Conforms to M023:
//! - Third-party cookie restrictions and mandatory CHIPS storage partitioning.
//! - Known tracker blocklist matching.
//! - Per-origin exception allowlist UX.

use std::collections::HashSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackingProtectionDecision {
    Allow,
    BlockTrackerRequest,
    PartitionStorageOnly,
}

pub struct TrackingProtectionEngine {
    pub enabled: bool,
    known_trackers: HashSet<String>,
    user_exceptions_allowlist: HashSet<String>,
    blocked_trackers_count: u64,
}

impl Default for TrackingProtectionEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl TrackingProtectionEngine {
    pub fn new() -> Self {
        let mut engine = Self {
            enabled: true,
            known_trackers: HashSet::new(),
            user_exceptions_allowlist: HashSet::new(),
            blocked_trackers_count: 0,
        };
        engine.populate_default_tracker_list();
        engine
    }

    /// Evaluates a network request or cookie access for tracking prevention.
    pub fn evaluate_request(
        &mut self,
        request_domain: &str,
        top_level_domain: &str,
        is_third_party: bool,
    ) -> TrackingProtectionDecision {
        if !self.enabled {
            return TrackingProtectionDecision::Allow;
        }

        let req_dom = request_domain.to_ascii_lowercase();
        let top_dom = top_level_domain.to_ascii_lowercase();

        // 1. Check user exception allowlist
        if self.user_exceptions_allowlist.contains(&top_dom)
            || self.user_exceptions_allowlist.contains(&req_dom)
        {
            return TrackingProtectionDecision::Allow;
        }

        // 2. First-party requests are always allowed
        if !is_third_party || req_dom == top_dom {
            return TrackingProtectionDecision::Allow;
        }

        // 3. Known tracker check
        if self.is_known_tracker(&req_dom) {
            self.blocked_trackers_count += 1;
            return TrackingProtectionDecision::BlockTrackerRequest;
        }

        // 4. Unlisted third-party content must have partitioned storage (CHIPS)
        TrackingProtectionDecision::PartitionStorageOnly
    }

    /// Adds an origin to user exception allowlist.
    pub fn add_exception(&mut self, domain: &str) {
        self.user_exceptions_allowlist
            .insert(domain.to_ascii_lowercase());
    }

    /// Adds a domain to known trackers list.
    pub fn add_tracker(&mut self, domain: &str) {
        self.known_trackers.insert(domain.to_ascii_lowercase());
    }

    /// Removes an origin from user exception allowlist.
    pub fn remove_exception(&mut self, domain: &str) {
        self.user_exceptions_allowlist
            .remove(&domain.to_ascii_lowercase());
    }

    pub fn is_known_tracker(&self, domain: &str) -> bool {
        let d = domain.to_ascii_lowercase();
        self.known_trackers
            .iter()
            .any(|tracker| d == *tracker || d.ends_with(&format!(".{}", tracker)))
    }

    pub fn total_blocked(&self) -> u64 {
        self.blocked_trackers_count
    }

    fn populate_default_tracker_list(&mut self) {
        let trackers = [
            "doubleclick.net",
            "google-analytics.com",
            "facebook.com/tr",
            "criteo.com",
            "adnxs.com",
            "quantserve.com",
            "scorecardresearch.com",
            "hotjar.com",
        ];
        for t in trackers {
            self.known_trackers.insert(t.to_string());
        }
    }
}
