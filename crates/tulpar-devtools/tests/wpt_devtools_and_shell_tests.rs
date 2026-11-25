//! Tulpar Engine DevTools, Chrome DevTools Protocol (CDP 1.3) & UI Shell Test Suite (M011).
//!
//! Verifies:
//! 1. WindowManager multi-window operations and window state transitions.
//! 2. TabStrip operations, active tab selection, and history stacks.
//! 3. History truncation on branch navigation.
//! 4. Omnibox URL detection vs search query conversion.
//! 5. Omnibox history suggestions.
//! 6. Focus and InputRouter event dispatching.
//! 7. CDP JSON-RPC parsing and error handling for malformed payloads.
//! 8. Unsupported CDP methods strictly returning -32601 MethodNotFound.
//! 9. Browser.getVersion conformance.
//! 10. Target domain: getTargets, createTarget, closeTarget.
//! 11. Target attach/detach session lifecycle and nonexistent target rejection.
//! 12. Page domain: navigate, reload, frameNavigated event, getNavigationHistory.
//! 13. Runtime domain: evaluate arithmetic and strings via Boa engine.
//! 14. Runtime domain: evaluation exception handling.
//! 15. Runtime domain: security boundary blocking host privilege escalation.
//! 16. DOM and CSS inspection: getDocument, querySelector, computed styles.
//! 17. Input domain: dispatchKeyEvent and dispatchMouseEvent.

use serde_json::json;
use tulpar_devtools::{
    CdpDispatcher, CdpRequest, InputEvent, InputRouter, Omnibox, OmniboxAction, TabStrip, UiShell,
    WindowManager, WindowState, CDP_PRODUCT_NAME, CDP_PROTOCOL_VERSION,
};

#[test]
fn test_window_manager_lifecycle_and_state() {
    let mut wm = WindowManager::new();
    let win1 = wm.create_window(1024, 768, "https://tulpar.org", 100);
    let win2 = wm.create_window(1920, 1080, "https://example.com", 101);

    assert_eq!(wm.window_count(), 2);
    assert_eq!(wm.active_window().unwrap().id, win2);

    // Switch active window
    wm.set_active_window(win1);
    assert_eq!(wm.active_window().unwrap().id, win1);
    assert!(wm.get_window(win1).unwrap().is_focused);
    assert!(!wm.get_window(win2).unwrap().is_focused);

    // Geometry & state transition
    let w1 = wm.get_window_mut(win1).unwrap();
    w1.resize(1280, 720);
    w1.set_state(WindowState::Maximized);
    assert_eq!(w1.width, 1280);
    assert_eq!(w1.height, 720);
    assert_eq!(w1.state, WindowState::Maximized);

    // Close window
    assert!(wm.close_window(win1));
    assert_eq!(wm.window_count(), 1);
    assert_eq!(wm.active_window().unwrap().id, win2);
}

#[test]
fn test_tab_strip_and_adjacent_tab_activation() {
    let mut strip = TabStrip::new();
    let t1 = strip.open_tab("https://a.com", 10);
    let t2 = strip.open_tab("https://b.com", 11);
    let t3 = strip.open_tab("https://c.com", 12);

    assert_eq!(strip.tab_count(), 3);
    assert_eq!(strip.active_tab().unwrap().id, t3);

    // Switch to middle tab
    strip.activate_tab(t2);
    assert_eq!(strip.active_tab().unwrap().id, t2);

    // Close active middle tab -> should activate adjacent tab
    strip.close_tab(t2);
    assert_eq!(strip.tab_count(), 2);
    assert_eq!(strip.active_tab().unwrap().id, t3);

    // Close remaining tabs
    strip.close_tab(t3);
    assert_eq!(strip.active_tab().unwrap().id, t1);
    strip.close_tab(t1);
    assert_eq!(strip.tab_count(), 0);
    assert!(strip.active_tab().is_none());
}

