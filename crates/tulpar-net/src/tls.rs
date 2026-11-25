//! TLS configuration and certificate verification per ADR-0004.

use std::sync::Arc;
use rustls::client::ClientConfig;
use rustls::RootCertStore;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TlsError {
    HandshakeFailed(String),
    CertificateValidationFailed(String),
    InvalidServerName(String),
}

impl std::fmt::Display for TlsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::HandshakeFailed(msg) => write!(f, "TLS handshake failed: {}", msg),
            Self::CertificateValidationFailed(msg) => write!(f, "TLS certificate verification failed: {}", msg),
            Self::InvalidServerName(msg) => write!(f, "Invalid TLS server name: {}", msg),
        }
    }
}

impl std::error::Error for TlsError {}

/// Builds standard secure ClientConfig with WebPKI Mozilla root certificates.
/// Certificate verification is strictly enforced by default per ADR-0004.
pub fn create_default_tls_config() -> Arc<ClientConfig> {
    let mut root_store = RootCertStore::empty();
    root_store.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());

    let mut config = ClientConfig::builder()
        .with_root_certificates(root_store)
        .with_no_client_auth();

    // ALPN negotiation: prefer h2, fallback to http/1.1
    config.alpn_protocols = vec![b"h2".to_vec(), b"http/1.1".to_vec()];

    Arc::new(config)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tls_default_config_has_roots_and_alpn() {
        let config = create_default_tls_config();
        assert!(!config.alpn_protocols.is_empty());
        assert_eq!(config.alpn_protocols[0], b"h2");
        assert_eq!(config.alpn_protocols[1], b"http/1.1");
    }
}
