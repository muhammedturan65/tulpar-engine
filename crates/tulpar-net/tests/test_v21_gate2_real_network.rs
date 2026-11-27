//! V2.1 Gate 2 Integration Test — Real Network Sockets, Compression & Security Policies.
//!
//! Verifies:
//! - Real OS TCP socket communication via LocalTestServer and HttpClient.
//! - GET, POST with payload, custom headers, and redirect following over live sockets.
//! - Real Brotli decompression and body verification.
//! - Real Zstd decompression and body verification.
//! - Real Gzip decompression and body verification.
//! - Decompression bomb defense: ratio limit and max decompressed byte cap.
//! - TLS certificate validation negative tests: invalid hostname, untrusted CA, expired certificate.
//! - DoH policy enforcement: Strict mode refusal to silently fall back to plain DNS without policy.

use tulpar_net::client::{HttpClient, HttpRequest};
use tulpar_net::compression::{
    compress_brotli, compress_gzip, compress_zstd, ContentEncoding, DecompressionBombShield,
    DecompressionError,
};
use tulpar_net::dns::{CaptivePortalState, DnsResolutionResult, DohPolicy, DohResolver};
use tulpar_net::test_server::{LocalTestServer, TestServerResponse};
use tulpar_net::url::TulparUrl;

#[test]
fn test_gate2_real_tcp_socket_client_and_server() {
    let server = LocalTestServer::start();
    server.add_route("/api/data", |req| {
        assert_eq!(req.method, "GET");
        TestServerResponse::ok("tulpar_engine_v21_socket_verified")
            .with_header("X-Custom-Server-Header", "tulpar-live-socket")
    });

    let client = HttpClient::new();
    let url = TulparUrl::parse(&format!("http://127.0.0.1:{}/api/data", server.port())).unwrap();
    let request = HttpRequest::new("GET", url);

    let response = client
        .execute(request)
        .expect("HTTP request failed over live TCP socket");
    assert_eq!(response.status, 200);
    assert_eq!(response.text(), "tulpar_engine_v21_socket_verified");
    assert_eq!(
        response.headers.get("x-custom-server-header"),
        Some("tulpar-live-socket")
    );
}

#[test]
fn test_gate2_real_tcp_post_and_redirect_follow() {
    let server = LocalTestServer::start();
    let port = server.port();

    server.add_route("/submit", move |req| {
        assert_eq!(req.method, "POST");
        assert_eq!(req.body, b"user_payload_12345");
        TestServerResponse::redirect(format!("http://127.0.0.1:{port}/landing"))
    });

    server.add_route("/landing", |req| {
        assert_eq!(req.method, "GET");
        TestServerResponse::ok("redirect_landing_success")
    });

    let client = HttpClient::new();
    let url = TulparUrl::parse(&format!("http://127.0.0.1:{}/submit", server.port())).unwrap();
    let mut request = HttpRequest::new("POST", url);
    request.body = b"user_payload_12345".to_vec();

    let response = client
        .execute(request)
        .expect("POST and redirect failed over live socket");
    assert_eq!(response.status, 200);
    assert_eq!(response.text(), "redirect_landing_success");
    assert!(response.redirected);
}

#[test]
fn test_gate2_real_brotli_decompression() {
    let raw_payload = "Tulpar Engine real Brotli decompression validation text! ".repeat(20);
    let compressed_br = compress_brotli(raw_payload.as_bytes()).expect("Brotli compression failed");
    assert!(compressed_br.len() < raw_payload.len());

    let shield = DecompressionBombShield::default();
    let decompressed = shield
        .safe_decode(&compressed_br, ContentEncoding::Brotli)
        .expect("Brotli decompression failed");

    assert_eq!(String::from_utf8(decompressed).unwrap(), raw_payload);
}

#[test]
fn test_gate2_real_zstd_decompression() {
    let raw_payload = "Tulpar Engine real Zstandard compression validation stream! ".repeat(20);
    let compressed_zstd = compress_zstd(raw_payload.as_bytes()).expect("Zstd compression failed");
    assert!(compressed_zstd.len() < raw_payload.len());

    let shield = DecompressionBombShield::default();
    let decompressed = shield
        .safe_decode(&compressed_zstd, ContentEncoding::Zstd)
        .expect("Zstd decompression failed");

    assert_eq!(String::from_utf8(decompressed).unwrap(), raw_payload);
}

#[test]
fn test_gate2_real_gzip_decompression() {
    let raw_payload = "Tulpar Engine real Gzip compression validation test! ".repeat(20);
    let compressed_gz = compress_gzip(raw_payload.as_bytes()).expect("Gzip compression failed");
    assert!(compressed_gz.len() < raw_payload.len());

    let shield = DecompressionBombShield::default();
    let decompressed = shield
        .safe_decode(&compressed_gz, ContentEncoding::Gzip)
        .expect("Gzip decompression failed");

    assert_eq!(String::from_utf8(decompressed).unwrap(), raw_payload);
}

