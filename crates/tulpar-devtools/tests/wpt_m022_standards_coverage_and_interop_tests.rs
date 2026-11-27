//! Integration and Conformance Tests for Milestone M022:
//! - Web Standards Capability Matrix (13 domains, spec URLs, sections, owners).
//! - WPT Triage Dashboard & Clean-Room Interop Bug Tracker.
//! - Controlled Environment Real-World Compatibility Test Harness.
//! - Quirks Mode & Vendor Prefix Resolution.
//! - Standards Delta Change Monitoring & Monthly Triage.

use tulpar_devtools::compat::{
    DocumentCompatMode, InteropBugTracker, QuirksEngine, RealWorldCompatibilityHarness,
    RepresentativeCategory, StandardDomain, StandardsBody, StandardsCapabilityMatrix,
    StandardsChangeMonitor, SupportStatus, TestEnvironmentConfig, TriageCategory, TriagePriority,
    VendorPrefixResolver, WptTriageDashboard,
};

#[test]
fn test_standards_capability_matrix_completeness_and_honesty() {
    let matrix = StandardsCapabilityMatrix::new();
    let entries = matrix.entries();

    // Verify all 13 agreed high-value standard domains are covered
    let expected_domains = [
        StandardDomain::Html,
        StandardDomain::Dom,
        StandardDomain::Css,
        StandardDomain::Fetch,
        StandardDomain::Url,
        StandardDomain::Encoding,
        StandardDomain::Storage,
        StandardDomain::Workers,
        StandardDomain::WebSocket,
        StandardDomain::Canvas,
        StandardDomain::WebGLWebGPU,
        StandardDomain::Accessibility,
        StandardDomain::Media,
    ];

    for domain in expected_domains {
        let domain_entries = matrix.filter_by_domain(domain);
        assert!(
            !domain_entries.is_empty(),
            "Domain {:?} must have at least one capability entry",
            domain
        );

        for entry in domain_entries {
            assert!(!entry.feature_name.is_empty());
            assert!(entry.spec_url.starts_with("https://"));
            assert!(!entry.spec_section.is_empty());
            assert!(!entry.implementation_owner.is_empty());
            assert!(!entry.test_identifiers.is_empty());
        }
    }

    // Verify honest support status markings
    let partial_or_exp = matrix
        .filter_by_status(SupportStatus::Partial)
        .iter()
        .chain(matrix.filter_by_status(SupportStatus::Experimental).iter())
        .count();
    assert!(
        partial_or_exp > 0,
        "Matrix must honestly mark partial/experimental capabilities (e.g. WebGL/WebGPU wgpu compositor)"
    );

    assert_eq!(entries.len(), 13);
}

#[test]
fn test_wpt_triage_dashboard_and_category_grouping() {
    let mut dashboard = WptTriageDashboard::new();

    dashboard.record_triage(
        "css/css-grid/subgrid-baseline.html",
        TriageCategory::EngineBug,
        "Subgrid margin collapse edge-case in LayoutEngine",
        "layout-team",
        "TULPAR-8801",
    );

    dashboard.record_triage(
        "html/browsers/origin/cross-origin-leak.html",
        TriageCategory::UpstreamRegression,
        "Upstream WPT commit sha-abc changed expected iframe timing",
        "security-team",
        "TULPAR-8802",
    );

    dashboard.record_triage(
        "webgpu/api/validation/render_pipeline.html",
        TriageCategory::ExpectedFailure,
        "Pure JS WebGPU API not yet exposed in JS runtime (wgpu native only)",
        "graphics-team",
        "TULPAR-8803",
    );

    dashboard.record_triage(
        "webaudio/realtime-playback.html",
        TriageCategory::HarnessIssue,
        "Headless audio driver device mock timed out in CI runner",
        "media-team",
        "TULPAR-8804",
    );

    assert_eq!(dashboard.total_triaged(), 4);

    let summary = dashboard.category_summary();
    assert_eq!(summary.get("EngineBug"), Some(&1));
    assert_eq!(summary.get("UpstreamRegression"), Some(&1));
    assert_eq!(summary.get("ExpectedFailure"), Some(&1));
    assert_eq!(summary.get("HarnessIssue"), Some(&1));

    let item = dashboard
        .get_triage("css/css-grid/subgrid-baseline.html")
        .unwrap();
    assert_eq!(item.assigned_owner, "layout-team");
}

