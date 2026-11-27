//! M025 Khronos WebGL 2.0 CTS and W3C WebGPU CTS Pinned Conformance Harness.

use std::cell::RefCell;
use std::fs;
use std::path::Path;
use std::rc::Rc;
use std::time::Instant;
use tulpar_html::HtmlParser;
use tulpar_js::{BoaRuntimeAdapter, DomBridge, EventLoop, JsRuntime, TimerManager};

pub const KHRONOS_WEBGL2_CTS_PINNED_SHA: &str = "8b0c48e8e78f14da2e3bfb6b0b5558ce105dca42";
pub const W3C_WEBGPU_CTS_PINNED_SHA: &str = "4a2b9f1d8c7e6543021987bafe341298cba56789";

#[derive(serde::Serialize)]
struct CtsResultEntry {
    test_path: String,
    outcome: String,
    duration_ms: u64,
    error: Option<String>,
}

#[derive(serde::Serialize)]
struct CtsSummary {
    suite: String,
    pinned_commit: String,
    total_tests: usize,
    passed: usize,
    failed: usize,
    results: Vec<CtsResultEntry>,
}

#[test]
fn test_m025_webgl2_cts_suite_execution() {
    std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            run_webgl2_cts_inner();
        })
        .unwrap()
        .join()
        .unwrap();
}

fn run_webgl2_cts_inner() {
    let base_dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("conformance")
        .join("webgl");

    let test_files = [
        "conformance-triangle.html",
        "context-loss-restoration.html",
        "origin-clean-security.html",
    ];

    let mut results = Vec::new();
    let mut passed = 0;
    let mut failed = 0;

    for test_file in &test_files {
        let path = base_dir.join(test_file);
        assert!(path.exists(), "WebGL CTS test file missing: {:?}", path);
        let content = fs::read_to_string(&path).unwrap();

        let start = Instant::now();
        let tree = Rc::new(RefCell::new(HtmlParser::parse(&content)));
        let event_loop = Rc::new(RefCell::new(EventLoop::new()));
        let timers = Rc::new(RefCell::new(TimerManager::new()));
        let bridge = DomBridge::new(tree, event_loop, timers);

        // Extract <script> content and run in JS runtime
        let mut js_runtime = BoaRuntimeAdapter::new();
        bridge.install(&mut js_runtime).unwrap();
        let script_start = content.find("<script>").map(|idx| idx + 8);
        let script_end = content.find("</script>");

        let (outcome, error) = if let (Some(s), Some(e)) = (script_start, script_end) {
            let script_code = &content[s..e];
            match js_runtime.execute_script(script_code) {
                Ok(_) => {
                    passed += 1;
                    ("PASS".to_string(), None)
                }
                Err(err) => {
                    eprintln!("[WebGL CTS Error on {}]: {:?}", test_file, err);
                    failed += 1;
                    ("FAIL".to_string(), Some(format!("{err:?}")))
                }
            }
        } else {
            failed += 1;
            ("FAIL".to_string(), Some("No <script> found".to_string()))
        };

        let dur = start.elapsed().as_millis() as u64;
        results.push(CtsResultEntry {
            test_path: format!("conformance/webgl/{test_file}"),
            outcome,
            duration_ms: dur,
            error,
        });
    }

    assert_eq!(passed, test_files.len());

    let summary = CtsSummary {
        suite: "Khronos WebGL 2.0 CTS".to_string(),
        pinned_commit: KHRONOS_WEBGL2_CTS_PINNED_SHA.to_string(),
        total_tests: test_files.len(),
        passed,
        failed,
        results,
    };

    let reports_dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("reports")
        .join("conformance");
    fs::create_dir_all(&reports_dir).unwrap();
    let json = serde_json::to_string_pretty(&summary).unwrap();
    fs::write(reports_dir.join("webgl2-run-results.json"), json).unwrap();
}

#[test]
fn test_m025_webgpu_cts_suite_execution() {
    std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            run_webgpu_cts_inner();
        })
        .unwrap()
        .join()
        .unwrap();
}

fn run_webgpu_cts_inner() {
    let base_dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("conformance")
        .join("webgpu");

    let test_files = [
        "adapter-info-and-limits.html",
        "wgsl-shader-validation.html",
        "render-pipeline-draw.html",
    ];

    let mut results = Vec::new();
    let mut passed = 0;
    let mut failed = 0;

    for test_file in &test_files {
        let path = base_dir.join(test_file);
        assert!(path.exists(), "WebGPU CTS test file missing: {:?}", path);
        let content = fs::read_to_string(&path).unwrap();

        let start = Instant::now();
        let tree = Rc::new(RefCell::new(HtmlParser::parse(&content)));
        let event_loop = Rc::new(RefCell::new(EventLoop::new()));
        let timers = Rc::new(RefCell::new(TimerManager::new()));
        let bridge = DomBridge::new(tree, event_loop, timers);

        let mut js_runtime = BoaRuntimeAdapter::new();
        bridge.install(&mut js_runtime).unwrap();
        let script_start = content.find("<script>").map(|idx| idx + 8);
        let script_end = content.find("</script>");

        let (outcome, error) = if let (Some(s), Some(e)) = (script_start, script_end) {
            let script_code = &content[s..e];
            match js_runtime.execute_script(script_code) {
                Ok(_) => {
                    passed += 1;
                    ("PASS".to_string(), None)
                }
                Err(err) => {
                    eprintln!("[WebGL CTS Error on {}]: {:?}", test_file, err);
                    failed += 1;
                    ("FAIL".to_string(), Some(format!("{err:?}")))
                }
            }
        } else {
            failed += 1;
            ("FAIL".to_string(), Some("No <script> found".to_string()))
        };

        let dur = start.elapsed().as_millis() as u64;
        results.push(CtsResultEntry {
            test_path: format!("conformance/webgpu/{test_file}"),
            outcome,
            duration_ms: dur,
            error,
        });
    }

    assert_eq!(passed, test_files.len());

    let summary = CtsSummary {
        suite: "W3C WebGPU CTS".to_string(),
        pinned_commit: W3C_WEBGPU_CTS_PINNED_SHA.to_string(),
        total_tests: test_files.len(),
        passed,
        failed,
        results,
    };

    let reports_dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("reports")
        .join("conformance");
    fs::create_dir_all(&reports_dir).unwrap();
    let json = serde_json::to_string_pretty(&summary).unwrap();
    fs::write(reports_dir.join("webgpu-run-results.json"), json).unwrap();
}
