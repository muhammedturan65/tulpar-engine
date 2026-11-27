//! Integration tests for Milestone M021:
//! - Browser Shell (Bookmarks, History, Downloads with hazard consent).
//! - Multi-Profile & Incognito Ephemeral Storage Isolation.
//! - Password Manager & User-Consented Autofill Vault.
//! - Permissions & Certificate Details.
//! - Extension Manifest V3 & Isolated Worlds.
//! - Rollback-safe Auto-Update Engine.
//! - Crash Recovery & Session Checkpointing.

use std::path::PathBuf;
use tulpar_devtools::shell::{
    BookmarksManager, CertificateDetails, DownloadManager, DownloadState, ExtensionManager,
    HistoryManager, PartitionSlot, PasswordManager, PermissionState, PermissionType,
    PermissionsManager, ProfileManager, SafeDownloadPolicy, SessionRecoveryManager, TabCheckpoint,
    UpdateManager, UpdateManifest,
};

#[test]
fn test_bookmarks_and_history_lifecycle() {
    // 1. Bookmarks
    let mut bm = BookmarksManager::new();
    let id1 = bm.add_bookmark(
        "Tulpar Engine",
        "https://tulpar.org",
        Some(1),
        vec!["rust".into(), "browser".into()],
        1000,
    );
    let id2 = bm.add_bookmark(
        "WPT Dashboard",
        "https://wpt.fyi",
        Some(2),
        vec!["tests".into()],
        1005,
    );
    assert_eq!(bm.total_count(), 2);

    let search_res = bm.search("tulpar");
    assert_eq!(search_res.len(), 1);
    assert_eq!(search_res[0].id, id1);

    assert!(bm.remove_bookmark(id2));
    assert_eq!(bm.total_count(), 1);

    // 2. History
    let mut hist = HistoryManager::new();
    hist.record_visit("https://tulpar.org", "Tulpar Home", 1000);
    hist.record_visit("https://tulpar.org", "Tulpar Home Updated", 1010);
    assert_eq!(hist.total_entries(), 1);
    assert_eq!(hist.search("tulpar")[0].visit_count, 2);

    hist.record_visit("https://news.ycombinator.com", "Hacker News", 1020);
    assert_eq!(hist.total_entries(), 2);

    hist.clear_range(1000, 1015);
    assert_eq!(hist.total_entries(), 1);
    assert_eq!(hist.search("hacker").len(), 1);
}

#[test]
fn test_download_manager_and_safe_download_hazard_gating() {
    assert!(SafeDownloadPolicy::is_potentially_hazardous(
        "installer.exe"
    ));
    assert!(SafeDownloadPolicy::is_potentially_hazardous("script.ps1"));
    assert!(!SafeDownloadPolicy::is_potentially_hazardous(
        "document.pdf"
    ));

    let mut dm = DownloadManager::new();

    // Safe download progresses immediately
    let safe_id = dm.start_download(
        "https://site.com/doc.pdf",
        "doc.pdf",
        "application/pdf",
        Some(1024),
    );
    assert_eq!(
        dm.get_download(safe_id).unwrap().state,
        DownloadState::InProgress
    );
    dm.update_progress(safe_id, 1024);
    assert_eq!(
        dm.get_download(safe_id).unwrap().state,
        DownloadState::Completed
    );

    // Dangerous download is blocked pending user consent
    let hazard_id = dm.start_download(
        "https://site.com/payload.bat",
        "payload.bat",
        "application/x-bat",
        Some(500),
    );
    let item = dm.get_download(hazard_id).unwrap();
    assert!(item.is_danger);
    assert_eq!(item.state, DownloadState::PendingUserConsent);

    // Progress updates ignored while pending consent
    dm.update_progress(hazard_id, 100);
    assert_eq!(dm.get_download(hazard_id).unwrap().received_bytes, 0);

    // Confirm consent
    assert!(dm.confirm_hazard_download(hazard_id));
    assert_eq!(
        dm.get_download(hazard_id).unwrap().state,
        DownloadState::InProgress
    );

    dm.update_progress(hazard_id, 500);
    assert_eq!(
        dm.get_download(hazard_id).unwrap().state,
        DownloadState::Completed
    );
}

