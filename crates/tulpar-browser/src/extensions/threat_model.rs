//! Extension Threat Model and Privilege Escalation Defense (ADR-0030).
//!
//! Intercepts extension API invocations and enforces strict security gates:
//! - Rejects unauthorized API calls when required permissions are not declared.
//! - Prevents content scripts from invoking privileged browser APIs directly.
//! - Guards Native Messaging against arbitrary executable launch.

use crate::extensions::permissions::{
    ExtensionPermissions, PERM_COOKIES, PERM_DECLARATIVE_NET_REQUEST, PERM_DOWNLOADS, PERM_STORAGE,
    PERM_TABS, PERM_WEB_NAVIGATION,
};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExtensionCallerContext {
    BackgroundServiceWorker,
    ExtensionPopup,
    ExtensionOptionsPage,
    ContentScript,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PrivilegeViolation {
    MissingPermission { required: &'static str, api_method: &'static str },
    UnauthorizedCallerContext { context: ExtensionCallerContext, api_method: &'static str },
    MissingHostPermission { target_url: String, api_method: &'static str },
    DisallowedNativeMessagingTarget(String),
}

impl fmt::Display for PrivilegeViolation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingPermission { required, api_method } => write!(
                f,
                "Privilege Escalation Blocked: API method '{}' requires declared permission '{}'",
                api_method, required
            ),
            Self::UnauthorizedCallerContext { context, api_method } => write!(
                f,
                "Privilege Escalation Blocked: Caller context '{:?}' is not permitted to invoke privileged API '{}'",
                context, api_method
            ),
            Self::MissingHostPermission { target_url, api_method } => write!(
                f,
                "Privilege Escalation Blocked: API '{}' denied access to target URL '{}' due to missing host permission",
                api_method, target_url
            ),
            Self::DisallowedNativeMessagingTarget(host) => write!(
                f,
                "Native Messaging Violation: Target native host '{}' is not registered in enterprise whitelist",
                host
            ),
        }
    }
}

impl std::error::Error for PrivilegeViolation {}

/// Security gate validating API calls from extensions.
pub struct ExtensionSecurityGate;

impl ExtensionSecurityGate {
    /// Evaluates whether an extension is permitted to invoke the target API method.
    pub fn authorize_api_call(
        permissions: &ExtensionPermissions,
        caller: ExtensionCallerContext,
        api_method: &'static str,
        target_url: Option<&str>,
    ) -> Result<(), PrivilegeViolation> {
        // 1. Content script restriction: content scripts are strictly forbidden from calling privileged management APIs
        if caller == ExtensionCallerContext::ContentScript {
            match api_method {
                "chrome.tabs.create"
                | "chrome.tabs.remove"
                | "chrome.cookies.get"
                | "chrome.cookies.set"
                | "chrome.declarativeNetRequest.updateDynamicRules"
                | "chrome.downloads.download"
                | "chrome.runtime.sendNativeMessage" => {
                    return Err(PrivilegeViolation::UnauthorizedCallerContext {
                        context: caller,
                        api_method,
                    });
                }
                _ => {}
            }
        }

        // 2. Specific API permission gates
        match api_method {
            "chrome.tabs.query" | "chrome.tabs.create" | "chrome.tabs.remove" => {
                if !permissions.has_permission(PERM_TABS) {
                    return Err(PrivilegeViolation::MissingPermission {
                        required: PERM_TABS,
                        api_method,
                    });
                }
            }
            "chrome.storage.local.get" | "chrome.storage.local.set" | "chrome.storage.sync.get" => {
                if !permissions.has_permission(PERM_STORAGE) {
                    return Err(PrivilegeViolation::MissingPermission {
                        required: PERM_STORAGE,
                        api_method,
                    });
                }
            }
            "chrome.cookies.get" | "chrome.cookies.set" | "chrome.cookies.getAll" => {
                if !permissions.has_permission(PERM_COOKIES) {
                    return Err(PrivilegeViolation::MissingPermission {
                        required: PERM_COOKIES,
                        api_method,
                    });
                }
                if let Some(url) = target_url {
                    if !permissions.has_host_permission(url) {
                        return Err(PrivilegeViolation::MissingHostPermission {
                            target_url: url.to_string(),
                            api_method,
                        });
                    }
                }
            }
            "chrome.declarativeNetRequest.updateDynamicRules"
            | "chrome.declarativeNetRequest.getDynamicRules" => {
                if !permissions.has_permission(PERM_DECLARATIVE_NET_REQUEST) {
                    return Err(PrivilegeViolation::MissingPermission {
                        required: PERM_DECLARATIVE_NET_REQUEST,
                        api_method,
                    });
                }
            }
            "chrome.webNavigation.onCommitted" | "chrome.webNavigation.getFrame" => {
                if !permissions.has_permission(PERM_WEB_NAVIGATION) {
                    return Err(PrivilegeViolation::MissingPermission {
                        required: PERM_WEB_NAVIGATION,
                        api_method,
                    });
                }
            }
            "chrome.downloads.download" => {
                if !permissions.has_permission(PERM_DOWNLOADS) {
                    return Err(PrivilegeViolation::MissingPermission {
                        required: PERM_DOWNLOADS,
                        api_method,
                    });
                }
            }
            _ => {}
        }

        Ok(())
    }

    /// Evaluates a native messaging host target against security whitelist.
    pub fn authorize_native_messaging_host(
        allowed_hosts: &[String],
        target_host: &str,
    ) -> Result<(), PrivilegeViolation> {
        if allowed_hosts.iter().any(|h| h == target_host) {
            Ok(())
        } else {
            Err(PrivilegeViolation::DisallowedNativeMessagingTarget(target_host.to_string()))
        }
    }
}