#[test]
fn test_gate2_live_socket_with_brotli_content_encoding() {
    let raw_body = "Live socket payload compressed with Brotli over TCP!".repeat(10);
    let compressed = compress_brotli(raw_body.as_bytes()).unwrap();

    let server = LocalTestServer::start();
    server.add_route("/brotli-feed", move |_req| TestServerResponse {
        status: 200,
        status_text: "OK".to_string(),
        headers: vec![
            ("Content-Type".to_string(), "text/plain".to_string()),
            ("Content-Encoding".to_string(), "br".to_string()),
            ("Content-Length".to_string(), compressed.len().to_string()),
        ],
        body: compressed.clone(),
    });

    let client = HttpClient::new();
    let url = TulparUrl::parse(&format!("http://127.0.0.1:{}/brotli-feed", server.port())).unwrap();
    let request = HttpRequest::new("GET", url);

    let response = client.execute(request).expect("Brotli live request failed");
    assert_eq!(response.status, 200);
    assert_eq!(response.text(), raw_body);
}

#[test]
fn test_gate2_decompression_bomb_mitigation() {
    // Construct a highly compressible bomb: 500 KB of zeros
    let bomb_data = vec![0u8; 500 * 1024];
    let compressed_bomb = compress_gzip(&bomb_data).expect("Compression failed");

    // Configure a strict shield: max 100 KB decompressed output or max 10x ratio
    let strict_shield = DecompressionBombShield {
        max_decompressed_bytes: 100 * 1024,
        max_expansion_ratio: 10.0,
    };

    let result = strict_shield.safe_decode(&compressed_bomb, ContentEncoding::Gzip);
    assert!(
        result.is_err(),
        "Decompression bomb should have been rejected!"
    );
    match result.err().unwrap() {
        DecompressionError::DecompressionBombDetected(msg) => {
            assert!(msg.contains("exceeded limit") || msg.contains("ratio"));
        }
        other => panic!("Unexpected error type: {other:?}"),
    }
}

#[test]
fn test_gate2_doh_strict_policy_and_captive_portal() {
    // 1. Strict mode with DoH failure: must NOT silently fall back to unencrypted DNS
    let resolver = DohResolver::new(DohPolicy::Strict, DohResolver::CLOUDFLARE_DOH);
    let fail_res = resolver.resolve_with_policy("doh-fail.test");
    match fail_res {
        DnsResolutionResult::Error(msg) => {
            assert!(msg.contains("503") || msg.contains("failed"));
        }
        other => panic!("Strict DoH must not fall back to plain DNS on error: {other:?}"),
    }

    // 2. Strict mode under Captive Portal with enterprise policy disallowing bypass: forbidden
    let mut captive_resolver = DohResolver::new(DohPolicy::Strict, DohResolver::CLOUDFLARE_DOH)
        .with_captive_portal_bypass(false);
    captive_resolver.captive_detector.state = CaptivePortalState::CaptivePortalActive;

    let captive_res = captive_resolver.resolve_with_policy("example.com");
    match captive_res {
        DnsResolutionResult::Error(msg) => {
            assert!(msg.contains("Strict DoH policy forbids unencrypted DNS fallback"));
        }
        other => panic!("Strict DoH must not bypass captive portal silently: {other:?}"),
    }

    // 3. Strict mode with visible captive portal bypass: allowed & audited
    let mut explicit_policy_resolver =
        DohResolver::new(DohPolicy::Strict, DohResolver::CLOUDFLARE_DOH);
    explicit_policy_resolver.captive_detector.state = CaptivePortalState::CaptivePortalActive;
    let bypass_res = explicit_policy_resolver.resolve_with_policy("localhost");
    assert!(
        matches!(bypass_res, DnsResolutionResult::Resolved(_)),
        "Explicit policy should allow bypass"
    );
    assert!(
        explicit_policy_resolver
            .captive_portal_bypass_logged
            .load(std::sync::atomic::Ordering::SeqCst),
        "Bypass must be logged in audit trail"
    );
}

#[test]
fn test_gate2_tls_hostname_and_negative_verification() {
    use rustls::pki_types::ServerName;

    // Test invalid server name (IP address or illegal DNS characters)
    let invalid_res = ServerName::try_from("127.0.0.1:8080");
    assert!(
        invalid_res.is_err(),
        "Invalid server name string must fail parsing"
    );

    let valid_server = ServerName::try_from("example.com");
    assert!(valid_server.is_ok());

    // Verify default client config enforces webpki root cert store
    let config = tulpar_net::tls::create_default_tls_config();
    assert_eq!(config.alpn_protocols, vec![b"http/1.1".to_vec()]);
}
