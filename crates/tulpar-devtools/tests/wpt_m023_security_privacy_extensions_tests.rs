//! Integration tests for Milestone M023:
//! Browser Security, Privacy, Extensions (Manifest V3), and User Product features.

use tulpar_devtools::extensions::{
    declarative_net::{
        DeclarativeNetRequestEngine, DnrAction, DnrActionType, DnrCondition, DnrRule,
    },
    service_worker::{
        ExtensionServiceWorker, ServiceWorkerEvent, ServiceWorkerLifecycle, ServiceWorkerState,
    },
    trust::{
        ExtensionTrustModel, PackageSignatureVerifier, RevocationBlocklist, SignedPackageManifest,
    },
};
use tulpar_devtools::product::{
    data_lifecycle::{
        BrowsingDataCategory, BrowsingDataCleaner, ClearDataOptions, DataExportImport, TimeRange,
    },
    shortcuts_theme::{
        ActionCommand, KeyboardShortcutManager, LocalizationDictionary, ThemeMode, ThemeSettings,
    },
    sync_policy::{SyncDecision, SyncPolicyManager},
};
use tulpar_devtools::shell::Bookmark;
use tulpar_security::fingerprinting::{FingerprintSurfaceKind, FingerprintingDefenses};
use tulpar_security::telemetry_privacy::{PrivacySettings, TelemetryPrivacyManager};
use tulpar_security::tracking_protection::{TrackingProtectionDecision, TrackingProtectionEngine};

#[test]
fn test_fingerprinting_defenses_canvas_noise_and_timer_clamping() {
    let defenses = FingerprintingDefenses::default();

    // 1. Canvas Readback Noise Injection
    let width = 64;
    let height = 64;
    let mut rgba_buffer = vec![128u8; width * height * 4];
    let original = rgba_buffer.clone();

    defenses.inject_canvas_noise(&mut rgba_buffer, 0x1234_5678);

    assert_eq!(rgba_buffer.len(), original.len());
    // Perturbed buffer must differ from raw buffer to defeat deterministic hash fingerprinting
    assert_ne!(
        rgba_buffer, original,
        "Canvas readback noise must alter image data"
    );

    // Noise should be deterministic for same session + seed
    let mut repeat_buffer = original.clone();
    defenses.inject_canvas_noise(&mut repeat_buffer, 0x1234_5678);
    assert_eq!(
        rgba_buffer, repeat_buffer,
        "Noise must be deterministic for identical context"
    );

    // 2. High-Resolution Timer Clamping (100 µs quantization)
    let raw_timestamp_micros = 12_345u64; // 12,345 µs
    let clamped_micros = defenses.clamp_timing_micros(raw_timestamp_micros);
    assert_eq!(
        clamped_micros, 12_300,
        "Timer must be clamped to 100 µs quantum boundary"
    );

    // 3. WebGL Spoofing
    let (vendor, renderer) = defenses.spoof_webgl_renderer();
    assert_eq!(vendor, "Tulpar Engine Graphics Foundation");
    assert_eq!(renderer, "Generic High-Performance WebGL Device");

    // Inventory check
    let surface = FingerprintingDefenses::surface_inventory();
    assert!(surface
        .iter()
        .any(|s| s.surface == FingerprintSurfaceKind::CanvasReadback));
    assert!(surface
        .iter()
        .any(|s| s.surface == FingerprintSurfaceKind::HighResolutionTimer));
    assert!(surface
        .iter()
        .any(|s| s.surface == FingerprintSurfaceKind::WebGLParameters));
}

#[test]
fn test_tracking_protection_and_cookie_partitioning() {
    let mut engine = TrackingProtectionEngine::default();
    engine.add_tracker("analytics.tracker.com");
    engine.add_tracker("adserver.tracking-network.net");

    // Blocked tracker (third-party)
    let dec_blocked = engine.evaluate_request("analytics.tracker.com", "news-site.org", true);
    assert_eq!(dec_blocked, TrackingProtectionDecision::BlockTrackerRequest);

    // Third-party, non-tracker -> PartitionStorageOnly (CHIPS partitioning)
    let dec_third_party =
        engine.evaluate_request("cdn.thirdparty-widget.org", "news-site.org", true);
    assert_eq!(
        dec_third_party,
        TrackingProtectionDecision::PartitionStorageOnly
    );

    // First-party -> Allow
    let dec_first_party = engine.evaluate_request("news-site.org", "news-site.org", false);
    assert_eq!(dec_first_party, TrackingProtectionDecision::Allow);

    // Allowlist user exception
    engine.add_exception("analytics.tracker.com");
    let dec_exception = engine.evaluate_request("analytics.tracker.com", "news-site.org", true);
    assert_eq!(
        dec_exception,
        TrackingProtectionDecision::Allow,
        "User exception allowlist must override tracker blocklist"
    );
}

