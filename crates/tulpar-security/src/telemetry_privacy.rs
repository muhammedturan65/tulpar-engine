//! Telemetry Policy, Opt-In Crash Reporting, PII Scrubbing, and Private Browsing Guarantees.
//! Conforms to M023:
//! - Telemetry strictly disabled by default.
//! - Crash reporting requires explicit opt-in with automated PII scrubbing (user paths, tokens).
//! - Documented limits of Private Browsing (dispelling deceptive "no trace" marketing).

use crate::redaction::SensitiveDataRedactor;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrivacySettings {
    pub telemetry_enabled: bool,
    pub crash_reporting_enabled: bool,
    pub crash_retention_days: u32,
}

impl Default for PrivacySettings {
    fn default() -> Self {
        Self {
            telemetry_enabled: false,       // STRICTLY OFF BY DEFAULT
            crash_reporting_enabled: false, // OPT-IN REQUIRED
            crash_retention_days: 7,        // Maximum 7 days retention
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScrubbedCrashReport {
    pub crash_id: String,
    pub timestamp: u64,
    pub sanitized_stack_trace: String,
    pub memory_dump_redacted: bool,
    pub os_version: String,
}

pub struct TelemetryPrivacyManager {
    pub settings: PrivacySettings,
}

impl Default for TelemetryPrivacyManager {
    fn default() -> Self {
        Self::new(PrivacySettings::default())
    }
}

impl TelemetryPrivacyManager {
    pub fn new(settings: PrivacySettings) -> Self {
        Self { settings }
    }

    /// Prepares a crash report, strictly scrubbing any Personally Identifiable Information (PII).
    pub fn prepare_crash_report(
        &self,
        crash_id: impl Into<String>,
        timestamp: u64,
        raw_stack_trace: &str,
        os_version: &str,
    ) -> Result<ScrubbedCrashReport, &'static str> {
        if !self.settings.crash_reporting_enabled {
            return Err("Crash reporting is disabled by user policy");
        }

        // Scrub sensitive tokens, local disk paths, URLs, and user directories
        let mut sanitized = SensitiveDataRedactor::redact_text(raw_stack_trace);
        sanitized = sanitize_user_file_paths(&sanitized);

        Ok(ScrubbedCrashReport {
            crash_id: crash_id.into(),
            timestamp,
            sanitized_stack_trace: sanitized,
            memory_dump_redacted: true,
            os_version: os_version.to_string(),
        })
    }

    /// Transparent documentation on the exact technical guarantees of Private Browsing.
    pub fn private_browsing_guarantee_statement() -> &'static str {
        "Private Browsing in Tulpar Engine guarantees that local history, form entries, cookies, \
        and cached files are never written to permanent disk storage and are wiped immediately from RAM \
        upon window close. Private Browsing DOES NOT make you anonymous on the Internet: your Internet Service \
        Provider (ISP), network administrators, and destination websites can still monitor your IP address \
        and unencrypted network traffic."
    }
}

/// Replaces user home directory paths (e.g. C:\Users\Alice or /home/alice) with generic placeholders.
pub fn sanitize_user_file_paths(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let lines = text.lines();

    for line in lines {
        let mut processed = line.to_string();
        // Mask Windows user paths
        if let Some(pos) = processed.find(r"C:\Users\") {
            let rest = &processed[pos + 9..];
            if let Some(end) = rest.find('\\') {
                let username = &rest[..end];
                processed = processed.replace(username, "<USER>");
            }
        }
        // Mask Unix user paths
        if let Some(pos) = processed.find("/home/") {
            let rest = &processed[pos + 6..];
            if let Some(end) = rest.find('/') {
                let username = &rest[..end];
                processed = processed.replace(username, "<USER>");
            }
        }
        out.push_str(&processed);
        out.push('\n');
    }

    if out.ends_with('\n') && !text.ends_with('\n') {
        out.pop();
    }
    out
}