#[test]
fn test_navigation_history_stack_and_truncation() {
    let mut strip = TabStrip::new();
    let tab_id = strip.open_tab("https://step1.com", 100);

    let tab = strip.get_tab_mut(tab_id).unwrap();
    tab.navigate("https://step2.com", "Step 2", 101);
    tab.navigate("https://step3.com", "Step 3", 102);

    assert_eq!(tab.history.entries.len(), 3);
    assert_eq!(tab.history.current_index, 2);
    assert_eq!(tab.history.current().unwrap().url, "https://step3.com");
    assert!(tab.history.can_go_back());
    assert!(!tab.history.can_go_forward());

    // Back to step 2
    let prev = tab.history.go_back().unwrap();
    assert_eq!(prev.url, "https://step2.com");
    assert!(tab.history.can_go_forward());

    // Branch navigation to step 4 should truncate forward history (step 3 removed)
    tab.navigate("https://step4.com", "Step 4", 103);
    assert_eq!(tab.history.entries.len(), 3); // step1, step2, step4
    assert_eq!(tab.history.current().unwrap().url, "https://step4.com");
    assert!(!tab.history.can_go_forward());
}

#[test]
fn test_omnibox_url_vs_search_resolution() {
    let omnibox = Omnibox::new();

    // 1. Explicit schemes
    assert_eq!(
        omnibox.parse_input("https://tulpar.org/docs"),
        OmniboxAction::Navigate("https://tulpar.org/docs".to_string())
    );
    assert_eq!(
        omnibox.parse_input("about:blank"),
        OmniboxAction::Navigate("about:blank".to_string())
    );

    // 2. Localhost
    assert_eq!(
        omnibox.parse_input("localhost:8080"),
        OmniboxAction::Navigate("http://localhost:8080".to_string())
    );

    // 3. Domains
    assert_eq!(
        omnibox.parse_input("github.com"),
        OmniboxAction::Navigate("https://github.com".to_string())
    );

    // 4. Search terms
    match omnibox.parse_input("rust browser engine tutorial") {
        OmniboxAction::Search(url) => {
            assert!(url.contains("duckduckgo.com"));
            assert!(url.contains("rust+browser+engine+tutorial"));
        }
        OmniboxAction::Navigate(_) => panic!("Expected search action"),
    }
}

#[test]
fn test_omnibox_suggestions() {
    let omnibox = Omnibox::new();
    let history = vec![
        "https://crates.io".to_string(),
        "https://github.com".to_string(),
        "https://github.com/rust-lang".to_string(),
        "https://doc.rust-lang.org".to_string(),
    ];

    let suggestions = omnibox.generate_suggestions("git", &history);
    assert_eq!(suggestions.len(), 2);
    assert!(suggestions[0].contains("github.com"));
    assert!(suggestions[1].contains("rust-lang"));
}

#[test]
fn test_ui_shell_omnibox_and_navigation() {
    let mut shell = UiShell::new();
    assert_eq!(shell.window_manager.window_count(), 1);

    // Omnibox submission navigates active tab
    shell.submit_omnibox("https://tulpar.org", 100);
    let win = shell.window_manager.active_window().unwrap();
    assert_eq!(
        win.tab_strip.active_tab().unwrap().url,
        "https://tulpar.org"
    );

    // Open new tab
    let t2 = shell.open_new_tab("https://docs.rs", 101).unwrap();
    assert_eq!(shell.active_tab_id(), Some(t2));

    // Reload active tab
    assert!(shell.reload());

    // Close active tab
    assert!(shell.close_active_tab());
    assert_eq!(
        shell
            .window_manager
            .active_window()
            .unwrap()
            .tab_strip
            .tab_count(),
        1
    );
}

#[test]
fn test_input_router_event_dispatch() {
    let mut router = InputRouter::new();
    assert_eq!(router.dispatched_count, 0);

    router.dispatch(InputEvent::KeyDown {
        key: "Enter".to_string(),
        code: "Enter".to_string(),
        ctrl: false,
        alt: false,
        shift: false,
    });
    router.dispatch(InputEvent::MouseMove { x: 120.0, y: 340.0 });

    assert_eq!(router.dispatched_count, 2);
    match router.last_event {
        Some(InputEvent::MouseMove { x, y }) => {
            assert_eq!(x, 120.0);
            assert_eq!(y, 340.0);
        }
        _ => panic!("Expected MouseMove event"),
    }
}

#[test]
fn test_cdp_unsupported_method_error_code() {
    let mut dispatcher = CdpDispatcher::new();
    let req = CdpRequest {
        id: 42,
        method: "HeadlessExperimental.enable".to_string(),
        params: None,
        session_id: None,
    };

    let resp = dispatcher.dispatch_request(req, 100);
    assert_eq!(resp.id, 42);
    assert!(resp.result.is_none());
    let err = resp.error.expect("should return protocol error");
    assert_eq!(err.code, -32601);
    assert!(err.message.contains("HeadlessExperimental.enable"));
}

