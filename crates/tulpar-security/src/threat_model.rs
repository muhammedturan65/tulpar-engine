//! Threat model, attack surface inventory, and security audit definitions.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThreatCategory {
    ParserExploits,
    JsEngineVulnerabilities,
    OriginAndSiteIsolation,
    NetworkAndTlsAttacks,
    IpcPrivilegeEscalation,
    OsSandboxEscape,
    SensitiveDataLeakage,
    ResourceExhaustion,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum RiskSeverity {
    Low,
    Medium,
    High,
    Critical,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThreatInventoryItem {
    pub id: String,
    pub title: String,
    pub category: ThreatCategory,
    pub severity: RiskSeverity,
    pub attack_vector: String,
    pub mitigation_strategy: String,
    pub is_mitigated: bool,
    pub verified_by_test: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AttackSurfaceInventory {
    pub threats: Vec<ThreatInventoryItem>,
}

impl AttackSurfaceInventory {
    pub fn current_inventory() -> Self {
        Self {
            threats: vec![
                ThreatInventoryItem {
                    id: "TM-001".to_string(),
                    title: "Parser Resource Exhaustion via Deeply Nested DOM".to_string(),
                    category: ThreatCategory::ParserExploits,
                    severity: RiskSeverity::High,
                    attack_vector: "Malicious HTML payloads with recursive tree depth or millions of empty tags".to_string(),
                    mitigation_strategy: "Hard recursion limit (512 depth) and token quota enforcement in parser".to_string(),
                    is_mitigated: true,
                    verified_by_test: "test_resource_exhaustion_dom_depth_limit".to_string(),
                },
                ThreatInventoryItem {
                    id: "TM-002".to_string(),
                    title: "Public Suffix List Evasion & eTLD Supercookie Injection".to_string(),
                    category: ThreatCategory::OriginAndSiteIsolation,
                    severity: RiskSeverity::Critical,
                    attack_vector: "Setting cookies or accessing local storage across eTLDs (e.g. co.uk, com.tr, github.io)".to_string(),
                    mitigation_strategy: "WHATWG/Mozilla Public Suffix List rules with fail-closed two-level heuristic".to_string(),
                    is_mitigated: true,
                    verified_by_test: "test_psl_icann_and_private_rules".to_string(),
                },
                ThreatInventoryItem {
                    id: "TM-003".to_string(),
                    title: "Insecure Mixed Content Execution over HTTPS".to_string(),
                    category: ThreatCategory::NetworkAndTlsAttacks,
                    severity: RiskSeverity::High,
                    attack_vector: "Loading active scripts or fetch requests over plain HTTP inside a secure HTTPS page".to_string(),
                    mitigation_strategy: "W3C Mixed Content specification: blockable mixed content rejected unconditionally".to_string(),
                    is_mitigated: true,
                    verified_by_test: "test_mixed_content_policy_blocking".to_string(),
                },
                ThreatInventoryItem {
                    id: "TM-004".to_string(),
                    title: "Compromised Renderer IPC Impersonation & File Access".to_string(),
                    category: ThreatCategory::IpcPrivilegeEscalation,
                    severity: RiskSeverity::Critical,
                    attack_vector: "Renderer sending raw OS file open or network socket commands via IPC".to_string(),
                    mitigation_strategy: "Capability-based IPC mediation: renderer role blocked from direct filesystem APIs".to_string(),
                    is_mitigated: true,
                    verified_by_test: "test_ipc_renderer_file_access_rejection".to_string(),
                },
                ThreatInventoryItem {
                    id: "TM-005".to_string(),
                    title: "Cross-Origin Storage / IPC Origin Spoofing".to_string(),
                    category: ThreatCategory::OriginAndSiteIsolation,
                    severity: RiskSeverity::Critical,
                    attack_vector: "Renderer for origin A requests storage or fetch under origin B".to_string(),
                    mitigation_strategy: "Strict origin binding: IPC validator rejects messages with origin mismatch".to_string(),
                    is_mitigated: true,
                    verified_by_test: "test_ipc_origin_spoofing_rejection".to_string(),
                },
                ThreatInventoryItem {
                    id: "TM-006".to_string(),
                    title: "Sensitive Credential & Cookie Leakage in Diagnostics / Crash Dumps".to_string(),
                    category: ThreatCategory::SensitiveDataLeakage,
                    severity: RiskSeverity::High,
                    attack_vector: "Crash reports, stack traces or logs exposing Authorization headers, session cookies or local paths".to_string(),
                    mitigation_strategy: "Redaction engine sanitizing bearer tokens, passwords, cookies, and local usernames".to_string(),
                    is_mitigated: true,
                    verified_by_test: "test_sensitive_data_redactor".to_string(),
                },
                ThreatInventoryItem {
                    id: "TM-007".to_string(),
                    title: "Unauthorized Hardware & Sensor Access".to_string(),
                    category: ThreatCategory::OsSandboxEscape,
                    severity: RiskSeverity::High,
                    attack_vector: "Web content accessing Camera, Microphone or Geolocation without user consent".to_string(),
                    mitigation_strategy: "W3C Permission API lifecycle with prompt/grant/deny/remember state machine".to_string(),
                    is_mitigated: true,
                    verified_by_test: "test_permission_lifecycle_prompt_grant_deny".to_string(),
                },
                ThreatInventoryItem {
                    id: "TM-008".to_string(),
                    title: "Content Security Policy (CSP) Bypass".to_string(),
                    category: ThreatCategory::NetworkAndTlsAttacks,
                    severity: RiskSeverity::High,
                    attack_vector: "Executing unauthorized scripts or exfiltrating data via connect-src violations".to_string(),
                    mitigation_strategy: "CSP Level 3 parser and evaluator enforcing directive fallback and origin checking".to_string(),
                    is_mitigated: true,
                    verified_by_test: "test_csp_connect_and_script_src_enforcement".to_string(),
                },
            ]
        }
    }

    pub fn are_all_critical_and_high_mitigated(&self) -> bool {
        self.threats.iter().all(|t| {
            if t.severity >= RiskSeverity::High {
                t.is_mitigated
            } else {
                true
            }
        })
    }
}
