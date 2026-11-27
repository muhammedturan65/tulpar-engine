//! Granular Permission System and Host Match Pattern Evaluator (ADR-0030).
//!
//! Enforces Chrome/WebExtension permission boundaries:
//! - Declared static API permissions
//! - Optional runtime permissions
//! - RFC-style Match Patterns for host permissions (`https://*.example.com/*`, `<all_urls>`)

use std::collections::HashSet;

/// Known standard Chrome / WebExtension API permissions.
pub const PERM_STORAGE: &str = "storage";
pub const PERM_TABS: &str = "tabs";
pub const PERM_DECLARATIVE_NET_REQUEST: &str = "declarativeNetRequest";
pub const PERM_ALARMS: &str = "alarms";
pub const PERM_SCRIPTING: &str = "scripting";
pub const PERM_COOKIES: &str = "cookies";
pub const PERM_RUNTIME: &str = "runtime";
pub const PERM_WEB_NAVIGATION: &str = "webNavigation";
pub const PERM_NOTIFICATIONS: &str = "notifications";
pub const PERM_DOWNLOADS: &str = "downloads";
pub const PERM_CONTEXT_MENUS: &str = "contextMenus";

/// Match Pattern for host permissions according to Chrome Extension URL pattern spec.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostMatchPattern {
    pub raw: String,
    pub match_all_urls: bool,
    pub scheme: Option<String>,
    pub host: Option<String>,
    pub path_prefix: Option<String>,
}

impl HostMatchPattern {
    pub fn parse(pattern: &str) -> Result<Self, String> {
        let trimmed = pattern.trim();
        if trimmed == "<all_urls>" {
            return Ok(Self {
                raw: trimmed.to_string(),
                match_all_urls: true,
                scheme: None,
                host: None,
                path_prefix: None,
            });
        }

        // Standard scheme://host/path format
        let parts: Vec<&str> = trimmed.split("://").collect();
        if parts.len() != 2 {
            return Err(format!("Malformed match pattern: missing scheme separator '://' in '{}'", pattern));
        }

        let scheme = parts[0].to_lowercase();
        let rest = parts[1];

        let slash_pos = rest.find('/').unwrap_or(rest.len());
        let host = &rest[..slash_pos];
        let path = if slash_pos < rest.len() { &rest[slash_pos..] } else { "/" };

        Ok(Self {
            raw: trimmed.to_string(),
            match_all_urls: false,
            scheme: Some(scheme),
            host: Some(host.to_lowercase()),
            path_prefix: Some(path.to_string()),
        })
    }

    /// Evaluates whether this match pattern matches a candidate target URL.
    pub fn matches(&self, url: &str) -> bool {
        if self.match_all_urls {
            return url.starts_with("http://") || url.starts_with("https://");
        }

        let parts: Vec<&str> = url.split("://").collect();
        if parts.len() != 2 {
            return false;
        }

        let scheme = parts[0].to_lowercase();
        let rest = parts[1];

        // 1. Check scheme
        if let Some(ref s) = self.scheme {
            if s != "*" && s != &scheme {
                return false;
            }
        }

        let slash_pos = rest.find('/').unwrap_or(rest.len());
        let host = &rest[..slash_pos].to_lowercase();

        // 2. Check host
        if let Some(ref h) = self.host {
            if h == "*" {
                // Matches any host
            } else if h.starts_with("*.") {
                let suffix = &h[2..];
                if host != suffix && !host.ends_with(&format!(".{}", suffix)) {
                    return false;
                }
            } else if h != host {
                return false;
            }
        }

        // 3. Path checking (if pattern has specific path)
        if let Some(ref path_pattern) = self.path_prefix {
            if path_pattern != "/*" && path_pattern != "/" {
                let path = if slash_pos < rest.len() { &rest[slash_pos..] } else { "/" };
                let prefix = path_pattern.trim_end_matches('*');
                if !path.starts_with(prefix) {
                    return false;
                }
            }
        }

        true
    }
}

/// Runtime permission controller for an installed extension.
#[derive(Debug, Clone)]
pub struct ExtensionPermissions {
    declared_permissions: HashSet<String>,
    granted_optional_permissions: HashSet<String>,
    available_optional_permissions: HashSet<String>,
    host_patterns: Vec<HostMatchPattern>,
}

impl ExtensionPermissions {
    pub fn new(
        declared: &[String],
        optional: &[String],
        host_patterns_raw: &[String],
    ) -> Result<Self, String> {
        let mut patterns = Vec::new();
        for p in host_patterns_raw {
            patterns.push(HostMatchPattern::parse(p)?);
        }

        Ok(Self {
            declared_permissions: declared.iter().cloned().collect(),
            granted_optional_permissions: HashSet::new(),
            available_optional_permissions: optional.iter().cloned().collect(),
            host_patterns: patterns,
        })
    }

    /// Checks if a named API permission (e.g. "storage", "tabs") is currently held.
    pub fn has_permission(&self, permission_name: &str) -> bool {
        self.declared_permissions.contains(permission_name)
            || self.granted_optional_permissions.contains(permission_name)
    }

    /// Checks if the extension has permission to access or inject into a target URL.
    pub fn has_host_permission(&self, url: &str) -> bool {
        for pattern in &self.host_patterns {
            if pattern.matches(url) {
                return true;
            }
        }
        false
    }

    /// Grants an optional permission if it was declared in optional_permissions.
    pub fn request_optional_permission(&mut self, permission_name: &str) -> bool {
        if self.available_optional_permissions.contains(permission_name) {
            self.granted_optional_permissions.insert(permission_name.to_string());
            true
        } else {
            false
        }
    }

    /// Revokes an optional permission.
    pub fn revoke_optional_permission(&mut self, permission_name: &str) -> bool {
        self.granted_optional_permissions.remove(permission_name)
    }
}