#[test]
fn test_cdp_json_parse_error() {
    let mut dispatcher = CdpDispatcher::new();
    let malformed_json = "{ id: 1, method: missing_quotes }";
    let resp_str = dispatcher.dispatch_json(malformed_json, 100);

    assert!(resp_str.contains("-32700"));
    assert!(resp_str.contains("Parse error"));
}

#[test]
fn test_cdp_browser_get_version() {
    let mut dispatcher = CdpDispatcher::new();
    let req = CdpRequest {
        id: 1,
        method: "Browser.getVersion".to_string(),
        params: None,
        session_id: None,
    };

    let resp = dispatcher.dispatch_request(req, 100);
    assert_eq!(resp.id, 1);
    let res = resp.result.unwrap();
    assert_eq!(res["protocolVersion"], CDP_PROTOCOL_VERSION);
    assert_eq!(res["product"], CDP_PRODUCT_NAME);
    assert_eq!(res["revision"], "M011");
}

#[test]
fn test_cdp_target_domain_and_sessions() {
    let mut dispatcher = CdpDispatcher::new();

    // 1. Get initial targets
    let list_req = CdpRequest {
        id: 10,
        method: "Target.getTargets".to_string(),
        params: None,
        session_id: None,
    };
    let list_resp = dispatcher.dispatch_request(list_req, 100);
    let targets = list_resp.result.unwrap()["targetInfos"]
        .as_array()
        .unwrap()
        .clone();
    assert_eq!(targets.len(), 1);
    let initial_target_id = targets[0]["targetId"].as_str().unwrap().to_string();

    // 2. Attach to target
    let attach_req = CdpRequest {
        id: 11,
        method: "Target.attachToTarget".to_string(),
        params: Some(json!({ "targetId": initial_target_id })),
        session_id: None,
    };
    let attach_resp = dispatcher.dispatch_request(attach_req, 101);
    let session_id = attach_resp.result.unwrap()["sessionId"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(session_id.starts_with("CB-SESSION-"));

    // 3. Attach to nonexistent target fails with security violation
    let invalid_attach = CdpRequest {
        id: 12,
        method: "Target.attachToTarget".to_string(),
        params: Some(json!({ "targetId": "nonexistent-target-999" })),
        session_id: None,
    };
    let invalid_resp = dispatcher.dispatch_request(invalid_attach, 102);
    assert_eq!(invalid_resp.error.unwrap().code, -32001);

    // 4. Detach session
    let detach_req = CdpRequest {
        id: 13,
        method: "Target.detachFromTarget".to_string(),
        params: Some(json!({ "sessionId": session_id })),
        session_id: None,
    };
    let detach_resp = dispatcher.dispatch_request(detach_req, 103);
    assert_eq!(detach_resp.result.unwrap()["success"], true);
}

#[test]
fn test_cdp_page_navigate_and_navigation_history() {
    let mut dispatcher = CdpDispatcher::new();

    // Navigate page
    let nav_req = CdpRequest {
        id: 20,
        method: "Page.navigate".to_string(),
        params: Some(json!({ "url": "https://tulpar.org/getting-started" })),
        session_id: None,
    };
    let nav_resp = dispatcher.dispatch_request(nav_req, 100);
    let nav_res = nav_resp.result.unwrap();
    assert_eq!(nav_res["frameId"], "main-frame");

    // Event stream should capture Page.frameNavigated
    assert_eq!(dispatcher.event_stream.len(), 1);
    assert_eq!(dispatcher.event_stream[0].method, "Page.frameNavigated");

    // Get navigation history
    let hist_req = CdpRequest {
        id: 21,
        method: "Page.getNavigationHistory".to_string(),
        params: None,
        session_id: None,
    };
    let hist_resp = dispatcher.dispatch_request(hist_req, 101);
    let hist_res = hist_resp.result.unwrap();
    assert_eq!(hist_res["entries"].as_array().unwrap().len(), 2);
}

#[test]
fn test_cdp_runtime_evaluate_arithmetic_and_strings() {
    let mut dispatcher = CdpDispatcher::new();

    // 1. Math evaluation
    let eval_req = CdpRequest {
        id: 30,
        method: "Runtime.evaluate".to_string(),
        params: Some(json!({ "expression": "100 * 4 + 20" })),
        session_id: None,
    };
    let eval_resp = dispatcher.dispatch_request(eval_req, 100);
    let res = eval_resp.result.unwrap();
    assert_eq!(res["result"]["type"], "number");
    assert_eq!(res["result"]["value"], "420");

    // 2. String evaluation
    let str_req = CdpRequest {
        id: 31,
        method: "Runtime.evaluate".to_string(),
        params: Some(json!({ "expression": "'Tulpar' + ' Engine'" })),
        session_id: None,
    };
    let str_resp = dispatcher.dispatch_request(str_req, 101);
    let str_res = str_resp.result.unwrap();
    assert_eq!(str_res["result"]["type"], "string");
    assert_eq!(str_res["result"]["value"], "Tulpar Engine");
}

#[test]
fn test_cdp_runtime_evaluate_syntax_error() {
    let mut dispatcher = CdpDispatcher::new();
    let err_req = CdpRequest {
        id: 35,
        method: "Runtime.evaluate".to_string(),
        params: Some(json!({ "expression": "function ( { broken syntax" })),
        session_id: None,
    };
    let err_resp = dispatcher.dispatch_request(err_req, 100);
    let res = err_resp.result.unwrap();
    assert!(res["exceptionDetails"].is_object());
}

#[test]
fn test_cdp_runtime_evaluate_security_boundary() {
    let mut dispatcher = CdpDispatcher::new();

    let hostile_req = CdpRequest {
        id: 39,
        method: "Runtime.evaluate".to_string(),
        params: Some(
            json!({ "expression": "const fs = require('fs'); fs.readFileSync('/etc/passwd')" }),
        ),
        session_id: None,
    };
    let hostile_resp = dispatcher.dispatch_request(hostile_req, 100);
    assert_eq!(hostile_resp.error.unwrap().code, -32001);
}

#[test]
fn test_cdp_dom_and_css_inspection() {
    let mut dispatcher = CdpDispatcher::new();

    // DOM.getDocument
    let doc_req = CdpRequest {
        id: 40,
        method: "DOM.getDocument".to_string(),
        params: None,
        session_id: None,
    };
    let doc_resp = dispatcher.dispatch_request(doc_req, 100);
    let root = doc_resp.result.unwrap()["root"].clone();
    assert_eq!(root["nodeName"], "#document");

    // DOM.querySelector
    let q_req = CdpRequest {
        id: 41,
        method: "DOM.querySelector".to_string(),
        params: Some(json!({ "nodeId": 1, "selector": "h1" })),
        session_id: None,
    };
    let q_resp = dispatcher.dispatch_request(q_req, 101);
    assert_eq!(q_resp.result.unwrap()["nodeId"], 10);

    // CSS.getComputedStyleForNode
    let css_req = CdpRequest {
        id: 42,
        method: "CSS.getComputedStyleForNode".to_string(),
        params: Some(json!({ "nodeId": 10 })),
        session_id: None,
    };
    let css_resp = dispatcher.dispatch_request(css_req, 102);
    let styles = css_resp.result.unwrap()["computedStyle"]
        .as_array()
        .unwrap()
        .clone();
    assert!(styles
        .iter()
        .any(|s| s["name"] == "display" && s["value"] == "block"));
}

#[test]
fn test_cdp_input_dispatch() {
    let mut dispatcher = CdpDispatcher::new();

    let key_req = CdpRequest {
        id: 50,
        method: "Input.dispatchKeyEvent".to_string(),
        params: Some(json!({ "type": "keyDown", "key": "Enter", "code": "Enter" })),
        session_id: None,
    };
    let key_resp = dispatcher.dispatch_request(key_req, 100);
    assert!(key_resp.result.is_some());

    let mouse_req = CdpRequest {
        id: 51,
        method: "Input.dispatchMouseEvent".to_string(),
        params: Some(json!({ "type": "mouseMoved", "x": 250.0, "y": 350.0 })),
        session_id: None,
    };
    let mouse_resp = dispatcher.dispatch_request(mouse_req, 101);
    assert!(mouse_resp.result.is_some());

    assert_eq!(dispatcher.ui_shell.input_router.dispatched_count, 2);
}
