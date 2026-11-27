//! Integration and conformance tests for Milestone M021:
//! - Conformance CI (WPT regression gate, quarantine, Test262, TopSites).
//! - Live CDP DevTools (DOM/CSS edit, Tracing flamegraph, Network redaction, WebSocket transport).
//! - Continuous Fuzzing & Crash Deduplication.

use tulpar_devtools::cdp::dispatcher::redact_sensitive_headers;
use tulpar_devtools::cdp::{
    CdpDispatcher, CdpRequest, CdpResponse, CdpWebSocketConnection, WebSocketConnectionState,
};
use tulpar_devtools::conformance::{
    FlakyQuarantineEntry, SiteCategory, SiteFailureReason, Test262Runner, Test262Suite,
    TopSitesCrawlerPolicy, TopSitesHarness, WptHarness, WptOutcome, WptRunMode, WptTestRecord,
};
use tulpar_devtools::fuzzing::{CorpusManager, CrashDeduplicator, FuzzEngine, FuzzTargetKind};

#[test]
fn test_wpt_regression_gate_and_flaky_quarantine() {
    let mut harness = WptHarness::new("git-sha-m021-conformance", WptRunMode::PrSmoke);

    // Setup baseline: testA and testB were previously passing
    harness.set_baseline("css/selectors/pseudo-class.html", WptOutcome::Pass);
    harness.set_baseline("html/semantics/forms/button.html", WptOutcome::Pass);

    // Add flaky quarantine for a known flaky test
    harness.quarantine_test(FlakyQuarantineEntry {
        test_path: "html/browsers/history/flaky-history.html".to_string(),
        owner: "core-team".to_string(),
        expiry_date: "2026-12-31".to_string(),
        bug_id: "TULPAR-9042".to_string(),
        reason: "Timing sensitive animation frame in headless runner".to_string(),
    });

    // Record test results for current run
    harness.record_result(WptTestRecord {
        test_path: "css/selectors/pseudo-class.html".to_string(),
        subtest: None,
        outcome: WptOutcome::Pass,
        duration_ms: 12,
        error_message: None,
    });
    // This quarantined test fails, but should NOT block merge because it is quarantined
    harness.record_result(WptTestRecord {
        test_path: "html/browsers/history/flaky-history.html".to_string(),
        subtest: None,
        outcome: WptOutcome::Fail,
        duration_ms: 55,
        error_message: Some("Assertion failure".to_string()),
    });

    let report_clean = harness.evaluate_regressions();
    assert_eq!(report_clean.regressions.len(), 0);
    assert!(
        !report_clean.is_merge_blocked,
        "Quarantined failure must not block merge"
    );

    // Now introduce an unquarantined regression
    harness.record_result(WptTestRecord {
        test_path: "html/semantics/forms/button.html".to_string(),
        subtest: None,
        outcome: WptOutcome::Fail,
        duration_ms: 20,
        error_message: Some("Regressed styling".to_string()),
    });

    let report_regressed = harness.evaluate_regressions();
    assert_eq!(report_regressed.regressions.len(), 1);
    assert!(
        report_regressed.is_merge_blocked,
        "Unquarantined regression MUST block merge"
    );

    let json_report = harness.export_json_report();
    assert!(json_report.contains("TULPAR-9042"));
    assert!(json_report.contains("git-sha-m021-conformance"));
}

