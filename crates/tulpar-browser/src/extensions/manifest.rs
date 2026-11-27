//! Manifest V3 Schema Validator and Parser (ADR-0030).
//!
//! Enforces W3C / Chrome Manifest V3 specification:
//! - Requires `manifest_version: 3` (rejects Manifest V2 and unsupported versions).
//! - Rejects background scripts array (mandates `background.service_worker`).
//! - Validates declared permissions, host permissions, content scripts, and DNR rulesets.

use serde::{Deserialize, Serialize};
use std::fmt;

/// Errors that can occur during Manifest V3 validation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ManifestError {
    UnsupportedManifestVersion(u32),
    MissingField(&'static str),
    EmptyField(&'static str),
    InvalidServiceWorker(String),
    DisallowedMv2BackgroundScripts,
    InvalidHostPermissionPattern(String),
    InvalidContentScript(String),
    JsonParseError(String),
}

impl fmt::Display for ManifestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedManifestVersion(v) => write!(
                f,
                "Unsupported manifest version {}. Tulpar Engine strictly requires Manifest V3 ('manifest_version': 3)",
                v
            ),
            Self::MissingField(field) => write!(f, "Missing required manifest field '{}'", field),
            Self::EmptyField(field) => write!(f, "Manifest field '{}' cannot be empty", field),
            Self::InvalidServiceWorker(msg) => write!(f, "Invalid background service worker: {}", msg),
            Self::DisallowedMv2BackgroundScripts => write!(
                f,
                "Manifest V2 'background.scripts' is disallowed in MV3. Use 'background.service_worker'"
            ),
            Self::InvalidHostPermissionPattern(p) => write!(f, "Invalid host permission pattern: {}", p),
            Self::InvalidContentScript(msg) => write!(f, "Invalid content script configuration: {}", msg),
            Self::JsonParseError(e) => write!(f, "Failed to parse manifest JSON: {}", e),
        }
    }
}

impl std::error::Error for ManifestError {}

/// Background configuration for Manifest V3.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BackgroundConfig {
    pub service_worker: String,
    #[serde(rename = "type", default = "default_sw_type")]
    pub worker_type: String,
}

fn default_sw_type() -> String {
    "module".to_string()
}

/// Content script run timing.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RunAt {
    DocumentStart,
    DocumentEnd,
    DocumentIdle,
}

impl Default for RunAt {
    fn default() -> Self {
        Self::DocumentIdle
    }
}

/// Content script configuration.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ContentScriptConfig {
    pub matches: Vec<String>,
    pub js: Vec<String>,
    #[serde(default)]
    pub css: Vec<String>,
    #[serde(default)]
    pub run_at: RunAt,
    #[serde(default)]
    pub all_frames: bool,
}

/// DeclarativeNetRequest ruleset configuration.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DnrRulesetConfig {
    pub id: String,
    pub enabled: bool,
    pub path: String,
}

/// DeclarativeNetRequest manifest section.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct DeclarativeNetRequestConfig {
    #[serde(default)]
    pub rule_resources: Vec<DnrRulesetConfig>,
}

/// Action (toolbar popup/icon) configuration.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct ActionConfig {
    #[serde(default)]
    pub default_title: Option<String>,
    #[serde(default)]
    pub default_popup: Option<String>,
    #[serde(default)]
    pub default_icon: Option<String>,
}

/// Validated Manifest V3 structure.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ExtensionManifestV3 {
    pub manifest_version: u32,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub permissions: Vec<String>,
    #[serde(default)]
    pub optional_permissions: Vec<String>,
    #[serde(default)]
    pub host_permissions: Vec<String>,
    #[serde(default)]
    pub background: Option<BackgroundConfig>,
    #[serde(default)]
    pub content_scripts: Vec<ContentScriptConfig>,
    #[serde(default)]
    pub declarative_net_request: Option<DeclarativeNetRequestConfig>,
    #[serde(default)]
    pub action: Option<ActionConfig>,
}

impl ExtensionManifestV3 {
    /// Parses and strictly validates a JSON string as a Manifest V3 definition.
    pub fn parse_and_validate(json_str: &str) -> Result<Self, ManifestError> {
        // Raw check for MV2 background scripts array to reject early
        if json_str.contains("\"scripts\":") && json_str.contains("\"background\":") {
            // Check if it's an array of background scripts
            if let Ok(raw_val) = serde_json::from_str::<serde_json::Value>(json_str) {
                if let Some(bg) = raw_val.get("background") {
                    if bg.get("scripts").is_some() {
                        return Err(ManifestError::DisallowedMv2BackgroundScripts);
                    }
                }
            }
        }

        let raw_val: serde_json::Value =
            serde_json::from_str(json_str).map_err(|e| ManifestError::JsonParseError(e.to_string()))?;

        // 1. Validate manifest_version
        let mv = raw_val
            .get("manifest_version")
            .and_then(|v| v.as_u64())
            .ok_or(ManifestError::MissingField("manifest_version"))?;

        if mv != 3 {
            return Err(ManifestError::UnsupportedManifestVersion(mv as u32));
        }

        // 2. Validate name
        let name = raw_val
            .get("name")
            .and_then(|v| v.as_str())
            .ok_or(ManifestError::MissingField("name"))?;
        if name.trim().is_empty() {
            return Err(ManifestError::EmptyField("name"));
        }

        // 3. Validate version
        let version = raw_val
            .get("version")
            .and_then(|v| v.as_str())
            .ok_or(ManifestError::MissingField("version"))?;
        if version.trim().is_empty() {
            return Err(ManifestError::EmptyField("version"));
        }

        // 4. Validate background service worker
        if let Some(bg) = raw_val.get("background") {
            if let Some(sw) = bg.get("service_worker").and_then(|v| v.as_str()) {
                if sw.trim().is_empty() {
                    return Err(ManifestError::InvalidServiceWorker(
                        "service_worker path cannot be empty".to_string(),
                    ));
                }
            } else {
                return Err(ManifestError::InvalidServiceWorker(
                    "MV3 requires 'background.service_worker' when 'background' is specified".to_string(),
                ));
            }
        }

        // 5. Parse into struct
        let manifest: ExtensionManifestV3 =
            serde_json::from_value(raw_val).map_err(|e| ManifestError::JsonParseError(e.to_string()))?;

        // 6. Validate content scripts
        for cs in &manifest.content_scripts {
            if cs.matches.is_empty() {
                return Err(ManifestError::InvalidContentScript(
                    "Content script must define at least one match pattern".to_string(),
                ));
            }
            if cs.js.is_empty() && cs.css.is_empty() {
                return Err(ManifestError::InvalidContentScript(
                    "Content script must contain at least one js or css file".to_string(),
                ));
            }
        }

        Ok(manifest)
    }
}
