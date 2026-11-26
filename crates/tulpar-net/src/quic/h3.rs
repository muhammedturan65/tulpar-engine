//! HTTP/3 (QUIC) Protocol Abstraction, Alt-Svc Negotiation, and Fallback (RFC 9114).

use crate::protocol::HttpProtocol;
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// Advertised Alternative Service record from `Alt-Svc` response header (RFC 7838).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AltSvcEntry {
    pub protocol_id: String, // e.g. "h3", "h2"
    pub host: Option<String>,
    pub port: u16,
    pub max_age_secs: u64,
    pub created_at: Instant,
}

impl AltSvcEntry {
    pub fn is_expired(&self) -> bool {
        self.created_at.elapsed() > Duration::from_secs(self.max_age_secs)
    }
}

/// HTTP/3 QUIC connection state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuicConnectionState {
    Handshaking,
    Established,
    Migrating,
    Draining,
    Closed,
    FailedFallbackToH2,
}

/// HTTP/3 / QUIC Engine managing Alt-Svc cache, version negotiation, and fallback.
pub struct Http3Engine {
    pub alt_svc_cache: HashMap<String, Vec<AltSvcEntry>>,
    pub quic_supported_versions: Vec<u32>, // e.g. 0x00000001 (QUIC v1)
    pub udp_blocked_hosts: HashMap<String, Instant>,
    pub fallback_timeout: Duration,
}

impl Http3Engine {
    pub const QUIC_VERSION_1: u32 = 0x00000001;

    pub fn new() -> Self {
        Self {
            alt_svc_cache: HashMap::new(),
            quic_supported_versions: vec![Self::QUIC_VERSION_1],
            udp_blocked_hosts: HashMap::new(),
            fallback_timeout: Duration::from_millis(1500), // 1.5s timeout before fallback
        }
    }

    /// Parses the `Alt-Svc` header and updates the cache for the given origin host.
    /// Example: `Alt-Svc: h3=":443"; ma=86400, h2=":443"`
    pub fn parse_and_store_alt_svc(&mut self, origin_host: &str, alt_svc_header: &str) {
        let mut entries = Vec::new();
        for part in alt_svc_header.split(',') {
            let part = part.trim();
            if part.eq_ignore_ascii_case("clear") {
                self.alt_svc_cache.remove(origin_host);
                return;
            }

            // e.g. `h3=":443"; ma=86400`
            let sub_parts: Vec<&str> = part.split(';').map(|s| s.trim()).collect();
            if sub_parts.is_empty() {
                continue;
            }

            let proto_and_target = sub_parts[0];
            if let Some((proto, target)) = proto_and_target.split_once('=') {
                let proto = proto.trim();
                let target = target.trim().trim_matches('"');
                let port = if let Some(colon_idx) = target.rfind(':') {
                    target[colon_idx + 1..].parse::<u16>().unwrap_or(443)
                } else {
                    443
                };

                let mut max_age = 86400; // Default 1 day
                for param in &sub_parts[1..] {
                    if let Some((k, v)) = param.split_once('=') {
                        if k.trim() == "ma" {
                            if let Ok(parsed_ma) = v.trim().parse::<u64>() {
                                max_age = parsed_ma;
                            }
                        }
                    }
                }

                entries.push(AltSvcEntry {
                    protocol_id: proto.to_string(),
                    host: None,
                    port,
                    max_age_secs: max_age,
                    created_at: Instant::now(),
                });
            }
        }

        if !entries.is_empty() {
            self.alt_svc_cache.insert(origin_host.to_string(), entries);
        }
    }

    /// Determines the best protocol to attempt for a given host.
    pub fn negotiate_protocol(&self, host: &str, current_port: u16) -> HttpProtocol {
        // If host was marked as UDP blocked within 5 minutes, immediately fallback to H2/H1
        if let Some(blocked_time) = self.udp_blocked_hosts.get(host) {
            if blocked_time.elapsed() < Duration::from_secs(300) {
                return HttpProtocol::Http2;
            }
        }

        if let Some(entries) = self.alt_svc_cache.get(host) {
            for entry in entries {
                if !entry.is_expired() && entry.port == current_port {
                    if entry.protocol_id.starts_with("h3") {
                        return HttpProtocol::Http3Quic;
                    } else if entry.protocol_id == "h2" {
                        return HttpProtocol::Http2;
                    }
                }
            }
        }

        HttpProtocol::Http2
    }

    /// Marks UDP / QUIC as blocked or timed out for an origin, triggering fallback to HTTP/2.
    pub fn mark_quic_failed_and_fallback(&mut self, host: &str) -> HttpProtocol {
        self.udp_blocked_hosts
            .insert(host.to_string(), Instant::now());
        HttpProtocol::Http2
    }

    /// Simulates connection migration when client switches network interface.
    pub fn simulate_connection_migration(
        &self,
        current_state: QuicConnectionState,
    ) -> QuicConnectionState {
        match current_state {
            QuicConnectionState::Established => QuicConnectionState::Migrating,
            QuicConnectionState::Migrating => QuicConnectionState::Established,
            other => other,
        }
    }
}

impl Default for Http3Engine {
    fn default() -> Self {
        Self::new()
    }
}
