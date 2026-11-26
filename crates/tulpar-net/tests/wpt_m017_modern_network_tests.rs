//! Comprehensive Milestone M017 Modern Network Stack, Cache & DNS Integration Tests.

use std::net::IpAddr;
use std::time::Duration;

use tulpar_net::cache::{CachePartitionKey, CacheResponseData, HttpCache};
use tulpar_net::compression::{DecompressionBombShield, DecompressionError};
use tulpar_net::dns::{
    CaptivePortalDetector, CaptivePortalState, DnsCache, DnsResolutionResult, DnsResolver,
    DohPolicy, DohResolver, ProxyConfig, ProxyType, SystemDnsResolver,
};
use tulpar_net::h2::{flags, FrameType, H2Connection, H2Frame, StreamPriority};
use tulpar_net::hsts::HstsManager;
use tulpar_net::protocol::HttpProtocol;
use tulpar_net::quic::{Http3Engine, QuicConnectionState};
use tulpar_net::{
    HeaderMap, HttpClient, HttpError, HttpRequest, RequestCancellationToken, TulparUrl,
};

#[test]
fn test_m017_h2_frame_serialization_and_preface() {
    assert_eq!(
        H2Frame::client_preface(),
        b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n"
    );

    let payload = b"Tulpar H2 Frame".to_vec();
    let frame = H2Frame::new(FrameType::Data, flags::END_STREAM, 1, payload.clone());
    let wire_bytes = frame.serialize();

    assert_eq!(wire_bytes.len(), 9 + payload.len());

    let (parsed, consumed) =
        H2Frame::parse(&wire_bytes).expect("H2 frame should parse successfully");
    assert_eq!(consumed, wire_bytes.len());
    assert_eq!(parsed.frame_type, FrameType::Data);
    assert_eq!(parsed.flags & flags::END_STREAM, flags::END_STREAM);
    assert_eq!(parsed.stream_id, 1);
    assert_eq!(parsed.payload, payload);
}

#[test]
fn test_m017_h2_stream_multiplexing_and_flow_control() {
    let mut conn = H2Connection::new();
    assert_eq!(conn.connection_send_window, 65535);

    let stream1 = conn
        .open_stream(Some(StreamPriority {
            exclusive: false,
            stream_dependency: 0,
            weight: 32,
        }))
        .unwrap();
    assert_eq!(stream1, 1);
    let stream2 = conn.open_stream(None).unwrap();
    assert_eq!(stream2, 3);

    // Simulate incoming SETTINGS frame
    let settings_frame = H2Frame::new(
        FrameType::Settings,
        0,
        0,
        vec![
            0x00, 0x03, 0x00, 0x00, 0x00, 0x64, // MAX_CONCURRENT_STREAMS = 100
            0x00, 0x04, 0x00, 0x01, 0x00, 0x00, // INITIAL_WINDOW_SIZE = 65536
        ],
    );
    let ack_opt = conn.handle_frame(&settings_frame).unwrap();
    assert!(ack_opt.is_some());
    assert_eq!(ack_opt.unwrap().flags & flags::ACK, flags::ACK);
    assert_eq!(conn.peer_settings.max_concurrent_streams, 100);

    // Simulate WINDOW_UPDATE on stream 1
    let window_update_frame = H2Frame::window_update(1, 16384);
    conn.handle_frame(&window_update_frame).unwrap();
    assert_eq!(conn.streams.get(&1).unwrap().send_window, 65535 + 16384);

    // Simulate incoming DATA frame with END_STREAM on stream 1
    let data_frame = H2Frame::new(
        FrameType::Data,
        flags::END_STREAM,
        1,
        b"HTTP/2 Multiplexed Body".to_vec(),
    );
    let _ = conn.handle_frame(&data_frame).unwrap();
    let s1 = conn.streams.get(&1).unwrap();
    assert_eq!(s1.response_body, b"HTTP/2 Multiplexed Body");
    assert!(s1.end_stream_received);
}

