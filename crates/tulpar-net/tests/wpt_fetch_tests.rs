//! WPT Fetch, CORS, URL, Cookies, and Redirect Conformance Tests.
//! Reference Commit: WPT SHA 65f24dc (Pinned baseline)

use std::sync::{Arc, Mutex};
use tulpar_net::{
    CookieJar, FetchEngine, FetchRequest, LocalTestServer, Origin, RequestMode, TestServerResponse,
    TulparUrl,
};

#[test]
fn test_wpt_fetch_basic_http_get_and_json() {
    let server = LocalTestServer::start();
    server.add_route("/api/data", |_req| {
        TestServerResponse::json(r#"{"status":"success","version":"0.1.0"}"#)
    });

    let engine = FetchEngine::new();
    let url = TulparUrl::parse(&server.url("/api/data")).unwrap();
    let origin = url.origin();
    let req = FetchRequest::new(url, origin);

    let resp = engine.fetch(&req).expect("Fetch request must succeed");
    assert_eq!(resp.status, 200);
    assert!(resp.ok);
    assert_eq!(resp.headers.get("content-type"), Some("application/json"));
    assert!(resp.text().contains("success"));
}

#[test]
fn test_wpt_fetch_query_string_preserved_on_wire() {
    let server = LocalTestServer::start();
    server.add_route("/search", |req| {
        let q = req.query.clone().unwrap_or_default();
        TestServerResponse::ok(format!("query:{}", q))
    });

    let engine = FetchEngine::new();
    let url = TulparUrl::parse(&server.url("/search?q=tulpar+engine&limit=10")).unwrap();
    let origin = Origin::new("http", "127.0.0.1", url.port);
    let req = FetchRequest::new(url, origin);

    let resp = engine.fetch(&req).expect("Fetch must succeed");
    assert_eq!(resp.status, 200);
    assert_eq!(resp.text(), "query:q=tulpar+engine&limit=10");
}

#[test]
fn test_wpt_fetch_cors_allowed_and_blocked() {
    let server = LocalTestServer::start();

    // Route allowing example.com
    server.add_route("/cors-allowed", |_req| {
        TestServerResponse::ok("CORS payload")
            .with_header("Access-Control-Allow-Origin", "https://example.com")
    });

    // Route without CORS header
    server.add_route("/cors-blocked", |_req| {
        TestServerResponse::ok("Private data")
    });

    let engine = FetchEngine::new();
    let client_origin = Origin::new("https", "example.com", 443);

    // 1. Allowed request
    let url_allowed = TulparUrl::parse(&server.url("/cors-allowed")).unwrap();
    let mut req_allowed = FetchRequest::new(url_allowed, client_origin.clone());
    req_allowed.mode = RequestMode::Cors;
    let resp_allowed = engine
        .fetch(&req_allowed)
        .expect("CORS allowed request must succeed");
    assert_eq!(resp_allowed.status, 200);
    assert_eq!(resp_allowed.text(), "CORS payload");

    // 2. Blocked request (missing Access-Control-Allow-Origin)
    let url_blocked = TulparUrl::parse(&server.url("/cors-blocked")).unwrap();
    let mut req_blocked = FetchRequest::new(url_blocked, client_origin);
    req_blocked.mode = RequestMode::Cors;
    let err = engine.fetch(&req_blocked).unwrap_err();
    assert!(
        err.to_string().contains("CORS policy violation"),
        "Must block cross-origin request without CORS headers"
    );
}

#[test]
fn test_wpt_fetch_cors_preflight_options() {
    let server = LocalTestServer::start();

    server.add_route("/cors-preflight", |req| {
        if req.method == "OPTIONS" {
            TestServerResponse::ok("")
                .with_header("Access-Control-Allow-Origin", "https://client.org")
                .with_header("Access-Control-Allow-Methods", "PUT, DELETE")
                .with_header("Access-Control-Allow-Headers", "X-Custom-Token")
        } else if req.method == "PUT" {
            TestServerResponse::ok("PUT updated successfully")
                .with_header("Access-Control-Allow-Origin", "https://client.org")
        } else {
            TestServerResponse::ok("Method Not Allowed").with_header("Status", "405")
        }
    });

    let engine = FetchEngine::new();
    let client_origin = Origin::new("https", "client.org", 443);
    let url = TulparUrl::parse(&server.url("/cors-preflight")).unwrap();

    let mut req = FetchRequest::new(url, client_origin);
    req.method = "PUT".to_string();
    req.headers.set("X-Custom-Token", "Secret123");
    req.mode = RequestMode::Cors;

    let resp = engine
        .fetch(&req)
        .expect("Preflight and PUT request must succeed");
    assert_eq!(resp.status, 200);
    assert_eq!(resp.text(), "PUT updated successfully");
}

#[test]
fn test_wpt_fetch_redirect_following_and_loop_detection() {
    let server = LocalTestServer::start();

    let port = server.port();
    server.add_route("/start", move |_req| {
        TestServerResponse::redirect(format!("http://127.0.0.1:{}/final", port))
    });
    server.add_route("/final", |_req| {
        TestServerResponse::ok("Landed at destination")
    });

    // Circular redirect loop routes
    let port2 = server.port();
    let port3 = server.port();
    server.add_route("/loop-a", move |_req| {
        TestServerResponse::redirect(format!("http://127.0.0.1:{}/loop-b", port2))
    });
    server.add_route("/loop-b", move |_req| {
        TestServerResponse::redirect(format!("http://127.0.0.1:{}/loop-a", port3))
    });

    let engine = FetchEngine::new();

    // 1. Normal redirect
    let url_start = TulparUrl::parse(&server.url("/start")).unwrap();
    let origin = url_start.origin();
    let req = FetchRequest::new(url_start, origin.clone());
    let resp = engine.fetch(&req).unwrap();
    assert_eq!(resp.status, 200);
    assert!(resp.redirected);
    assert_eq!(resp.text(), "Landed at destination");

    // 2. Circular loop detection
    let url_loop = TulparUrl::parse(&server.url("/loop-a")).unwrap();
    let req_loop = FetchRequest::new(url_loop, origin);
    let err = engine.fetch(&req_loop).unwrap_err();
    assert!(
        err.to_string().contains("Redirect loop detected"),
        "Must abort on redirect loop"
    );
}

#[test]
fn test_wpt_fetch_cookies_set_and_transmit() {
    let server = LocalTestServer::start();

    server.add_route("/login", |_req| {
        TestServerResponse::ok("Logged in").with_header(
            "Set-Cookie",
            "auth_token=super_secret; Path=/; SameSite=Lax",
        )
    });

    server.add_route("/dashboard", |req| {
        if let Some(cookie) = req.headers.get("cookie") {
            TestServerResponse::ok(format!("Cookie received: {}", cookie))
        } else {
            TestServerResponse::ok("No cookie").with_header("Status", "401")
        }
    });

    let cookie_jar = Arc::new(Mutex::new(CookieJar::new()));
    let client = tulpar_net::HttpClient::new();
    let engine = FetchEngine::with_client(client, cookie_jar.clone());

    // Step 1: Login sets cookie
    let login_url = TulparUrl::parse(&server.url("/login")).unwrap();
    let origin = login_url.origin();
    let req1 = FetchRequest::new(login_url, origin.clone());
    let resp1 = engine.fetch(&req1).unwrap();
    assert_eq!(resp1.status, 200);
    assert_eq!(cookie_jar.lock().unwrap().len(), 1);

    // Step 2: Dashboard receives cookie
    let dash_url = TulparUrl::parse(&server.url("/dashboard")).unwrap();
    let req2 = FetchRequest::new(dash_url, origin);
    let resp2 = engine.fetch(&req2).unwrap();
    assert_eq!(resp2.status, 200);
    assert!(resp2.text().contains("auth_token=super_secret"));
}

#[test]
fn test_wpt_fetch_data_urls() {
    let engine = FetchEngine::new();
    let origin = Origin::new("https", "example.com", 443);

    let url = TulparUrl::parse("data:text/plain;base64,VHVscGFyIEVuZ2luZSBGZXRjaA==").unwrap();
    let req = FetchRequest::new(url, origin);
    let resp = engine.fetch(&req).unwrap();

    assert_eq!(resp.status, 200);
    assert_eq!(resp.text(), "Tulpar Engine Fetch");
}

#[test]
fn test_wpt_fetch_csp_connect_src_and_mixed_content_enforcement() {
    let engine = FetchEngine::new();

    // 1. CSP connect-src policy blocking
    let csp = tulpar_security::ContentSecurityPolicy::parse(
        "default-src 'self'; connect-src https://api.allowed.com",
    );
    let target_blocked = TulparUrl::parse("https://api.blocked.com/v1/data").unwrap();
    let doc_origin = Origin::new("https", "my-app.com", 443);
    let req = FetchRequest::new(target_blocked, doc_origin.clone()).with_csp(csp.clone());

    let res = engine.fetch(&req);
    assert!(
        res.is_err(),
        "Fetch to disallowed host must be rejected by CSP connect-src"
    );
    match res.unwrap_err() {
        tulpar_net::FetchError::BlockedByContentSecurityPolicy(msg) => {
            assert!(msg.contains("blocked by CSP connect-src policy"));
        }
        other => panic!("Expected BlockedByContentSecurityPolicy, got {:?}", other),
    }

    // 2. Mixed content blocking: HTTPS document fetching from external plain HTTP target
    let insecure_target = TulparUrl::parse("http://insecure-third-party.com/api").unwrap();
    let mixed_req = FetchRequest::new(insecure_target, doc_origin);
    let res_mixed = engine.fetch(&mixed_req);
    assert!(
        res_mixed.is_err(),
        "Insecure HTTP fetch from HTTPS origin must be blocked by Mixed Content policy"
    );
    match res_mixed.unwrap_err() {
        tulpar_net::FetchError::BlockedActiveMixedContent(msg) => {
            assert!(msg.contains("Insecure HTTP fetch"));
        }
        other => panic!("Expected BlockedActiveMixedContent, got {:?}", other),
    }
}

#[test]
fn test_tls_untrusted_certificate_rejection() {
    let client = tulpar_net::HttpClient::new();
    let url = TulparUrl::parse("https://untrusted-root.badssl.com/").unwrap();
    let req = tulpar_net::HttpRequest::new("GET", url);

    let res = client.execute(req);
    match res {
        Ok(resp) => panic!(
            "Should not accept untrusted certificate! Status: {}",
            resp.status
        ),
        Err(err) => {
            let msg = err.to_string();
            assert!(
                msg.contains("HandshakeFailure")
                    || msg.contains("TLS")
                    || msg.contains("Connection failed")
                    || msg.contains("I/O error"),
                "Unexpected error variant: {:?}",
                err
            );
        }
    }
}