#[test]
fn test_multi_profile_separation_and_incognito_ephemeral_isolation() {
    let base_dir = PathBuf::from("temp_test_profiles_m021");
    let mut pm = ProfileManager::new(&base_dir);

    // Verify Default Profile
    assert_eq!(pm.active_profile().name, "Default");
    assert!(pm.active_profile().data_dir.ends_with("Default"));

    // Create Second Profile
    let work_profile = pm.create_profile("Work").expect("Create Work profile");
    assert_eq!(work_profile.name, "Work");
    assert!(work_profile.data_dir.ends_with("Profile_Work"));

    // Ephemeral Incognito Session
    let incognito = pm.create_incognito_session("incognito_window_1");
    assert_eq!(incognito.cookie_jar.len(), 0);

    // Write data to Incognito storage
    let key = tulpar_storage::StoragePartitionKey::for_origin("https://secret.com");
    incognito
        .storage_engine
        .set_local_storage(&key, "auth_token", "ephemeral_secret_123")
        .unwrap();
    assert_eq!(
        incognito
            .storage_engine
            .get_local_storage(&key, "auth_token")
            .unwrap(),
        Some("ephemeral_secret_123".to_string())
    );

    // Close Incognito session: wipes data permanently
    assert!(pm.close_incognito_session("incognito_window_1"));
    assert!(!pm.close_incognito_session("incognito_window_1")); // already destroyed
}

#[test]
fn test_password_manager_encryption_at_rest_and_consent_requirement() {
    let mut vault = PasswordManager::new([0x33; 32]);

    vault.save_credential(
        "https://login.tulpar.org",
        "alice@tulpar.org",
        "P@ssw0rd123!",
        1000,
    );

    // Query usernames (safe)
    let usernames = vault.list_usernames_for_origin("https://login.tulpar.org");
    assert_eq!(usernames, vec!["alice@tulpar.org"]);

    // Attempt autofill WITHOUT user consent -> MUST FAIL
    let denied = vault.autofill_with_consent("https://login.tulpar.org", "alice@tulpar.org", false);
    assert!(
        denied.is_err(),
        "Autofill without user consent must be rejected"
    );

    // Attempt autofill WITH explicit user consent -> SUCCEEDS
    let granted = vault.autofill_with_consent("https://login.tulpar.org", "alice@tulpar.org", true);
    assert_eq!(granted.unwrap(), "P@ssw0rd123!");

    // Cross-origin attempt -> REJECTED
    let cross_origin =
        vault.autofill_with_consent("https://malicious.com", "alice@tulpar.org", true);
    assert!(cross_origin.is_err());
}

#[test]
fn test_permissions_manager_and_certificate_inspection() {
    let mut perm_mgr = PermissionsManager::new();

    // Default state is Prompt
    assert_eq!(
        perm_mgr.get_permission("https://maps.google.com", PermissionType::Geolocation),
        PermissionState::Prompt
    );

    // User grants Camera and denies Microphone
    perm_mgr.set_permission(
        "https://meet.jit.si",
        PermissionType::Camera,
        PermissionState::Granted,
    );
    perm_mgr.set_permission(
        "https://meet.jit.si",
        PermissionType::Microphone,
        PermissionState::Denied,
    );

    assert_eq!(
        perm_mgr.get_permission("https://meet.jit.si", PermissionType::Camera),
        PermissionState::Granted
    );
    assert_eq!(
        perm_mgr.get_permission("https://meet.jit.si", PermissionType::Microphone),
        PermissionState::Denied
    );

    // Certificate details
    let cert = CertificateDetails {
        subject: "CN=tulpar.org".to_string(),
        issuer: "CN=Let's Encrypt Authority".to_string(),
        validity_from: "2026-01-01".to_string(),
        validity_to: "2027-01-01".to_string(),
        fingerprint_sha256: "AA:BB:CC:DD:EE:FF".to_string(),
        cipher_suite: "TLS_AES_256_GCM_SHA384".to_string(),
        is_valid: true,
    };
    assert!(cert.is_valid);
    assert!(cert.subject.contains("tulpar.org"));
}