#[test]
fn test_test262_suite_and_negative_test_assertion() {
    let mut runner = Test262Runner::new("test262-pinned-sha-v2");

    // Positive test: passing
    runner.record_test(
        "built-ins/Array/prototype/map.js",
        Test262Suite::BuiltIns,
        "Array.prototype.map basic functionality",
        false,
        None,
        None,
        150,
    );

    // Negative test: expected to throw SyntaxError, actually threw SyntaxError -> PASS
    runner.record_test(
        "language/statements/let/redeclaration.js",
        Test262Suite::Language,
        "Redeclaration of let in same scope",
        true,
        Some("SyntaxError".to_string()),
        Some("SyntaxError: Identifier has already been declared"),
        80,
    );

    // Negative test: expected to throw TypeError, but threw ReferenceError -> FAIL
    runner.record_test(
        "language/expressions/call/invalid-callee.js",
        Test262Suite::Language,
        "Call of null should throw TypeError",
        true,
        Some("TypeError".to_string()),
        Some("ReferenceError: foo is not defined"),
        60,
    );

    assert_eq!(runner.records.len(), 3);
    assert_eq!(
        runner.records[0].outcome,
        tulpar_devtools::Test262Outcome::Pass
    );
    assert_eq!(
        runner.records[1].outcome,
        tulpar_devtools::Test262Outcome::Pass
    );
    assert_eq!(
        runner.records[2].outcome,
        tulpar_devtools::Test262Outcome::Fail
    );

    let pass_rate = runner.pass_rate();
    assert!((pass_rate - 66.66).abs() < 1.0, "Pass rate calculation");
}

#[test]
fn test_top_sites_crawler_harness_and_triage() {
    let policy = TopSitesCrawlerPolicy::default();
    assert!(policy.respect_robots_txt);
    assert!(policy.forbid_user_credentials);

    let mut harness = TopSitesHarness::new(policy);
    harness.record_crawl(
        1,
        "https://example-search.com",
        SiteCategory::SearchAndPortal,
        340,
        None,
        0,
        14,
        Some("sha256-mock-screenshot".to_string()),
    );

    harness.record_crawl(
        2,
        "https://broken-cert-site.org",
        SiteCategory::NewsAndMedia,
        120,
        Some(SiteFailureReason::TlsHandshakeFailed),
        1,
        0,
        None,
    );

    harness.record_crawl(
        3,
        "https://script-crash.net",
        SiteCategory::DeveloperTools,
        450,
        Some(SiteFailureReason::ScriptUncaughtException),
        3,
        22,
        None,
    );

    let summary = harness.generate_triage_summary();
    assert_eq!(summary["total_crawled"], 3);
    assert_eq!(summary["successful"], 1);
    assert_eq!(summary["failed"], 2);
}

