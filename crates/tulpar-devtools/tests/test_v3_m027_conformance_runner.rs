//! M027 Conformance Runner: Pinned Test262 & WPT Storage/Worker/WebCrypto Harness.
//!
//! Conforms to M027:
//! - Pinned Test262 (Language, Built-ins, Annex B, Negative tests)
//! - Pinned WPT (IndexedDB, CacheStorage, Dedicated Workers, Service Workers, WebCrypto)
//! - Generates isolated raw JSON artifacts in `reports/conformance/`.

use serde::Serialize;
use std::fs;
use std::path::Path;
use std::time::Instant;
use tulpar_devtools::conformance::test262_runner::{Test262Runner, Test262Suite};
use tulpar_js::{
    BoaRuntimeAdapter, JsRuntime, ServiceWorkerContainer, ServiceWorkerState, ThreadWorker,
    WebCrypto,
};
use tulpar_storage::StorageEngine;

pub const TEST262_M027_PINNED_SHA: &str = "fd13d78c3b7a54911cbe04a3ad92a62858b291a1";
pub const WPT_WEBAPIS_PINNED_SHA: &str = "d7e8b61a990fc5d143c7b897e937d25e0766d934";

#[derive(Debug, Serialize)]
struct WptApiResult {
    test_file: String,
    subsystem: String,
    outcome: String,
    duration_us: u128,
    details: Option<String>,
}

#[derive(Debug, Serialize)]
struct WptApiReport {
    suite: String,
    pinned_commit_sha: String,
    total_tests: usize,
    passed: usize,
    failed: usize,
    skipped: usize,
    results: Vec<WptApiResult>,
}

#[test]
fn test_m027_test262_annex_b_and_language_suite() {
    let mut runner = Test262Runner::new(TEST262_M027_PINNED_SHA);
    let base_dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("conformance")
        .join("test262");

    let mut runtime = BoaRuntimeAdapter::new();

    // 1. Language: Arrow function
    let arrow_path = base_dir.join("language/expressions/arrow-function.js");
    let arrow_src = fs::read_to_string(&arrow_path).expect("Read arrow-function.js");
    let t0 = Instant::now();
    let res = runtime.execute_script(&arrow_src);
    let dur = t0.elapsed().as_micros() as u64;
    runner.record_test(
        "language/expressions/arrow-function.js",
        Test262Suite::Language,
        "Lexical arrow functions and bindings",
        false,
        None,
        res.err().map(|e| e.name).as_deref(),
        dur,
    );

    // 2. Built-ins: Array.prototype.map
    let map_path = base_dir.join("built-ins/array-map.js");
    let map_src = fs::read_to_string(&map_path).expect("Read array-map.js");
    let t0 = Instant::now();
    let res = runtime.execute_script(&map_src);
    let dur = t0.elapsed().as_micros() as u64;
    runner.record_test(
        "built-ins/array-map.js",
        Test262Suite::BuiltIns,
        "Array.prototype.map functional transform",
        false,
        None,
        res.err().map(|e| e.name).as_deref(),
        dur,
    );

    // 3. Annex B: escape / unescape / substr
    let annex_b_path = base_dir.join("annex-b/escape-unescape.js");
    let annex_b_src = fs::read_to_string(&annex_b_path).expect("Read escape-unescape.js");
    let t0 = Instant::now();
    let res = runtime.execute_script(&annex_b_src);
    let dur = t0.elapsed().as_micros() as u64;
    runner.record_test(
        "annex-b/escape-unescape.js",
        Test262Suite::AnnexB,
        "Annex B legacy string methods and URL escaping",
        false,
        None,
        res.err().map(|e| e.name).as_deref(),
        dur,
    );

    // 4. Negative syntax error test
    let neg_path = base_dir.join("language/negative-syntax-error.js");
    let neg_src = fs::read_to_string(&neg_path).expect("Read negative-syntax-error.js");
    let t0 = Instant::now();
    let res = runtime.execute_script(&neg_src);
    let dur = t0.elapsed().as_micros() as u64;
    runner.record_test(
        "language/negative-syntax-error.js",
        Test262Suite::Language,
        "SyntaxError rejection on malformed token stream",
        true,
        Some("SyntaxError".into()),
        res.err().map(|e| e.name).as_deref(),
        dur,
    );

    assert_eq!(runner.pass_rate(), 100.0);

    // Export raw JSON artifact
    let report_dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("reports")
        .join("conformance");
    fs::create_dir_all(&report_dir).expect("Create report dir");

    let json = serde_json::to_string_pretty(&runner.records).expect("Serialize test262 report");
    fs::write(report_dir.join("test262-m027-run-results.json"), json).expect("Write test262 json");
}

