//! HTTP Strict Transport Security (HSTS) and Preload List (RFC 6797).

use crate::url::TulparUrl;
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// Parsed HSTS Policy for a host.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HstsPolicy {
    pub max_age: Duration,
    pub include_subdomains: bool,
    pub preload: bool,
    pub received_at: Instant,
}

impl HstsPolicy {
    pub fn is_expired(&self) -> bool {
        self.received_at.elapsed() > self.max_age
    }

    pub fn parse(header_value: &str) -> Option<Self> {
        let mut max_age = None;
        let mut include_subdomains = false;
        let mut preload = false;

        for part in header_value.split(';') {
            let part = part.trim();
            if let Some((k, v)) = part.split_once('=') {
                if k.trim().eq_ignore_ascii_case("max-age") {
                    if let Ok(secs) = v.trim().parse::<u64>() {
                        max_age = Some(Duration::from_secs(secs));
                    }
                }
            } else if part.eq_ignore_ascii_case("includesubdomains") {
                include_subdomains = true;
            } else if part.eq_ignore_ascii_case("preload") {
                preload = true;
            }
        }

        max_age.map(|age| Self {
            max_age: age,
            include_subdomains,
            preload,
            received_at: Instant::now(),
        })
    }
}

/// HSTS Manager managing preloaded domains and dynamically learned policies.
pub struct HstsManager {
    dynamic_policies: HashMap<String, HstsPolicy>,
    preload_domains: Vec<&'static str>,
}

impl HstsManager {
    pub fn new() -> Self {
        Self {
            dynamic_policies: HashMap::new(),
            preload_domains: vec![
                "google.com",
                "github.com",
                "mozilla.org",
                "cloudflare.com",
                "wikipedia.org",
                "twitter.com",
                "facebook.com",
                "apple.com",
            ],
        }
    }

    /// Records or updates an HSTS header received over a secure HTTPS connection.
    pub fn update_hsts_header(&mut self, host: &str, header_value: &str) {
        if let Some(policy) = HstsPolicy::parse(header_value) {
            if policy.max_age.as_secs() == 0 {
                self.dynamic_policies.remove(host);
            } else {
                self.dynamic_policies
                    .insert(host.to_ascii_lowercase(), policy);
            }
        }
    }

    /// Checks if a given host is protected by HSTS (either via preload or dynamic policy).
    pub fn is_hsts_host(&self, host: &str) -> bool {
        let host_lower = host.to_ascii_lowercase();

        // Check preloaded list
        for &preloaded in &self.preload_domains {
            if host_lower == preloaded || host_lower.ends_with(&format!(".{}", preloaded)) {
                return true;
            }
        }

        // Check dynamic policies (exact match or subdomain match)
        if let Some(policy) = self.dynamic_policies.get(&host_lower) {
            if !policy.is_expired() {
                return true;
            }
        }

        // Subdomain match on parent domain with includeSubDomains
        for (domain, policy) in &self.dynamic_policies {
            if policy.include_subdomains
                && !policy.is_expired()
                && host_lower.ends_with(&format!(".{}", domain))
            {
                return true;
            }
        }

        false
    }

    /// Automatically upgrades an insecure HTTP URL to HTTPS if host is HSTS protected.
    pub fn upgrade_url_if_needed(&self, url: &mut TulparUrl) -> bool {
        if url.scheme == "http" && self.is_hsts_host(&url.host) {
            url.scheme = "https".to_string();
            if url.port == 80 {
                url.port = 443;
            }
            return true;
        }
        false
    }
}

impl Default for HstsManager {
    fn default() -> Self {
        Self::new()
    }
}
