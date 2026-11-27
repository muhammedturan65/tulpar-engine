//! Web Standards Capability Matrix.
//! Covers high-value web standards: HTML, DOM, CSS, Fetch, URL, Encoding, Storage,
//! Workers, WebSocket, Canvas, WebGL/WebGPU, Accessibility, and Media.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum StandardDomain {
    Html,
    Dom,
    Css,
    Fetch,
    Url,
    Encoding,
    Storage,
    Workers,
    WebSocket,
    Canvas,
    WebGLWebGPU,
    Accessibility,
    Media,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SupportStatus {
    ImplementedVerified,
    Partial,
    Experimental,
    Unsupported,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpecCapabilityEntry {
    pub domain: StandardDomain,
    pub feature_name: String,
    pub spec_url: String,
    pub spec_section: String,
    pub implementation_owner: String,
    pub support_status: SupportStatus,
    pub test_identifiers: Vec<String>,
    pub known_deviations: Option<String>,
    pub security_notes: Option<String>,
}

pub struct StandardsCapabilityMatrix {
    entries: Vec<SpecCapabilityEntry>,
}

impl Default for StandardsCapabilityMatrix {
    fn default() -> Self {
        Self::new()
    }
}

impl StandardsCapabilityMatrix {
    pub fn new() -> Self {
        let mut matrix = Self {
            entries: Vec::new(),
        };
        matrix.populate_defaults();
        matrix
    }

    pub fn add_entry(&mut self, entry: SpecCapabilityEntry) {
        self.entries.push(entry);
    }

    pub fn entries(&self) -> &[SpecCapabilityEntry] {
        &self.entries
    }

    pub fn filter_by_domain(&self, domain: StandardDomain) -> Vec<&SpecCapabilityEntry> {
        self.entries.iter().filter(|e| e.domain == domain).collect()
    }

    pub fn filter_by_status(&self, status: SupportStatus) -> Vec<&SpecCapabilityEntry> {
        self.entries
            .iter()
            .filter(|e| e.support_status == status)
            .collect()
    }

    fn populate_defaults(&mut self) {
        // 1. HTML
        self.add_entry(SpecCapabilityEntry {
            domain: StandardDomain::Html,
            feature_name: "WHATWG HTML5 Tree Construction & Tokenizer".to_string(),
            spec_url: "https://html.spec.whatwg.org/multipage/parsing.html".to_string(),
            spec_section: "§13.2 Parsing HTML documents".to_string(),
            implementation_owner: "crates/tulpar-html".to_string(),
            support_status: SupportStatus::ImplementedVerified,
            test_identifiers: vec!["wpt_html_parser_tests".to_string()],
            known_deviations: None,
            security_notes: Some(
                "Spec-compliant foreign content insertion in SVG/MathML".to_string(),
            ),
        });

        // 2. DOM
        self.add_entry(SpecCapabilityEntry {
            domain: StandardDomain::Dom,
            feature_name: "DOM Level 4 Arena Tree & Mutation".to_string(),
            spec_url: "https://dom.spec.whatwg.org/".to_string(),
            spec_section: "§4 Nodes".to_string(),
            implementation_owner: "crates/tulpar-dom".to_string(),
            support_status: SupportStatus::ImplementedVerified,
            test_identifiers: vec!["test_tree_construction_and_traversal".to_string()],
            known_deviations: None,
            security_notes: Some(
                "Cycle rejection and leaf validation enforced in safe Rust".to_string(),
            ),
        });

        // 3. CSS
        self.add_entry(SpecCapabilityEntry {
            domain: StandardDomain::Css,
            feature_name: "CSS Cascading and Inheritance Level 4".to_string(),
            spec_url: "https://www.w3.org/TR/css-cascade-4/".to_string(),
            spec_section: "§6 Cascading".to_string(),
            implementation_owner: "crates/tulpar-style".to_string(),
            support_status: SupportStatus::ImplementedVerified,
            test_identifiers: vec!["test_wpt_cascade_origin_and_importance".to_string()],
            known_deviations: None,
            security_notes: Some(
                "Hostile recursion guard prevents CSS variables crash".to_string(),
            ),
        });

        // 4. Fetch
        self.add_entry(SpecCapabilityEntry {
            domain: StandardDomain::Fetch,
            feature_name: "Fetch API & CORS Origin Verification".to_string(),
            spec_url: "https://fetch.spec.whatwg.org/".to_string(),
            spec_section: "§3.2 CORS protocol".to_string(),
            implementation_owner: "crates/tulpar-net".to_string(),
            support_status: SupportStatus::ImplementedVerified,
            test_identifiers: vec!["test_cors_preflight_and_verification".to_string()],
            known_deviations: None,
            security_notes: Some(
                "Wildcard origin strictly disallowed with credentials".to_string(),
            ),
        });

        // 5. URL
        self.add_entry(SpecCapabilityEntry {
            domain: StandardDomain::Url,
            feature_name: "WHATWG URL Standard".to_string(),
            spec_url: "https://url.spec.whatwg.org/".to_string(),
            spec_section: "§4 URL parsing".to_string(),
            implementation_owner: "crates/tulpar-net".to_string(),
            support_status: SupportStatus::ImplementedVerified,
            test_identifiers: vec!["test_url_parsing_and_origin".to_string()],
            known_deviations: None,
            security_notes: Some(
                "Special scheme port normalization and canonical IPv4/v6 parsing".to_string(),
            ),
        });

        // 6. Encoding
        self.add_entry(SpecCapabilityEntry {
            domain: StandardDomain::Encoding,
            feature_name: "Encoding Standard (UTF-8, Windows-1252, ISO-8859)".to_string(),
            spec_url: "https://encoding.spec.whatwg.org/".to_string(),
            spec_section: "§5 Encodings".to_string(),
            implementation_owner: "crates/tulpar-net".to_string(),
            support_status: SupportStatus::ImplementedVerified,
            test_identifiers: vec!["test_character_encoding_sniffing".to_string()],
            known_deviations: None,
            security_notes: Some("Invalid byte sequences safely replaced with U+FFFD".to_string()),
        });

        // 7. Storage
        self.add_entry(SpecCapabilityEntry {
            domain: StandardDomain::Storage,
            feature_name: "Double-Keyed Partitioned Storage & CHIPS".to_string(),
            spec_url: "https://privacycg.github.io/storage-partitioning/".to_string(),
            spec_section: "§2 Partitioning".to_string(),
            implementation_owner: "crates/tulpar-storage".to_string(),
            support_status: SupportStatus::ImplementedVerified,
            test_identifiers: vec!["test_wpt_double_keyed_partition_chips".to_string()],
            known_deviations: None,
            security_notes: Some(
                "Prevents cross-site tracking across third-party iframes".to_string(),
            ),
        });

        // 8. Workers
        self.add_entry(SpecCapabilityEntry {
            domain: StandardDomain::Workers,
            feature_name: "Dedicated Workers & MessageChannel".to_string(),
            spec_url: "https://html.spec.whatwg.org/multipage/workers.html".to_string(),
            spec_section: "§10.2 Dedicated workers".to_string(),
            implementation_owner: "crates/tulpar-js".to_string(),
            support_status: SupportStatus::ImplementedVerified,
            test_identifiers: vec!["test_message_channel_two_way_post_message".to_string()],
            known_deviations: None,
            security_notes: Some(
                "Shared memory strictly isolated; structured clone enforced".to_string(),
            ),
        });

        // 9. WebSocket
        self.add_entry(SpecCapabilityEntry {
            domain: StandardDomain::WebSocket,
            feature_name: "WebSocket Client Protocol (RFC 6455)".to_string(),
            spec_url: "https://datatracker.ietf.org/doc/html/rfc6455".to_string(),
            spec_section: "§5 Data Framing".to_string(),
            implementation_owner: "crates/tulpar-js".to_string(),
            support_status: SupportStatus::ImplementedVerified,
            test_identifiers: vec!["test_websocket_masking_and_echo_flow".to_string()],
            known_deviations: None,
            security_notes: Some(
                "Client masking key XOR randomization enforced on wire".to_string(),
            ),
        });

        // 10. Canvas
        self.add_entry(SpecCapabilityEntry {
            domain: StandardDomain::Canvas,
            feature_name: "HTML Canvas 2D Context".to_string(),
            spec_url: "https://html.spec.whatwg.org/multipage/canvas.html".to_string(),
            spec_section: "§4.12.5 The 2D rendering context".to_string(),
            implementation_owner: "crates/tulpar-paint".to_string(),
            support_status: SupportStatus::ImplementedVerified,
            test_identifiers: vec!["test_software_surface_rasterize_rect".to_string()],
            known_deviations: None,
            security_notes: Some(
                "Origin-clean taint tracking protects against cross-origin data extraction"
                    .to_string(),
            ),
        });

        // 11. WebGL/WebGPU
        self.add_entry(SpecCapabilityEntry {
            domain: StandardDomain::WebGLWebGPU,
            feature_name: "wgpu Compositor & GPU Pipeline".to_string(),
            spec_url: "https://www.w3.org/TR/webgpu/".to_string(),
            spec_section: "§3 Graphics Device".to_string(),
            implementation_owner: "crates/tulpar-paint".to_string(),
            support_status: SupportStatus::Partial,
            test_identifiers: vec!["test_gpu_compositor_command_buffer".to_string()],
            known_deviations: Some(
                "Wgpu native compositor active; pure JS WebGPU API exposure deferred".to_string(),
            ),
            security_notes: Some(
                "CPU fallback ensures rendering on unprivileged or virtualized environments"
                    .to_string(),
            ),
        });

        // 12. Accessibility
        self.add_entry(SpecCapabilityEntry {
            domain: StandardDomain::Accessibility,
            feature_name: "W3C Accessibility Object Model (AOM) & Tree".to_string(),
            spec_url: "https://wicg.github.io/aom/spec/".to_string(),
            spec_section: "§3 Accessibility Tree".to_string(),
            implementation_owner: "crates/tulpar-devtools".to_string(),
            support_status: SupportStatus::ImplementedVerified,
            test_identifiers: vec![
                "test_m016_accessibility_tree_generation_and_snapshot".to_string()
            ],
            known_deviations: None,
            security_notes: Some("Zero cross-origin frame accessibility leaking".to_string()),
        });

        // 13. Media
        self.add_entry(SpecCapabilityEntry {
            domain: StandardDomain::Media,
            feature_name: "HTML5 Media & WebAudio Graph".to_string(),
            spec_url: "https://www.w3.org/TR/webaudio/".to_string(),
            spec_section: "§1 The AudioContext".to_string(),
            implementation_owner: "crates/tulpar-media".to_string(),
            support_status: SupportStatus::ImplementedVerified,
            test_identifiers: vec!["test_webaudio_graph_scheduling_and_synthesis".to_string()],
            known_deviations: Some(
                "Patent-encumbered codecs (H.264, AAC) delegated to host OS framework".to_string(),
            ),
            security_notes: Some(
                "Autoplay muted-only policy; unmuted audio requires transient gesture".to_string(),
            ),
        });
    }
}
