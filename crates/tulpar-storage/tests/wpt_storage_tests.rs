//! WPT Storage, Cookies, and Origin/Site Partitioning Tests (ADR-0006).

use std::time::{SystemTime, UNIX_EPOCH};
use tempfile::NamedTempFile;
use tulpar_security::PublicSuffixList;
use tulpar_storage::{
    ClearDataMask, LocalStorageArea, QuotaManager, StorageArea, StorageEngine, StorageError,
    StoragePartitionKey,
};

#[test]
fn test_wpt_local_storage_quota_exceeded() {
    // 100 KB custom quota for fast deterministic testing
    let quota = QuotaManager::with_quotas(100 * 1024, 10 * 1024 * 1024);
    let engine = StorageEngine::in_memory()
        .unwrap()
        .with_quota_manager(quota);
    let partition = StoragePartitionKey::for_origin("https://app.example.com");
    let ls = LocalStorageArea::new(engine, partition);

    // Write 60 KB item (OK)
    let chunk_60k = "x".repeat(60 * 1024);
    assert!(ls.set_item("data1", &chunk_60k).is_ok());
    assert_eq!(ls.length(), 1);

    // Write another 50 KB item -> 60KB + 50KB = 110KB > 100KB (QuotaExceededError)
    let chunk_50k = "y".repeat(50 * 1024);
    let err = ls.set_item("data2", &chunk_50k);
    assert!(matches!(err, Err(StorageError::QuotaExceeded(_))));

    // Previous data must remain untouched and length must remain 1
    assert_eq!(ls.length(), 1);
    assert_eq!(ls.get_item("data1").unwrap().len(), 60 * 1024);
    assert_eq!(ls.get_item("data2"), None);
}

#[test]
fn test_wpt_cross_origin_isolation_strictly_enforced() {
    let engine = StorageEngine::in_memory().unwrap();

    let origin_a = StoragePartitionKey::for_origin("https://bank.com:443");
    let origin_b = StoragePartitionKey::for_origin("https://bank.com:8443"); // Different port
    let origin_c = StoragePartitionKey::for_origin("http://bank.com:443"); // Different scheme
    let origin_d = StoragePartitionKey::for_origin("https://attacker.com");

    let ls_a = LocalStorageArea::new(engine.clone(), origin_a.clone());
    let ls_b = LocalStorageArea::new(engine.clone(), origin_b.clone());
    let ls_c = LocalStorageArea::new(engine.clone(), origin_c.clone());
    let ls_d = LocalStorageArea::new(engine.clone(), origin_d.clone());

    ls_a.set_item("session_token", "secret_a").unwrap();
    ls_b.set_item("session_token", "secret_b").unwrap();
    ls_c.set_item("session_token", "secret_c").unwrap();
    ls_d.set_item("session_token", "secret_d").unwrap();

    // Verify completely disjoint views
    assert_eq!(ls_a.get_item("session_token"), Some("secret_a".to_string()));
    assert_eq!(ls_b.get_item("session_token"), Some("secret_b".to_string()));
    assert_eq!(ls_c.get_item("session_token"), Some("secret_c".to_string()));
    assert_eq!(ls_d.get_item("session_token"), Some("secret_d".to_string()));

    // Clearing B leaves A, C, D completely intact
    ls_b.clear().unwrap();
    assert_eq!(ls_b.get_item("session_token"), None);
    assert_eq!(ls_a.get_item("session_token"), Some("secret_a".to_string()));
    assert_eq!(ls_c.get_item("session_token"), Some("secret_c".to_string()));
    assert_eq!(ls_d.get_item("session_token"), Some("secret_d".to_string()));
}

#[test]
fn test_wpt_double_keyed_partition_chips() {
    let engine = StorageEngine::in_memory().unwrap();

    // Embedded widget (cdn.widget.com) embedded in site1.com vs site2.com
    let part_site1 =
        StoragePartitionKey::for_origin_and_site("https://cdn.widget.com", "https://site1.com");
    let part_site2 =
        StoragePartitionKey::for_origin_and_site("https://cdn.widget.com", "https://site2.com");

    let ls1 = LocalStorageArea::new(engine.clone(), part_site1);
    let ls2 = LocalStorageArea::new(engine.clone(), part_site2);

    ls1.set_item("user_pref", "blue_theme").unwrap();
    ls2.set_item("user_pref", "red_theme").unwrap();

    // Double-keyed storage partitions must not leak between top-level sites
    assert_eq!(ls1.get_item("user_pref"), Some("blue_theme".to_string()));
    assert_eq!(ls2.get_item("user_pref"), Some("red_theme".to_string()));
}

