//! M027 Integration Tests: JavaScript Runtime, IndexedDB, Cache API, WebCrypto, and Workers.

use std::sync::atomic::Ordering;
use std::time::Instant;
use tulpar_js::{
    BoaRuntimeAdapter, EventLoop, JsRuntime, ServiceWorkerContainer, ServiceWorkerState,
    TaskSource, ThreadWorker, WebCrypto,
};
use tulpar_storage::StorageEngine;

#[test]
fn test_m027_event_loop_and_microtasks() {
    let mut el = EventLoop::new();
    let mut runtime = BoaRuntimeAdapter::new();

    // Enqueue macro task
    el.queue_task(TaskSource::UserInteraction, |_rt| Ok(()));

    // Enqueue microtasks
    el.queue_microtask(|_rt| Ok(()));
    assert_eq!(el.pending_microtasks_count(), 1);

    let checkpoint_ran = el.perform_microtask_checkpoint(&mut runtime).unwrap();
    assert_eq!(checkpoint_ran, 1);
    assert_eq!(el.pending_microtasks_count(), 0);
}

#[test]
fn test_m027_webcrypto_subtle_full_suite() {
    let crypto = WebCrypto::new();

    // 1. Randomness & UUID
    let mut rand_buf = [0u8; 32];
    assert!(crypto.get_random_values(&mut rand_buf).is_ok());
    assert_ne!(rand_buf, [0u8; 32]);

    let uuid = crypto.random_uuid();
    assert_eq!(uuid.len(), 36);
    assert_eq!(&uuid[14..15], "4");

    // 2. Digest algorithms
    let d256 = crypto.subtle.digest("SHA-256", b"Tulpar-v3").unwrap();
    let d384 = crypto.subtle.digest("SHA-384", b"Tulpar-v3").unwrap();
    let d512 = crypto.subtle.digest("SHA-512", b"Tulpar-v3").unwrap();
    assert_eq!(d256.len(), 32);
    assert_eq!(d384.len(), 48);
    assert_eq!(d512.len(), 64);

    // 3. HMAC Sign & Verify
    let hmac_key = crypto
        .subtle
        .import_key(
            "raw",
            b"test-secret-key-32bytes-padding!",
            "HMAC",
            true,
            &["sign", "verify"],
        )
        .unwrap();
    let sig = crypto
        .subtle
        .sign("HMAC", &hmac_key, b"Authenticated message")
        .unwrap();
    let verified = crypto
        .subtle
        .verify("HMAC", &hmac_key, &sig, b"Authenticated message")
        .unwrap();
    assert!(verified);
    let tampered = crypto
        .subtle
        .verify("HMAC", &hmac_key, &sig, b"Tampered message")
        .unwrap();
    assert!(!tampered);

    // 4. AES-256-GCM Encrypt & Decrypt
    let aes_raw = [0x77u8; 32];
    let nonce = [0x55u8; 12];
    let aes_key = crypto
        .subtle
        .import_key("raw", &aes_raw, "AES-GCM", true, &["encrypt", "decrypt"])
        .unwrap();

    let plaintext = b"Sensitive persistent payload stored in IndexedDB";
    let ciphertext = crypto
        .subtle
        .encrypt("AES-GCM", &aes_key, &nonce, plaintext)
        .unwrap();
    assert_ne!(&ciphertext[..plaintext.len()], plaintext);

    let decrypted = crypto
        .subtle
        .decrypt("AES-GCM", &aes_key, &nonce, &ciphertext)
        .unwrap();
    assert_eq!(decrypted, plaintext);
}

#[test]
fn test_m027_indexed_db_and_cache_api_persistence() {
    let storage = StorageEngine::in_memory().unwrap();
    let idb = storage.indexed_db();
    let cache = storage.cache_storage();
    let part = "https://app.tulpar.org";

    // 1. IndexedDB: Open database and trigger versionchange upgrade
    let (db_info, upgradeneeded) = idb.open_db(part, "bank_db", Some(1)).unwrap();
    assert!(upgradeneeded);
    assert_eq!(db_info.version, 1);

    // Create object store & index
    idb.create_object_store(part, "bank_db", "accounts", Some("acc_id"), false)
        .unwrap();
    idb.create_index(part, "bank_db", "accounts", "by_iban", "iban", true, false)
        .unwrap();

    // Put records
    idb.put(
        part,
        "bank_db",
        "accounts",
        "acc:101",
        r#"{"acc_id":101,"iban":"TR01","balance":5000}"#,
    )
    .unwrap();
    idb.put(
        part,
        "bank_db",
        "accounts",
        "acc:102",
        r#"{"acc_id":102,"iban":"TR02","balance":12000}"#,
    )
    .unwrap();

    assert_eq!(idb.count(part, "bank_db", "accounts").unwrap(), 2);

    let acc1 = idb
        .get(part, "bank_db", "accounts", "acc:101")
        .unwrap()
        .unwrap();
    assert!(acc1.contains("5000"));

    // 2. Cache API: Open, put, match and delete
    cache.open(part, "static-v1").unwrap();
    cache
        .put(
            part,
            "static-v1",
            "https://app.tulpar.org/index.html",
            200,
            r#"{"content-type":"text/html"}"#,
            b"<!DOCTYPE html><html><body>Tulpar App</body></html>",
        )
        .unwrap();

    assert!(cache.has(part, "static-v1").unwrap());
    let entry = cache
        .match_req(part, "static-v1", "https://app.tulpar.org/index.html")
        .unwrap()
        .expect("Cached entry missing");
    assert_eq!(entry.status, 200);
    assert_eq!(
        entry.body,
        b"<!DOCTYPE html><html><body>Tulpar App</body></html>"
    );

    // Clear and delete
    assert!(cache.delete(part, "static-v1").unwrap());
    assert!(!cache.has(part, "static-v1").unwrap());
}

