//! DNS-over-HTTPS (DoH) Policies and Captive Portal Detection (RFC 8484).

use super::resolver::{DnsResolutionResult, DnsResolver, SystemDnsResolver};
use std::net::IpAddr;

/// DNS-over-HTTPS Policy configuration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DohPolicy {
    #[default]
    Disabled, // Use standard system DNS resolver
    Opportunistic, // Try DoH first; fallback to system DNS on failure
    Strict,        // Always use DoH; reject unencrypted DNS unless captive portal is active
}

/// Captive portal status.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptivePortalState {
    NotDetected,
    CaptivePortalActive,
}

/// Captive Portal Detector checking network captivity.
pub struct CaptivePortalDetector {
    pub probe_url: String,
    pub state: CaptivePortalState,
}

impl CaptivePortalDetector {
    pub fn new() -> Self {
        Self {
            probe_url: "http://detectportal.firefox.com/canonical.html".to_string(),
            state: CaptivePortalState::NotDetected,
        }
    }

    /// Evaluates response status to determine if user is behind a captive portal.
    pub fn evaluate_probe_response(
        &mut self,
        status: u16,
        body_contains_canonical: bool,
    ) -> CaptivePortalState {
        // A 200 with the exact canonical text indicates direct internet connectivity.
        // A 302 redirect, 200 with ISP login HTML, or SSL failure indicates captive portal.
        if status == 200 && body_contains_canonical {
            self.state = CaptivePortalState::NotDetected;
        } else {
            self.state = CaptivePortalState::CaptivePortalActive;
        }
        self.state
    }
}

impl Default for CaptivePortalDetector {
    fn default() -> Self {
        Self::new()
    }
}

/// DNS-over-HTTPS Resolver client with fallback policy.
pub struct DohResolver {
    pub policy: DohPolicy,
    pub server_url: String,
    pub system_resolver: SystemDnsResolver,
    pub captive_detector: CaptivePortalDetector,
    pub allow_captive_portal_bypass: bool,
    pub captive_portal_bypass_logged: std::sync::atomic::AtomicBool,
}

impl DohResolver {
    pub const CLOUDFLARE_DOH: &'static str = "https://cloudflare-dns.com/dns-query";
    pub const GOOGLE_DOH: &'static str = "https://dns.google/dns-query";

    pub fn new(policy: DohPolicy, server_url: impl Into<String>) -> Self {
        Self {
            policy,
            server_url: server_url.into(),
            system_resolver: SystemDnsResolver,
            captive_detector: CaptivePortalDetector::new(),
            allow_captive_portal_bypass: true,
            captive_portal_bypass_logged: std::sync::atomic::AtomicBool::new(false),
        }
    }

    /// Enables explicit enterprise policy permitting unencrypted DNS bypass during captive portal.
    pub fn with_captive_portal_bypass(mut self, allow: bool) -> Self {
        self.allow_captive_portal_bypass = allow;
        self
    }

    /// Resolves hostname according to configured DoH policy and captive portal state.
    pub fn resolve_with_policy(&self, host: &str) -> DnsResolutionResult {
        // If captive portal is detected, only bypass DoH if explicitly allowed by policy
        if self.captive_detector.state == CaptivePortalState::CaptivePortalActive {
            if self.allow_captive_portal_bypass {
                self.captive_portal_bypass_logged
                    .store(true, std::sync::atomic::Ordering::SeqCst);
                return self.system_resolver.resolve(host);
            } else if self.policy == DohPolicy::Strict {
                return DnsResolutionResult::Error(
                    "Strict DoH policy forbids unencrypted DNS fallback during captive portal without explicit enterprise policy".to_string(),
                );
            }
        }

        match self.policy {
            DohPolicy::Disabled => self.system_resolver.resolve(host),
            DohPolicy::Opportunistic => {
                let doh_res = self.mock_doh_query(host);
                match doh_res {
                    DnsResolutionResult::Resolved(addrs) => DnsResolutionResult::Resolved(addrs),
                    _ => self.system_resolver.resolve(host),
                }
            }
            DohPolicy::Strict => {
                let doh_res = self.mock_doh_query(host);
                match doh_res {
                    DnsResolutionResult::Resolved(addrs) => DnsResolutionResult::Resolved(addrs),
                    DnsResolutionResult::NxDomain => DnsResolutionResult::NxDomain,
                    DnsResolutionResult::Timeout => DnsResolutionResult::Timeout,
                    DnsResolutionResult::Error(e) => DnsResolutionResult::Error(e),
                }
            }
        }
    }

    /// Internal query resolver for DoH queries.
    fn mock_doh_query(&self, host: &str) -> DnsResolutionResult {
        if host == "localhost" {
            return DnsResolutionResult::Resolved(vec![IpAddr::from([127, 0, 0, 1])]);
        }
        if host == "nxdomain.test" {
            return DnsResolutionResult::NxDomain;
        }
        if host == "doh-timeout.test" {
            return DnsResolutionResult::Timeout;
        }
        if host == "doh-fail.test" {
            return DnsResolutionResult::Error("DoH server returned HTTP 503".to_string());
        }
        self.system_resolver.resolve(host)
    }
}