#[test]
fn test_wpt_clear_site_data_subdomains_cookie_and_storage() {
    let engine = StorageEngine::in_memory().unwrap();
    let psl = PublicSuffixList::default();

    let pk_sub1 = StoragePartitionKey::for_origin("https://mail.example.co.uk");
    let pk_sub2 = StoragePartitionKey::for_origin("https://docs.example.co.uk");
    let pk_other = StoragePartitionKey::for_origin("https://example.com");

    engine
        .set_local_storage(&pk_sub1, "auth", "token1")
        .unwrap();
    engine
        .set_local_storage(&pk_sub2, "auth", "token2")
        .unwrap();
    engine
        .set_local_storage(&pk_other, "auth", "token3")
        .unwrap();

    // Clear site data for schemeful site "https://example.co.uk"
    engine
        .clear_site_data("https://example.co.uk", &psl, ClearDataMask::ALL)
        .unwrap();

    // Both subdomains belonging to example.co.uk must be wiped
    assert_eq!(engine.get_local_storage(&pk_sub1, "auth").unwrap(), None);
    assert_eq!(engine.get_local_storage(&pk_sub2, "auth").unwrap(), None);

    // example.com must be untouched
    assert_eq!(
        engine.get_local_storage(&pk_other, "auth").unwrap(),
        Some("token3".to_string())
    );
}

#[test]
fn test_wpt_sqlite_crash_recovery_and_wal() {
    let tmp = NamedTempFile::new().unwrap();
    let db_path = tmp.path().to_path_buf();

    let partition = StoragePartitionKey::for_origin("https://service.org");

    // Phase 1: Open, write data, drop engine (simulating shutdown)
    {
        let engine = StorageEngine::open(&db_path).unwrap();
        assert!(engine.check_integrity().unwrap());
        engine
            .set_local_storage(&partition, "status", "persisted")
            .unwrap();
    }

    // Phase 2: Reopen from disk, verify WAL recovery and data integrity
    {
        let engine = StorageEngine::open(&db_path).unwrap();
        assert!(engine.check_integrity().unwrap());
        let val = engine.get_local_storage(&partition, "status").unwrap();
        assert_eq!(val, Some("persisted".to_string()));
    }
}

#[test]
fn test_wpt_http_cache_put_get_lru_eviction() {
    let engine = StorageEngine::in_memory().unwrap();
    let partition = StoragePartitionKey::for_origin("https://api.gateway.io");

    let entry1 = tulpar_storage::engine::StoredCacheEntry {
        url: "https://api.gateway.io/item1".to_string(),
        method: "GET".to_string(),
        status: 200,
        headers: "content-type: application/json".to_string(),
        body: vec![1u8; 1024], // 1 KB
        response_time: 1000,
        etag: Some("\"etag-1\"".to_string()),
        last_modified: None,
        cache_control: Some("max-age=3600".to_string()),
    };

    let entry2 = tulpar_storage::engine::StoredCacheEntry {
        url: "https://api.gateway.io/item2".to_string(),
        method: "GET".to_string(),
        status: 200,
        headers: "content-type: application/json".to_string(),
        body: vec![2u8; 2048], // 2 KB
        response_time: 2000,
        etag: Some("\"etag-2\"".to_string()),
        last_modified: None,
        cache_control: Some("max-age=3600".to_string()),
    };

    engine.put_cache_entry(&partition, &entry1).unwrap();
    engine.put_cache_entry(&partition, &entry2).unwrap();

    // Verify cache hits
    let fetched1 = engine
        .get_cache_entry(&partition, "https://api.gateway.io/item1", "GET")
        .unwrap()
        .expect("Cache hit for item1");
    assert_eq!(fetched1.etag, Some("\"etag-1\"".to_string()));
    assert_eq!(fetched1.body.len(), 1024);

    // Evict 1000 bytes (should evict item2 or oldest based on last_accessed)
    let freed = engine.evict_lru_cache(1000).unwrap();
    assert!(freed >= 1000);
}

#[test]
fn test_wpt_cookie_storage_persistence_and_expiry() {
    let engine = StorageEngine::in_memory().unwrap();
    let partition = StoragePartitionKey::for_origin("https://secure.com");

    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;

    let cookie_valid = tulpar_storage::engine::StoredCookie {
        name: "sid".to_string(),
        value: "xyz123".to_string(),
        domain: "secure.com".to_string(),
        path: "/".to_string(),
        expires_at: Some(now + 3600), // Valid for 1 hour
        secure: true,
        http_only: true,
        same_site: "Strict".to_string(),
        created_at: now,
        last_accessed: now,
    };

    let cookie_expired = tulpar_storage::engine::StoredCookie {
        name: "old_pref".to_string(),
        value: "old".to_string(),
        domain: "secure.com".to_string(),
        path: "/".to_string(),
        expires_at: Some(now - 100), // Expired 100s ago
        secure: true,
        http_only: false,
        same_site: "Lax".to_string(),
        created_at: now - 1000,
        last_accessed: now - 500,
    };

    engine.save_cookie(&partition, &cookie_valid).unwrap();
    engine.save_cookie(&partition, &cookie_expired).unwrap();

    let all_cookies = engine.get_cookies(&partition).unwrap();
    assert_eq!(all_cookies.len(), 2);

    // Evict expired cookies
    let cleared = engine.clear_expired_cookies(now).unwrap();
    assert_eq!(cleared, 1);

    let active_cookies = engine.get_cookies(&partition).unwrap();
    assert_eq!(active_cookies.len(), 1);
    assert_eq!(active_cookies[0].name, "sid");
}