#[test]
fn test_m027_workers_and_service_workers() {
    // 1. Thread-isolated Web Worker
    let worker = ThreadWorker::spawn("worker.js", |rx, tx, term| {
        while !term.load(Ordering::SeqCst) {
            if let Ok(msg) = rx.recv() {
                if msg == "ping" {
                    let _ = tx.send("pong".to_string());
                } else if msg == "exit" {
                    break;
                }
            }
        }
    });

    worker.post_message("ping").unwrap();
    std::thread::sleep(std::time::Duration::from_millis(20));
    assert_eq!(worker.try_recv(), Some("pong".to_string()));

    worker.terminate();
    assert!(worker.is_terminated());

    // 2. Service Worker Container & Lifecycle
    let mut sw_container = ServiceWorkerContainer::new();
    let reg = sw_container
        .register("/service-worker.js", Some("/admin/"))
        .expect("SW registration failed");

    assert_eq!(reg.scope, "/admin/");
    assert_eq!(
        reg.active.as_ref().unwrap().state,
        ServiceWorkerState::Activated
    );

    // Fetch interception check
    let sw_match = sw_container.intercept_fetch("/admin/api/users");
    assert!(sw_match.is_some());
    assert_eq!(sw_match.unwrap().script_url, "/service-worker.js");
}

#[test]
fn test_m027_spa_workload_profiling_benchmark() {
    let mut runtime = BoaRuntimeAdapter::new();
    let iterations = 30;

    let mut json_durations = Vec::with_capacity(iterations);
    let mut array_durations = Vec::with_capacity(iterations);
    let mut func_durations = Vec::with_capacity(iterations);

    // 1. JSON parse & serialize benchmark (100 objects)
    let json_script = r#"
        {
            const raw = JSON.stringify(Array.from({length: 100}, (_, i) => ({id: i, title: `Item ${i}`, active: i % 2 === 0})));
            const parsed = JSON.parse(raw);
            parsed.length;
        }
    "#;

    for _ in 0..iterations {
        let t0 = Instant::now();
        let _ = runtime.execute_script(json_script).unwrap();
        json_durations.push(t0.elapsed().as_micros());
    }

    // 2. Array sorting and map benchmark (1000 numbers)
    let array_script = r#"
        {
            const arr = Array.from({length: 1000}, (_, i) => (i * 37) % 1000);
            arr.sort((a, b) => a - b);
            const mapped = arr.map(x => x * 2);
            mapped[0];
        }
    "#;

    for _ in 0..iterations {
        let t0 = Instant::now();
        let _ = runtime.execute_script(array_script).unwrap();
        array_durations.push(t0.elapsed().as_micros());
    }

    // 3. Recursive function calls benchmark
    let func_script = r#"
        {
            function fib(n) {
                if (n <= 1) return n;
                return fib(n - 1) + fib(n - 2);
            }
            fib(15);
        }
    "#;

    for _ in 0..iterations {
        let t0 = Instant::now();
        let _ = runtime.execute_script(func_script).unwrap();
        func_durations.push(t0.elapsed().as_micros());
    }

    json_durations.sort_unstable();
    array_durations.sort_unstable();
    func_durations.sort_unstable();

    let p50_idx = iterations / 2;
    let p95_idx = (iterations * 95) / 100;
    let p99_idx = (iterations * 99) / 100;

    println!(
        "[M027 SPA PROFILING] JSON Workload:  p50={}µs, p95={}µs, p99={}µs",
        json_durations[p50_idx], json_durations[p95_idx], json_durations[p99_idx]
    );
    println!(
        "[M027 SPA PROFILING] Array Workload: p50={}µs, p95={}µs, p99={}µs",
        array_durations[p50_idx], array_durations[p95_idx], array_durations[p99_idx]
    );
    println!(
        "[M027 SPA PROFILING] Function Calls: p50={}µs, p95={}µs, p99={}µs",
        func_durations[p50_idx], func_durations[p95_idx], func_durations[p99_idx]
    );

    // Verify all workloads complete reliably under predictable bounds
    assert!(json_durations[p50_idx] < 50_000);
    assert!(array_durations[p50_idx] < 100_000);
    assert!(func_durations[p50_idx] < 50_000);
}