#[test]
fn test_telemetry_opt_in_and_pii_scrubbing() {
    let mut manager = TelemetryPrivacyManager::new(PrivacySettings::default());

    // By default, strictly opt-in (telemetry & crash reporting disabled)
    assert!(!manager.settings.telemetry_enabled);
    assert!(!manager.settings.crash_reporting_enabled);

    let raw_stack = "Error at C:\\Users\\Alice\\tulpar-engine\\src\\main.rs:42\nAuthorization: Bearer secret_token_xyz123\nURL: https://bank.com/account?token=abcdef";

    // Submitting report without opt-in fails
    assert!(manager
        .prepare_crash_report("crash-01", 1_700_000_000, raw_stack, "Windows 11")
        .is_err());

    // Enable crash reporting opt-in
    manager.settings.crash_reporting_enabled = true;
    let processed = manager
        .prepare_crash_report("crash-01", 1_700_000_000, raw_stack, "Windows 11")
        .expect("Report should be processed when opt-in");

    // Verify PII scrubbing
    assert!(
        !processed.sanitized_stack_trace.contains("Alice"),
        "User path must be scrubbed"
    );
    assert!(processed.sanitized_stack_trace.contains("<USER>"));
    assert!(
        !processed
            .sanitized_stack_trace
            .contains("secret_token_xyz123"),
        "Bearer token must be redacted"
    );

    // Verify honest Private Browsing statement
    let statement = TelemetryPrivacyManager::private_browsing_guarantee_statement();
    assert!(
        statement.contains("ISP"),
        "Statement must honestly note ISP visibility"
    );
    assert!(
        statement.contains("never written to permanent disk"),
        "Statement must accurately describe disk guarantee"
    );
}

#[test]
fn test_declarative_net_request_rules_engine() {
    let mut engine = DeclarativeNetRequestEngine::new();

    // Rule 1: Block ads
    engine.add_rule(DnrRule {
        id: 1,
        priority: 10,
        action: DnrAction {
            action_type: DnrActionType::Block,
            redirect_url: None,
        },
        condition: DnrCondition {
            url_filter: "adserver".to_string(),
            is_url_filter_case_sensitive: false,
            domains: vec![],
            excluded_domains: vec![],
            resource_types: vec![],
        },
    });

    // Rule 2: Redirect HTTP to HTTPS
    engine.add_rule(DnrRule {
        id: 2,
        priority: 5,
        action: DnrAction {
            action_type: DnrActionType::Redirect,
            redirect_url: Some("https://safe.example.com/cdn/lib.js".to_string()),
        },
        condition: DnrCondition {
            url_filter: "http://insecure.example.com/lib.js".to_string(),
            is_url_filter_case_sensitive: false,
            domains: vec![],
            excluded_domains: vec![],
            resource_types: vec![],
        },
    });

    // Match Rule 1
    let match1 = engine.evaluate_request(
        "https://tracking.com/adserver/banner.png",
        "example.com",
        "image",
    );
    assert!(match1.is_some());
    assert_eq!(match1.unwrap().action_type, DnrActionType::Block);

    // Match Rule 2
    let match2 = engine.evaluate_request(
        "http://insecure.example.com/lib.js",
        "example.com",
        "script",
    );
    assert!(match2.is_some());
    let act2 = match2.unwrap();
    assert_eq!(act2.action_type, DnrActionType::Redirect);
    assert_eq!(
        act2.redirect_url.as_deref(),
        Some("https://safe.example.com/cdn/lib.js")
    );

    // No match
    let match_none = engine.evaluate_request(
        "https://example.com/styles.css",
        "example.com",
        "stylesheet",
    );
    assert!(match_none.is_none());
}

#[test]
fn test_extension_service_worker_lifecycle_and_quota() {
    let mut worker = ExtensionServiceWorker::new("ext_tulpar_shield", "service_worker.js");
    assert_eq!(worker.state, ServiceWorkerState::Stopped);

    // Event wakes worker and returns to Idle after dispatch
    let res = worker.dispatch_event(ServiceWorkerEvent::OnInstalled);
    assert!(res.is_ok());
    assert_eq!(worker.state, ServiceWorkerState::Idle);

    // Sleep when idle
    assert!(ServiceWorkerLifecycle::can_sleep(&worker));
    worker.sleep();
    assert_eq!(worker.state, ServiceWorkerState::Sleeping);

    // Quota breach terminates worker on next dispatch (limit is 32 MiB = 33,554,432 bytes)
    worker.update_memory_usage(40 * 1024 * 1024);
    let quota_result = worker.dispatch_event(ServiceWorkerEvent::OnActionClicked);
    assert!(
        quota_result.is_err(),
        "Memory exceeding 32 MiB must be rejected"
    );
    assert_eq!(worker.state, ServiceWorkerState::Stopped);
}