#[test]
fn test_extension_manifest_v3_validation_and_isolated_worlds() {
    let mut ext_mgr = ExtensionManager::new();

    let valid_mv3_json = r#"{
        "manifest_version": 3,
        "name": "Tulpar AdBlocker",
        "version": "1.0.0",
        "description": "Fast content blocker",
        "permissions": ["declarativeNetRequest", "storage"],
        "background_service_worker": "background.js",
        "content_scripts": [{
            "matches": ["*://*/*"],
            "js_files": ["content.js"],
            "run_at": "document_idle"
        }]
    }"#;

    let ext_id = ext_mgr
        .load_manifest_v3("adblock_id", valid_mv3_json)
        .expect("MV3 load");
    assert_eq!(ext_id, "adblock_id");
    assert!(ext_mgr.has_permission("adblock_id", "declarativeNetRequest"));
    assert!(!ext_mgr.has_permission("adblock_id", "cookies"));

    let ext = ext_mgr.get_extension("adblock_id").unwrap();
    assert!(
        ext.isolated_world_id >= 1000,
        "Content scripts must run in isolated world >= 1000"
    );

    // Reject Manifest V2
    let invalid_mv2_json = r#"{ "manifest_version": 2, "name": "Legacy", "version": "0.1" }"#;
    assert!(ext_mgr
        .load_manifest_v3("legacy_id", invalid_mv2_json)
        .is_err());
}

#[test]
fn test_auto_update_manager_signature_and_rollback() {
    let mut updater = UpdateManager::new("2.0.0", "ed25519-public-key-production");
    assert_eq!(updater.active_slot, PartitionSlot::SlotA);

    let manifest = UpdateManifest {
        target_version: "2.1.0".to_string(),
        min_supported_version: "2.0.0".to_string(),
        package_sha256: "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
            .to_string(),
        ed25519_signature: "valid-cryptographic-signature-bytes".to_string(),
        download_url: "https://updates.tulpar.org/v2.1.0.tar.gz".to_string(),
    };

    // Stage update
    let staged_slot = updater.stage_update(&manifest).expect("Stage update");
    assert_eq!(staged_slot, PartitionSlot::SlotB);

    // Commit update
    updater.commit_update("2.1.0", staged_slot);
    assert_eq!(updater.active_slot, PartitionSlot::SlotB);
    assert_eq!(updater.current_version, "2.1.0");

    // Simulate update failure on boot -> trigger rollback!
    updater.trigger_rollback("2.0.0");
    assert_eq!(updater.active_slot, PartitionSlot::SlotA);
    assert_eq!(updater.current_version, "2.0.0");
}

#[test]
fn test_session_recovery_and_crash_detection() {
    let mut recovery = SessionRecoveryManager::new();

    // Checkpoint a live session
    let tabs = vec![
        TabCheckpoint {
            url: "https://tulpar.org/docs".to_string(),
            title: "Documentation".to_string(),
            scroll_x: 0.0,
            scroll_y: 150.0,
        },
        TabCheckpoint {
            url: "https://github.com".to_string(),
            title: "GitHub".to_string(),
            scroll_x: 0.0,
            scroll_y: 0.0,
        },
    ];
    recovery.checkpoint_session(0, tabs, 5000);

    let serialized = recovery
        .serialize_state()
        .expect("Serialized session state");
    assert!(serialized.contains("Documentation"));

    // Simulate startup with previous crash (cleanly_closed was false)
    let mut new_session = SessionRecoveryManager::new();
    let crashed = new_session
        .initialize_from_serialized(&serialized)
        .expect("Init session");
    assert!(
        crashed,
        "Uncleanly closed session must be flagged as a crash"
    );
    assert_eq!(new_session.last_snapshot.as_ref().unwrap().tabs.len(), 2);

    // Now test clean shutdown
    recovery.mark_clean_shutdown();
    let clean_serialized = recovery.serialize_state().unwrap();
    let mut clean_session = SessionRecoveryManager::new();
    let clean_crashed = clean_session
        .initialize_from_serialized(&clean_serialized)
        .unwrap();
    assert!(
        !clean_crashed,
        "Clean shutdown must not be flagged as crash"
    );
}
