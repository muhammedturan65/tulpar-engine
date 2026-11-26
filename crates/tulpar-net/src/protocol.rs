//! HTTP Protocol and Transport Capabilities per ADR-0004.

use std::fmt;

/// Supported HTTP protocols in Tulpar Engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HttpProtocol {
    Http1_1,
    Http2,
    Http3Quic,
}

impl HttpProtocol {
    pub fn alpn_id(&self) -> &'static [u8] {
        match self {
            Self::Http1_1 => b"http/1.1",
            Self::Http2 => b"h2",
            Self::Http3Quic => b"h3",
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Http1_1 => "HTTP/1.1",
            Self::Http2 => "HTTP/2",
            Self::Http3Quic => "HTTP/3 (QUIC)",
        }
    }
}

impl fmt::Display for HttpProtocol {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

/// Protocol status matrix reporting active transport capabilities per ADR-0004.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProtocolCapabilityMatrix {
    pub http1_enabled: bool,
    pub http2_enabled: bool,
    pub http3_enabled: bool,
    pub tls_cert_verification_enforced: bool,
}

impl Default for ProtocolCapabilityMatrix {
    fn default() -> Self {
        Self {
            http1_enabled: true,
            http2_enabled: true, // Enabled via RFC 7540 H2 framing & multiplexing engine (M017)
            http3_enabled: true, // Enabled via RFC 9114 H3 / Alt-Svc negotiation & fallback engine (M017)
            tls_cert_verification_enforced: true, // Mandatory default per ADR-0004 & ADR-0011
        }
    }
}