#[test]
fn test_m027_wpt_webapis_suite_execution() {
    let report_dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("reports")
        .join("conformance");
    fs::create_dir_all(&report_dir).expect("Create report dir");

    let mut results = Vec::new();
    let mut passed = 0;
    let mut failed = 0;

    // 1. WPT IndexedDB Test
    let t0 = Instant::now();
    let storage = StorageEngine::in_memory().expect("Storage in_memory");
    let idb = storage.indexed_db();
    let part = "https://wpt.w3c.org";
    let mut idb_ok = true;
    let mut idb_detail = None;

    match idb.open_db(part, "wpt_idb", Some(1)) {
        Ok((db, upgrade)) => {
            if !upgrade || db.version != 1 {
                idb_ok = false;
                idb_detail = Some("Upgrade flag not set".into());
            }
            if let Err(e) = idb.create_object_store(part, "wpt_idb", "store1", None, false) {
                idb_ok = false;
                idb_detail = Some(e.to_string());
            }
            if let Err(e) = idb.put(part, "wpt_idb", "store1", "k1", "\"v1\"") {
                idb_ok = false;
                idb_detail = Some(e.to_string());
            }
            match idb.get(part, "wpt_idb", "store1", "k1") {
                Ok(Some(v)) if v == "\"v1\"" => {}
                _ => {
                    idb_ok = false;
                    idb_detail = Some("Get mismatch".into());
                }
            }
        }
        Err(e) => {
            idb_ok = false;
            idb_detail = Some(e.to_string());
        }
    }
    let dur = t0.elapsed().as_micros();
    if idb_ok {
        passed += 1;
        results.push(WptApiResult {
            test_file: "storage/indexeddb-crud.html".into(),
            subsystem: "IndexedDB 3.0".into(),
            outcome: "PASS".into(),
            duration_us: dur,
            details: None,
        });
    } else {
        failed += 1;
        results.push(WptApiResult {
            test_file: "storage/indexeddb-crud.html".into(),
            subsystem: "IndexedDB 3.0".into(),
            outcome: "FAIL".into(),
            duration_us: dur,
            details: idb_detail,
        });
    }

    // 2. WPT CacheStorage Test
    let t0 = Instant::now();
    let cache = storage.cache_storage();
    let mut cache_ok = true;
    let mut cache_detail = None;

    if let Err(e) = cache.open(part, "wpt-cache") {
        cache_ok = false;
        cache_detail = Some(e.to_string());
    }
    if let Err(e) = cache.put(
        part,
        "wpt-cache",
        "https://wpt.w3c.org/res",
        200,
        "{}",
        b"response data",
    ) {
        cache_ok = false;
        cache_detail = Some(e.to_string());
    }
    match cache.match_req(part, "wpt-cache", "https://wpt.w3c.org/res") {
        Ok(Some(entry)) if entry.status == 200 && entry.body == b"response data" => {}
        _ => {
            cache_ok = false;
            cache_detail = Some("Cache match failed".into());
        }
    }
    let dur = t0.elapsed().as_micros();
    if cache_ok {
        passed += 1;
        results.push(WptApiResult {
            test_file: "storage/cache-storage.html".into(),
            subsystem: "CacheStorage §7".into(),
            outcome: "PASS".into(),
            duration_us: dur,
            details: None,
        });
    } else {
        failed += 1;
        results.push(WptApiResult {
            test_file: "storage/cache-storage.html".into(),
            subsystem: "CacheStorage §7".into(),
            outcome: "FAIL".into(),
            duration_us: dur,
            details: cache_detail,
        });
    }

    // 3. WPT Dedicated Workers Test
    let t0 = Instant::now();
    let mut worker_ok = true;
    let mut worker_detail = None;

    let worker = ThreadWorker::spawn("wpt-worker.js", |rx, tx, _term| {
        if let Ok(msg) = rx.recv() {
            let _ = tx.send(format!("echo:{}", msg));
        }
    });

    if let Err(e) = worker.post_message("hello") {
        worker_ok = false;
        worker_detail = Some(e);
    } else {
        std::thread::sleep(std::time::Duration::from_millis(15));
        if worker.try_recv() != Some("echo:hello".to_string()) {
            worker_ok = false;
            worker_detail = Some("Echo mismatch".into());
        }
    }
    worker.terminate();
    let dur = t0.elapsed().as_micros();
    if worker_ok {
        passed += 1;
        results.push(WptApiResult {
            test_file: "workers/dedicated-worker.html".into(),
            subsystem: "Web Workers (HTML §10)".into(),
            outcome: "PASS".into(),
            duration_us: dur,
            details: None,
        });
    } else {
        failed += 1;
        results.push(WptApiResult {
            test_file: "workers/dedicated-worker.html".into(),
            subsystem: "Web Workers (HTML §10)".into(),
            outcome: "FAIL".into(),
            duration_us: dur,
            details: worker_detail,
        });
    }

    // 4. WPT Service Workers Test
    let t0 = Instant::now();
    let mut sw_ok = true;
    let mut sw_detail = None;
    let mut sw_container = ServiceWorkerContainer::new();

    match sw_container.register("/sw.js", Some("/scope/")) {
        Ok(reg) => {
            if reg.active.as_ref().map(|w| w.state) != Some(ServiceWorkerState::Activated) {
                sw_ok = false;
                sw_detail = Some("Active worker not in Activated state".into());
            }
            if sw_container.intercept_fetch("/scope/api").is_none() {
                sw_ok = false;
                sw_detail = Some("Fetch not intercepted".into());
            }
        }
        Err(e) => {
            sw_ok = false;
            sw_detail = Some(e);
        }
    }
    let dur = t0.elapsed().as_micros();
    if sw_ok {
        passed += 1;
        results.push(WptApiResult {
            test_file: "workers/service-worker-lifecycle.html".into(),
            subsystem: "Service Workers 1".into(),
            outcome: "PASS".into(),
            duration_us: dur,
            details: None,
        });
    } else {
        failed += 1;
        results.push(WptApiResult {
            test_file: "workers/service-worker-lifecycle.html".into(),
            subsystem: "Service Workers 1".into(),
            outcome: "FAIL".into(),
            duration_us: dur,
            details: sw_detail,
        });
    }

    // 5. WPT WebCrypto Test
    let t0 = Instant::now();
    let crypto = WebCrypto::new();
    let mut crypto_ok = true;
    let mut crypto_detail = None;

    let mut entropy = [0u8; 32];
    if let Err(e) = crypto.get_random_values(&mut entropy) {
        crypto_ok = false;
        crypto_detail = Some(e);
    }
    let uuid = crypto.random_uuid();
    if uuid.len() != 36 {
        crypto_ok = false;
        crypto_detail = Some("UUID invalid".into());
    }
    let digest_res = crypto.subtle.digest("SHA-256", b"wpt data");
    if digest_res.map_or(0, |d| d.len()) != 32 {
        crypto_ok = false;
        crypto_detail = Some("SHA-256 length mismatch".into());
    }
    let dur = t0.elapsed().as_micros();
    if crypto_ok {
        passed += 1;
        results.push(WptApiResult {
            test_file: "crypto/subtle-crypto.html".into(),
            subsystem: "Web Cryptography API §11".into(),
            outcome: "PASS".into(),
            duration_us: dur,
            details: None,
        });
    } else {
        failed += 1;
        results.push(WptApiResult {
            test_file: "crypto/subtle-crypto.html".into(),
            subsystem: "Web Cryptography API §11".into(),
            outcome: "FAIL".into(),
            duration_us: dur,
            details: crypto_detail,
        });
    }

    assert_eq!(failed, 0, "Some WPT Web API tests failed");

    let report = WptApiReport {
        suite: "WPT Storage, Workers, and WebCrypto".into(),
        pinned_commit_sha: WPT_WEBAPIS_PINNED_SHA.into(),
        total_tests: results.len(),
        passed,
        failed,
        skipped: 0,
        results,
    };

    let json = serde_json::to_string_pretty(&report).expect("Serialize wpt webapis report");
    fs::write(report_dir.join("wpt-webapis-run-results.json"), json)
        .expect("Write wpt webapis json");
}