#[test]
fn test_cdp_live_transport_and_message_queues() {
    let mut ws = CdpWebSocketConnection::new("conn_123");
    assert_eq!(ws.state, WebSocketConnectionState::Open);

    ws.receive_text_frame(r#"{"id":1,"method":"Browser.getVersion"}"#);
    assert_eq!(ws.incoming_queue.len(), 1);

    let resp = CdpResponse::success(1, serde_json::json!({"version":"1.3"}), None);
    ws.send_response(&resp);
    assert_eq!(ws.outgoing_queue.len(), 1);
    assert!(ws.outgoing_queue[0].contains("version"));

    ws.close();
    assert_eq!(ws.state, WebSocketConnectionState::Closed);
}

#[test]
fn test_cdp_dom_and_css_live_editing_and_tracing() {
    let mut dispatcher = CdpDispatcher::new();

    // 1. DOM live edit: setAttributeValue
    let set_attr_req = CdpRequest {
        id: 10,
        method: "DOM.setAttributeValue".to_string(),
        params: Some(serde_json::json!({
            "nodeId": 42,
            "name": "class",
            "value": "tulpar-live-styled"
        })),
        session_id: Some("session_1".to_string()),
    };
    let resp1 = dispatcher.dispatch_request(set_attr_req, 100);
    assert!(resp1.error.is_none());
    assert!(dispatcher
        .event_stream
        .iter()
        .any(|ev| ev.method == "DOM.attributeModified"));

    // 2. CSS live edit: setStyleTexts
    let edit_css_req = CdpRequest {
        id: 11,
        method: "CSS.setStyleTexts".to_string(),
        params: Some(serde_json::json!({
            "edits": [{ "styleSheetId": "sheet_1", "text": "body { background: #123456; }" }]
        })),
        session_id: Some("session_1".to_string()),
    };
    let resp2 = dispatcher.dispatch_request(edit_css_req, 101);
    assert!(resp2.error.is_none());

    // 3. Tracing domain: start, record instant, end
    let start_req = CdpRequest {
        id: 12,
        method: "Tracing.start".to_string(),
        params: None,
        session_id: None,
    };
    let resp3 = dispatcher.dispatch_request(start_req, 102);
    assert!(resp3.error.is_none());
    assert!(dispatcher.tracer.is_active());

    dispatcher.tracer.record_complete(
        "LayoutEngine::layout",
        "renderer",
        1000,
        250,
        serde_json::json!({"nodes": 16}),
    );

    let end_req = CdpRequest {
        id: 13,
        method: "Tracing.end".to_string(),
        params: None,
        session_id: None,
    };
    let resp4 = dispatcher.dispatch_request(end_req, 103);
    assert!(resp4.error.is_none());
    assert!(!dispatcher.tracer.is_active());
    assert!(dispatcher
        .event_stream
        .iter()
        .any(|ev| ev.method == "Tracing.dataCollected"));
    assert!(dispatcher
        .event_stream
        .iter()
        .any(|ev| ev.method == "Tracing.tracingComplete"));
}

#[test]
fn test_cdp_sensitive_data_redaction() {
    let headers = serde_json::json!({
        "Content-Type": "application/json",
        "Authorization": "Bearer super-secret-jwt-token-12345",
        "Cookie": "session_id=abcdef123456; secure_token=999888",
        "Set-Cookie": "auth_cookie=secret_val; HttpOnly",
        "X-Api-Key": "api-key-xyz-789",
        "User-Agent": "Tulpar/0.1.0"
    });

    let redacted = redact_sensitive_headers(&headers);
    assert_eq!(redacted["Content-Type"], "application/json");
    assert_eq!(redacted["User-Agent"], "Tulpar/0.1.0");
    assert_eq!(redacted["Authorization"], "[REDACTED]");
    assert_eq!(redacted["Cookie"], "[REDACTED]");
    assert_eq!(redacted["Set-Cookie"], "[REDACTED]");
    assert_eq!(redacted["X-Api-Key"], "[REDACTED]");
}

#[test]
fn test_continuous_fuzzing_engine_and_crash_deduplication() {
    let mut engine = FuzzEngine::new();
    assert!(!engine.corpus.is_empty());

    // Run clean fuzzing iterations
    assert!(engine.fuzz_once(
        FuzzTargetKind::Html,
        b"<div class='test'><p>Fuzzing</p></div>"
    ));
    assert!(engine.fuzz_once(FuzzTargetKind::Css, b"div.test { color: red; }"));
    assert!(engine.fuzz_once(FuzzTargetKind::Url, b"https://tulpar.org/path?q=1"));

    // Verify CrashDeduplicator grouping
    let mut deduplicator = CrashDeduplicator::new();
    let is_new1 = deduplicator.record_crash(
        "HtmlParser",
        b"<corrupt>",
        "Panic: unexpected EOF at parser.rs:42",
    );
    let is_new2 = deduplicator.record_crash(
        "HtmlParser",
        b"<corrupt2>",
        "Panic: unexpected EOF at parser.rs:42\nextra trace",
    );
    let is_new3 = deduplicator.record_crash(
        "CssParser",
        b"bad_css",
        "Panic: buffer overflow at css.rs:99",
    );

    assert!(is_new1, "First occurrence of crash must be recorded as new");
    assert!(!is_new2, "Duplicate crash signature must be deduplicated");
    assert!(is_new3, "Distinct crash in another parser must be recorded");
    assert_eq!(deduplicator.unique_crashes_count(), 2);

    // Test payload minimization
    let corpus = CorpusManager::new();
    let original = b"XXXXX_CRASH_TRIGGER_YYYYY";
    let minimized = corpus.minimize_payload(original, |slice| {
        slice.windows(13).any(|w| w == b"CRASH_TRIGGER")
    });
    assert_eq!(minimized, b"CRASH_TRIGGER");
}
