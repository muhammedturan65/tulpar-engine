//! Cross-Origin Security Policies (COOP, COEP, CORP, CORB) per W3C / WHATWG specs.

use serde::{Deserialize, Serialize};

/// Cross-Origin-Opener-Policy (COOP) (HTML Spec Section 7.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum CoopPolicy {
    #[default]
    UnsafeNone,
    SameOriginAllowPopups,
    SameOrigin,
}

impl CoopPolicy {
    pub fn from_header(val: &str) -> Self {
        let trimmed = val.trim().to_ascii_lowercase();
        if trimmed == "same-origin" {
            Self::SameOrigin
        } else if trimmed == "same-origin-allow-popups" {
            Self::SameOriginAllowPopups
        } else {
            Self::UnsafeNone
        }
    }
}

/// Cross-Origin-Embedder-Policy (COEP) (HTML Spec Section 7.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum CoepPolicy {
    #[default]
    UnsafeNone,
    RequireCorp,
    Credentialless,
}

impl CoepPolicy {
    pub fn from_header(val: &str) -> Self {
        let trimmed = val.trim().to_ascii_lowercase();
        if trimmed == "require-corp" {
            Self::RequireCorp
        } else if trimmed == "credentialless" {
            Self::Credentialless
        } else {
            Self::UnsafeNone
        }
    }
}

/// Cross-Origin-Resource-Policy (CORP) (Fetch Spec Section 3.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum CorpPolicy {
    #[default]
    SameOrigin,
    SameSite,
    CrossOrigin,
}

impl CorpPolicy {
    pub fn from_header(val: &str) -> Self {
        let trimmed = val.trim().to_ascii_lowercase();
        if trimmed == "cross-origin" {
            Self::CrossOrigin
        } else if trimmed == "same-site" {
            Self::SameSite
        } else {
            Self::SameOrigin
        }
    }
}

/// Cross-Origin Read Blocking (CORB) Engine (W3C Fetch CORB Spec).
pub struct CorbEngine;

impl CorbEngine {
    /// Determines whether a cross-origin response should be blocked from reaching the renderer process.
    /// Protects sensitive HTML, XML, and JSON from being read via side-channel probes (Spectre).
    pub fn should_block_response(
        request_origin: &str,
        response_origin: &str,
        mime_type: &str,
        has_cors_approval: bool,
    ) -> bool {
        // Same-origin is always allowed
        if request_origin == response_origin {
            return false;
        }

        // Responses with valid CORS headers are exempt
        if has_cors_approval {
            return false;
        }

        let mime = mime_type.to_ascii_lowercase();
        // CORB protected sensitive MIME types
        mime.contains("text/html")
            || mime.contains("text/xml")
            || mime.contains("application/xml")
            || mime.contains("application/json")
            || mime.contains("text/json")
    }
}

/// Aggregated cross-origin policy context for a browsing context.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CrossOriginSecurityContext {
    pub coop: CoopPolicy,
    pub coep: CoepPolicy,
}

impl CrossOriginSecurityContext {
    pub fn new(coop: CoopPolicy, coep: CoepPolicy) -> Self {
        Self { coop, coep }
    }

    /// Evaluates if two documents can share a browsing context group or if a process swap is required.
    pub fn requires_browsing_context_group_swap(
        &self,
        target_context: &CrossOriginSecurityContext,
        is_same_origin: bool,
    ) -> bool {
        if self.coop == CoopPolicy::SameOrigin || target_context.coop == CoopPolicy::SameOrigin {
            return !is_same_origin;
        }
        false
    }

    /// Checks if cross-origin isolation is active (`window.crossOriginIsolated` = true).
    pub fn is_cross_origin_isolated(&self) -> bool {
        self.coop == CoopPolicy::SameOrigin && self.coep == CoepPolicy::RequireCorp
    }
}