#[test]
fn test_extension_package_trust_and_revocation() {
    let mut trust_model = ExtensionTrustModel::new();
    let blocklist = RevocationBlocklist::new();

    let manifest = SignedPackageManifest {
        extension_id: "ext_test_123".to_string(),
        version: "1.0.0".to_string(),
        package_sha256: "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
            .to_string(),
        ed25519_signature: "abcdef1234567890".to_string(),
        public_key: "d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a".to_string(),
    };

    // Valid package verification
    assert!(PackageSignatureVerifier::verify(&manifest, &blocklist).is_ok());

    // Trust check: Unrevoked passes
    assert!(trust_model.evaluate_load(false, Some(&manifest)).is_ok());

    // Revoked ID gets blocked
    let mut blocklist_revoked = RevocationBlocklist::new();
    blocklist_revoked.revoke_id("ext_test_123");
    assert!(PackageSignatureVerifier::verify(&manifest, &blocklist_revoked).is_err());

    // Developer mode required for unpacked extension
    let unpacked_err = trust_model.evaluate_load(true, None);
    assert!(unpacked_err.is_err());

    trust_model.developer_mode_active = true;
    let unpacked_warning = trust_model.evaluate_load(true, None);
    assert!(unpacked_warning.is_ok());
    assert!(unpacked_warning.unwrap().unwrap().contains("Warning"));
}

#[test]
fn test_browsing_data_lifecycle_and_export_import() {
    let mut cleaner = BrowsingDataCleaner::new();

    let opts = ClearDataOptions {
        time_range: TimeRange::LastHour,
        categories: vec![
            BrowsingDataCategory::CookiesAndSiteData,
            BrowsingDataCategory::BrowsingHistory,
        ],
    };

    let cutoff = BrowsingDataCleaner::calculate_cutoff_timestamp(1_700_000_000, opts.time_range);
    assert_eq!(cutoff, 1_700_000_000 - 3600);

    let cleared_count = cleaner.clear_data(&opts, 1_700_000_000);
    assert_eq!(cleared_count, 2);

    // Bookmarks Export / Import
    let sample_bookmarks = vec![Bookmark {
        id: 1,
        title: "Tulpar Engine".to_string(),
        url: "https://tulpar.org".to_string(),
        folder_id: None,
        tags: vec![],
        added_at: 1_700_000_000,
    }];

    let exported =
        DataExportImport::export_bookmarks_json(&sample_bookmarks).expect("Export should succeed");
    assert!(exported.contains("https://tulpar.org"));

    let imported =
        DataExportImport::import_bookmarks_json(&exported).expect("Import should succeed");
    assert_eq!(imported.len(), 1);
    assert_eq!(imported[0].title, "Tulpar Engine");
}

#[test]
fn test_keyboard_shortcuts_theme_and_sync_policy() {
    // Keyboard shortcuts
    let shortcuts = KeyboardShortcutManager::default();
    assert_eq!(
        shortcuts.resolve_shortcut("Ctrl+T"),
        Some(ActionCommand::NewTab)
    );
    assert_eq!(
        shortcuts.resolve_shortcut("Ctrl+Shift+Delete"),
        Some(ActionCommand::ClearBrowsingData)
    );

    // Localization
    let dict_tr = LocalizationDictionary::new("tr-TR");
    assert_eq!(
        dict_tr.translate("clear_data_title"),
        "Tarama Verilerini Temizle"
    );
    assert_eq!(dict_tr.translate("unknown_key"), "unknown_key");

    let dict_en = LocalizationDictionary::new("en-US");
    assert_eq!(dict_en.translate("clear_data_title"), "Clear Browsing Data");

    // Theme settings
    let theme = ThemeSettings {
        mode: ThemeMode::Dark,
        high_contrast_borders: true,
        font_size_scale: 1.0,
    };
    assert!(theme.high_contrast_borders);
    assert_eq!(theme.mode, ThemeMode::Dark);

    // Sync Policy
    let mut sync_mgr = SyncPolicyManager::new();
    assert_eq!(sync_mgr.decision(), SyncDecision::LocalOnlyDefault);

    // Enabling sync without passphrase fails (< 8 chars)
    assert!(sync_mgr.enable_opt_in_sync("short").is_err());

    // Enabling sync with end-to-end passphrase succeeds
    assert!(sync_mgr
        .enable_opt_in_sync("StrongMasterPassphrase123!")
        .is_ok());
    assert_eq!(sync_mgr.decision(), SyncDecision::OptInEndToEndEncrypted);
}