#[test]
fn test_interop_bug_tracker_clean_room_and_resolution() {
    let mut tracker = InteropBugTracker::new();

    tracker.file_bug(
        "INTEROP-101",
        "Form input value missing change event when modified via script",
        "HTML Forms §4.10",
        vec![
            "crbug.com/1122334".to_string(),
            "bugzilla.mozilla.org/998877".to_string(),
        ],
        "High",
        "forms-team",
    );

    let bug = tracker.get_bug("INTEROP-101").expect("Bug filed");
    assert!(bug.clean_room_verified, "Clean-room verification mandatory");
    assert_eq!(bug.external_references.len(), 2);
    assert!(!bug.is_resolved);
    assert_eq!(tracker.open_bugs_count(), 1);

    // Resolve bug
    assert!(tracker.resolve_bug("INTEROP-101"));
    assert_eq!(tracker.open_bugs_count(), 0);
}

#[test]
fn test_real_world_compatibility_harness_and_artifacts() {
    let config = TestEnvironmentConfig {
        locale: "tr-TR".to_string(),
        timezone: "Europe/Istanbul".to_string(),
        device_pixel_ratio: 2.0,
        viewport_width: 1920,
        viewport_height: 1080,
        enforce_clean_profile: true,
    };

    let mut harness = RealWorldCompatibilityHarness::new(config);

    // Record test across representative categories
    harness.record_test_run(
        "https://search.representative.com",
        RepresentativeCategory::SearchAndPortal,
        "hash_search_golden",
        18,
        0,
        45000,
        250,
        Some("hash_search_golden"),
    );

    harness.record_test_run(
        "https://bank.representative.gov.tr",
        RepresentativeCategory::GovernmentAndBanking,
        "hash_bank_golden",
        24,
        0,
        78000,
        320,
        Some("hash_bank_golden"),
    );

    harness.record_test_run(
        "https://shop.representative.com",
        RepresentativeCategory::ECommerce,
        "hash_shop_mismatched",
        55,
        1, // 1 console error
        120000,
        890,
        Some("hash_shop_expected"),
    );

    assert_eq!(harness.total_tested(), 3);
    let pass_rate = harness.pass_rate();
    assert!((pass_rate - 66.66).abs() < 1.0);
}

#[test]
fn test_vendor_prefix_resolver_and_quirks_mode() {
    // 1. Vendor Prefix Mapping
    let resolver = VendorPrefixResolver::new();
    assert_eq!(
        resolver.resolve_property("-webkit-box-sizing"),
        "box-sizing"
    );
    assert_eq!(
        resolver.resolve_property("-webkit-border-radius"),
        "border-radius"
    );
    assert_eq!(resolver.resolve_property("-webkit-transform"), "transform");
    assert_eq!(
        resolver.resolve_property("-webkit-user-select"),
        "user-select"
    );
    assert_eq!(
        resolver.resolve_property("-webkit-justify-content"),
        "justify-content"
    );
    // Standard property preserved
    assert_eq!(resolver.resolve_property("display"), "display");

    assert!(resolver.is_vendor_prefixed("-webkit-appearance"));
    assert!(resolver.is_vendor_prefixed("-moz-transform"));
    assert!(!resolver.is_vendor_prefixed("color"));

    // 2. Quirks Mode Detection per HTML5 spec §13.2
    assert_eq!(
        QuirksEngine::determine_compat_mode(Some("html"), None, None),
        DocumentCompatMode::NoQuirks
    );

    // Missing DOCTYPE -> Quirks Mode
    assert_eq!(
        QuirksEngine::determine_compat_mode(None, None, None),
        DocumentCompatMode::Quirks
    );

    // Legacy HTML 3.0 DTD -> Quirks Mode
    assert_eq!(
        QuirksEngine::determine_compat_mode(
            Some("html"),
            Some("-//W3O//DTD W3 HTML 3.0//EN"),
            None
        ),
        DocumentCompatMode::Quirks
    );
}

#[test]
fn test_standards_change_monitor_and_monthly_triage() {
    let mut monitor = StandardsChangeMonitor::new();
    assert!(monitor.total_tracked() >= 2);

    monitor.record_change(
        "DELTA-CSS-SUBGRID-2026",
        StandardsBody::W3c,
        "CSS Grid Level 2",
        "Subgrid repeat(auto-fit) definition clarified",
        "sha-w3c-subgrid-44",
        TriagePriority::P0Critical,
        "2026-11",
    );

    let pending = monitor.get_pending_changes();
    assert!(pending
        .iter()
        .any(|d| d.change_id == "DELTA-CSS-SUBGRID-2026"));

    // Triage the change
    assert!(monitor.mark_status("DELTA-CSS-SUBGRID-2026", "ActionRequired"));
    assert_eq!(
        monitor
            .get_pending_changes()
            .iter()
            .filter(|d| d.change_id == "DELTA-CSS-SUBGRID-2026")
            .count(),
        0
    );
}