#[test]
fn test_m017_h3_alt_svc_negotiation_and_fallback() {
    let mut h3 = Http3Engine::new();

    // Parse Alt-Svc header advertising HTTP/3 on port 443
    h3.parse_and_store_alt_svc("example.com", r#"h3=":443"; ma=86400, h2=":443""#);
    let negotiated = h3.negotiate_protocol("example.com", 443);
    assert_eq!(negotiated, HttpProtocol::Http3Quic);

    // Simulate UDP block / QUIC timeout: should fallback to HTTP/2
    let fallback = h3.mark_quic_failed_and_fallback("example.com");
    assert_eq!(fallback, HttpProtocol::Http2);

    // Subsequent negotiation during the backoff window yields HTTP/2 directly
    let next_negotiated = h3.negotiate_protocol("example.com", 443);
    assert_eq!(next_negotiated, HttpProtocol::Http2);

    // Connection migration simulation
    let state = QuicConnectionState::Established;
    let migrated = h3.simulate_connection_migration(state);
    assert_eq!(migrated, QuicConnectionState::Migrating);
    let re_established = h3.simulate_connection_migration(migrated);
    assert_eq!(re_established, QuicConnectionState::Established);
}

#[test]
fn test_m017_double_keyed_cache_partitioning() {
    let mut cache = HttpCache::new();

    // Top-Level Site A vs Top-Level Site B loading the same 3rd party resource
    let partition_a = CachePartitionKey::new("https://site-a.com", "https://cdn.tracker.net");
    let partition_b = CachePartitionKey::new("https://site-b.com", "https://cdn.tracker.net");
    let resource_url = "https://cdn.tracker.net/script.js".to_string();

    let mut headers = HeaderMap::new();
    headers.set("Cache-Control", "public, max-age=3600");
    headers.set("ETag", "\"v1-unique-hash\"");

    let req_headers = HeaderMap::new();

    // Store in partition A
    cache.put(
        partition_a.clone(),
        resource_url.clone(),
        CacheResponseData::new(
            200,
            "OK",
            headers,
            b"console.log('Site A context');".to_vec(),
        ),
        req_headers.clone(),
    );

    // Verify cache hit in partition A
    let hit_a = cache.get(&partition_a, &resource_url, &req_headers);
    assert!(hit_a.is_some());
    assert_eq!(hit_a.unwrap().body, b"console.log('Site A context');");

    // Verify cache MISS in partition B (Strict Double-Keyed Partitioning prevents cross-site tracking)
    let miss_b = cache.get(&partition_b, &resource_url, &req_headers);
    assert!(miss_b.is_none());
}

#[test]
fn test_m017_cache_control_revalidation_and_range_requests() {
    let mut cache = HttpCache::new();
    let partition = CachePartitionKey::new("https://tulpar.org", "https://tulpar.org");
    let url = "https://tulpar.org/data.bin".to_string();

    let mut headers = HeaderMap::new();
    headers.set("Cache-Control", "max-age=0, must-revalidate");
    headers.set("ETag", "\"etag-123\"");

    let req_headers = HeaderMap::new();
    let full_body = (0u8..100u8).collect::<Vec<u8>>();

    cache.put(
        partition.clone(),
        url.clone(),
        CacheResponseData::new(200, "OK", headers, full_body),
        req_headers.clone(),
    );

    // Because max-age=0, direct get should be stale (None)
    assert!(cache.get(&partition, &url, &req_headers).is_none());

    // Server returns 304 Not Modified with refreshed max-age
    let mut revalidate_headers = HeaderMap::new();
    revalidate_headers.set("Cache-Control", "max-age=3600");
    let updated = cache.revalidate_304(&partition, &url, &revalidate_headers);
    assert!(updated);

    // Now it should be fresh
    let fresh_entry = cache
        .get(&partition, &url, &req_headers)
        .expect("Should be fresh after 304");
    assert_eq!(fresh_entry.body.len(), 100);

    // Range slicing (bytes 10-19)
    let slice = fresh_entry
        .slice_range(10, 19)
        .expect("Range slice should succeed");
    assert_eq!(slice.len(), 10);
    assert_eq!(slice[0], 10);
    assert_eq!(slice[9], 19);
}

#[test]
fn test_m017_compression_bomb_shield_defense() {
    let shield = DecompressionBombShield::default();

    // Normal expansion (1000 bytes -> 2000 bytes, ratio 2x)
    assert!(shield.validate_decompression_chunk(1000, 2000).is_ok());

    // Decompression bomb: 1000 bytes -> 200,000 bytes (ratio 200x > 100x max limit)
    let bomb_err = shield.validate_decompression_chunk(1000, 200_000);
    assert!(bomb_err.is_err());
    assert!(matches!(
        bomb_err.unwrap_err(),
        DecompressionError::DecompressionBombDetected(_)
    ));

    // Absolute memory limit exceeded (> 64 MB)
    let limit_err = shield.validate_decompression_chunk(1_000_000, 70 * 1024 * 1024);
    assert!(limit_err.is_err());
    assert!(matches!(
        limit_err.unwrap_err(),
        DecompressionError::DecompressionBombDetected(_)
    ));
}

#[test]
fn test_m017_dns_cache_ttl_and_system_resolver() {
    let mut cache = DnsCache::new();
    let addr = "93.184.216.34".parse::<IpAddr>().unwrap();

    cache.insert("example.com", vec![addr], Duration::from_millis(50));
    assert_eq!(cache.get("example.com"), Some(vec![addr]));

    // System DNS resolver handles loopback and IPs
    let resolver = SystemDnsResolver;
    let res = resolver.resolve("127.0.0.1");
    assert!(
        matches!(res, DnsResolutionResult::Resolved(addrs) if addrs[0] == "127.0.0.1".parse::<IpAddr>().unwrap())
    );
}

#[test]
fn test_m017_doh_policies_and_captive_portal_detection() {
    let mut detector = CaptivePortalDetector::new();
    assert_eq!(detector.state, CaptivePortalState::NotDetected);

    // 200 with canonical content -> clean connection
    let state = detector.evaluate_probe_response(200, true);
    assert_eq!(state, CaptivePortalState::NotDetected);

    // 302 redirect to hotel portal -> Captive Portal Active
    let captive_state = detector.evaluate_probe_response(302, false);
    assert_eq!(captive_state, CaptivePortalState::CaptivePortalActive);

    // DoH Resolver configured in Strict mode
    let mut doh = DohResolver::new(DohPolicy::Strict, DohResolver::CLOUDFLARE_DOH);
    doh.captive_detector.state = CaptivePortalState::CaptivePortalActive;

    // In Strict mode, captive portal state triggers automatic bypass to system DNS
    let bypass_res = doh.resolve_with_policy("localhost");
    assert!(matches!(bypass_res, DnsResolutionResult::Resolved(_)));
}

#[test]
fn test_m017_proxy_configuration_and_bypass() {
    let proxy = ProxyConfig::new_http("proxy.corporate.internal", 8080);

    // Bypass loopback
    assert_eq!(proxy.resolve_proxy_for_host("localhost"), ProxyType::Direct);
    assert_eq!(proxy.resolve_proxy_for_host("127.0.0.1"), ProxyType::Direct);

    // External host goes through proxy
    assert_eq!(
        proxy.resolve_proxy_for_host("api.github.com"),
        ProxyType::Http {
            host: "proxy.corporate.internal".to_string(),
            port: 8080
        }
    );
}

#[test]
fn test_m017_hsts_preload_and_dynamic_upgrade() {
    let mut hsts = HstsManager::new();

    // Preloaded domain upgrade
    let mut url_github = TulparUrl::parse("http://github.com/rust-lang/rust").unwrap();
    assert!(hsts.upgrade_url_if_needed(&mut url_github));
    assert_eq!(url_github.scheme, "https");
    assert_eq!(url_github.port, 443);

    // Dynamically learned domain upgrade
    hsts.update_hsts_header(
        "tulpar-browser.org",
        "max-age=31536000; includeSubDomains; preload",
    );
    let mut url_sub = TulparUrl::parse("http://docs.tulpar-browser.org/manual").unwrap();
    assert!(hsts.upgrade_url_if_needed(&mut url_sub));
    assert_eq!(url_sub.scheme, "https");
}

#[test]
fn test_m017_request_cancellation_token() {
    let token = RequestCancellationToken::new();
    assert!(!token.is_cancelled());

    token.cancel();
    assert!(token.is_cancelled());

    let mut req = HttpRequest::new("GET", TulparUrl::parse("http://127.0.0.1:9").unwrap());
    req.cancellation_token = Some(token);

    let client = HttpClient::new();
    let err = client.execute(req).unwrap_err();
    assert_eq!(err, HttpError::Cancelled);
}
