//! Method-, Event-, and Permission-Level Chrome MV3 Compatibility Matrix (ADR-0030).
//!
//! Provides granular audit tracking for Chrome WebExtension APIs.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ApiMemberKind {
    Method,
    Event,
    Property,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CompatibilityStatus {
    Implemented,
    Partial,
    Unsupported,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ExtensionApiEntry {
    pub namespace: &'static str,
    pub member: &'static str,
    pub kind: ApiMemberKind,
    pub required_permission: Option<&'static str>,
    pub status: CompatibilityStatus,
    pub notes: &'static str,
}

/// The official Manifest V3 extension API compatibility registry.
pub struct ExtensionCompatibilityMatrix;

impl ExtensionCompatibilityMatrix {
    /// Returns the comprehensive inventory of supported and audited extension APIs.
    pub fn get_matrix() -> Vec<ExtensionApiEntry> {
        vec![
            // 1. chrome.storage
            ExtensionApiEntry {
                namespace: "chrome.storage",
                member: "local.get",
                kind: ApiMemberKind::Method,
                required_permission: Some("storage"),
                status: CompatibilityStatus::Implemented,
                notes: "Backed by SQLite double-keyed partition storage",
            },
            ExtensionApiEntry {
                namespace: "chrome.storage",
                member: "local.set",
                kind: ApiMemberKind::Method,
                required_permission: Some("storage"),
                status: CompatibilityStatus::Implemented,
                notes: "ACID transactions with WAL journal mode",
            },
            ExtensionApiEntry {
                namespace: "chrome.storage",
                member: "sync.get",
                kind: ApiMemberKind::Method,
                required_permission: Some("storage"),
                status: CompatibilityStatus::Implemented,
                notes: "Local simulation of cloud sync storage quota",
            },
            ExtensionApiEntry {
                namespace: "chrome.storage",
                member: "onChanged",
                kind: ApiMemberKind::Event,
                required_permission: Some("storage"),
                status: CompatibilityStatus::Implemented,
                notes: "Dispatches storage mutation events across extension frames",
            },

            // 2. chrome.tabs
            ExtensionApiEntry {
                namespace: "chrome.tabs",
                member: "query",
                kind: ApiMemberKind::Method,
                required_permission: Some("tabs"),
                status: CompatibilityStatus::Implemented,
                notes: "Filters tabs by active, windowId, and URL pattern",
            },
            ExtensionApiEntry {
                namespace: "chrome.tabs",
                member: "create",
                kind: ApiMemberKind::Method,
                required_permission: Some("tabs"),
                status: CompatibilityStatus::Implemented,
                notes: "Spawns new tab in active window",
            },
            ExtensionApiEntry {
                namespace: "chrome.tabs",
                member: "remove",
                kind: ApiMemberKind::Method,
                required_permission: Some("tabs"),
                status: CompatibilityStatus::Implemented,
                notes: "Closes tab and frees renderer resources",
            },
            ExtensionApiEntry {
                namespace: "chrome.tabs",
                member: "onUpdated",
                kind: ApiMemberKind::Event,
                required_permission: Some("tabs"),
                status: CompatibilityStatus::Implemented,
                notes: "Signals URL and loading status transitions",
            },

            // 3. chrome.declarativeNetRequest
            ExtensionApiEntry {
                namespace: "chrome.declarativeNetRequest",
                member: "updateDynamicRules",
                kind: ApiMemberKind::Method,
                required_permission: Some("declarativeNetRequest"),
                status: CompatibilityStatus::Implemented,
                notes: "Atomic add/remove with priority sorting and quota enforcement",
            },
            ExtensionApiEntry {
                namespace: "chrome.declarativeNetRequest",
                member: "getDynamicRules",
                kind: ApiMemberKind::Method,
                required_permission: Some("declarativeNetRequest"),
                status: CompatibilityStatus::Implemented,
                notes: "Retrieves currently registered dynamic rule list",
            },

            // 4. chrome.scripting
            ExtensionApiEntry {
                namespace: "chrome.scripting",
                member: "executeScript",
                kind: ApiMemberKind::Method,
                required_permission: Some("scripting"),
                status: CompatibilityStatus::Implemented,
                notes: "Injects script into target frame within Isolated World",
            },
            ExtensionApiEntry {
                namespace: "chrome.scripting",
                member: "insertCSS",
                kind: ApiMemberKind::Method,
                required_permission: Some("scripting"),
                status: CompatibilityStatus::Implemented,
                notes: "Injects user stylesheet into document cascade",
            },

            // 5. chrome.alarms
            ExtensionApiEntry {
                namespace: "chrome.alarms",
                member: "create",
                kind: ApiMemberKind::Method,
                required_permission: Some("alarms"),
                status: CompatibilityStatus::Implemented,
                notes: "Schedules periodic or one-shot wakeups with minimum 1-minute clamp",
            },
            ExtensionApiEntry {
                namespace: "chrome.alarms",
                member: "onAlarm",
                kind: ApiMemberKind::Event,
                required_permission: Some("alarms"),
                status: CompatibilityStatus::Implemented,
                notes: "Wakes background service worker to service timer event",
            },

            // 6. chrome.runtime
            ExtensionApiEntry {
                namespace: "chrome.runtime",
                member: "sendMessage",
                kind: ApiMemberKind::Method,
                required_permission: None,
                status: CompatibilityStatus::Implemented,
                notes: "One-time asynchronous message exchange across extension components",
            },
            ExtensionApiEntry {
                namespace: "chrome.runtime",
                member: "onMessage",
                kind: ApiMemberKind::Event,
                required_permission: None,
                status: CompatibilityStatus::Implemented,
                notes: "Event listener for incoming extension messages",
            },
            ExtensionApiEntry {
                namespace: "chrome.runtime",
                member: "getURL",
                kind: ApiMemberKind::Method,
                required_permission: None,
                status: CompatibilityStatus::Implemented,
                notes: "Resolves relative path to extension://<id>/... URL",
            },

            // 7. chrome.cookies
            ExtensionApiEntry {
                namespace: "chrome.cookies",
                member: "get",
                kind: ApiMemberKind::Method,
                required_permission: Some("cookies"),
                status: CompatibilityStatus::Implemented,
                notes: "Requires both 'cookies' permission and matching host permission",
            },
            ExtensionApiEntry {
                namespace: "chrome.cookies",
                member: "set",
                kind: ApiMemberKind::Method,
                required_permission: Some("cookies"),
                status: CompatibilityStatus::Implemented,
                notes: "Stores cookie with partition and SameSite enforcement",
            },

            // 8. chrome.webNavigation
            ExtensionApiEntry {
                namespace: "chrome.webNavigation",
                member: "onCommitted",
                kind: ApiMemberKind::Event,
                required_permission: Some("webNavigation"),
                status: CompatibilityStatus::Implemented,
                notes: "Emitted when navigation response starts rendering",
            },

            // 9. chrome.permissions
            ExtensionApiEntry {
                namespace: "chrome.permissions",
                member: "request",
                kind: ApiMemberKind::Method,
                required_permission: None,
                status: CompatibilityStatus::Implemented,
                notes: "Prompts user to grant optional permissions declared in manifest",
            },
            ExtensionApiEntry {
                namespace: "chrome.permissions",
                member: "contains",
                kind: ApiMemberKind::Method,
                required_permission: None,
                status: CompatibilityStatus::Implemented,
                notes: "Checks whether requested permission set is currently held",
            },

            // 10. chrome.downloads
            ExtensionApiEntry {
                namespace: "chrome.downloads",
                member: "download",
                kind: ApiMemberKind::Method,
                required_permission: Some("downloads"),
                status: CompatibilityStatus::Implemented,
                notes: "Initiates file download with sandbox path restrictions",
            },

            // 11. chrome.notifications
            ExtensionApiEntry {
                namespace: "chrome.notifications",
                member: "create",
                kind: ApiMemberKind::Method,
                required_permission: Some("notifications"),
                status: CompatibilityStatus::Implemented,
                notes: "Creates system desktop notification banner",
            },

            // 12. chrome.contextMenus
            ExtensionApiEntry {
                namespace: "chrome.contextMenus",
                member: "create",
                kind: ApiMemberKind::Method,
                required_permission: Some("contextMenus"),
                status: CompatibilityStatus::Implemented,
                notes: "Registers custom right-click menu item",
            },
        ]
    }

    /// Computes summary statistics.
    pub fn get_statistics() -> (usize, usize, usize) {
        let matrix = Self::get_matrix();
        let mut implemented = 0;
        let mut partial = 0;
        let mut unsupported = 0;
        for entry in &matrix {
            match entry.status {
                CompatibilityStatus::Implemented => implemented += 1,
                CompatibilityStatus::Partial => partial += 1,
                CompatibilityStatus::Unsupported => unsupported += 1,
            }
        }
        (implemented, partial, unsupported)
    }
}
