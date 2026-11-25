//! WPT JS, DOM Bindings, and Event Loop Conformance Tests.
//! Reference Commit: WPT SHA 65f24dc (Pinned visual baseline)

use std::cell::RefCell;
use std::rc::Rc;

use tulpar_html::HtmlParser;
use tulpar_js::{BoaRuntimeAdapter, DomBridge, EventLoop, JsRuntime, TimerManager};

#[test]
fn test_wpt_microtask_checkpoint_order() {
    let html = "<html><body><div id=box></div></body></html>";
    let tree = Rc::new(RefCell::new(HtmlParser::parse(html)));
    let event_loop = Rc::new(RefCell::new(EventLoop::new()));
    let timers = Rc::new(RefCell::new(TimerManager::new()));

    let bridge = DomBridge::new(tree.clone(), event_loop.clone(), timers.clone());
    let mut adapter = BoaRuntimeAdapter::new();
    bridge.install(&mut adapter).unwrap();

    let script = r#"
        console.log("start");
        Promise.resolve().then(() => {
            console.log("promise1");
        }).then(() => {
            console.log("promise2");
        });
        console.log("end");
    "#;

    adapter.execute_script(script).unwrap();
    event_loop
        .borrow_mut()
        .run_until_idle(&mut adapter)
        .unwrap();

    let logs = bridge.console_logs();
    assert_eq!(logs, vec!["start", "end", "promise1", "promise2"]);
}

#[test]
fn test_wpt_queue_microtask_callback_execution() {
    let html = "<html><body></body></html>";
    let tree = Rc::new(RefCell::new(HtmlParser::parse(html)));
    let event_loop = Rc::new(RefCell::new(EventLoop::new()));
    let timers = Rc::new(RefCell::new(TimerManager::new()));

    let bridge = DomBridge::new(tree.clone(), event_loop.clone(), timers.clone());
    let mut adapter = BoaRuntimeAdapter::new();
    bridge.install(&mut adapter).unwrap();

    let script = r#"
        console.log("start");
        queueMicrotask(() => {
            console.log("microtask executed");
        });
        console.log("end");
    "#;

    adapter.execute_script(script).unwrap();
    event_loop
        .borrow_mut()
        .run_until_idle(&mut adapter)
        .unwrap();

    let logs = bridge.console_logs();
    assert_eq!(logs, vec!["start", "end", "microtask executed"]);
}

#[test]
fn test_wpt_set_timeout_callback_execution() {
    let html = "<html><body></body></html>";
    let tree = Rc::new(RefCell::new(HtmlParser::parse(html)));
    let event_loop = Rc::new(RefCell::new(EventLoop::new()));
    let timers = Rc::new(RefCell::new(TimerManager::new()));

    let bridge = DomBridge::new(tree.clone(), event_loop.clone(), timers.clone());
    let mut adapter = BoaRuntimeAdapter::new();
    bridge.install(&mut adapter).unwrap();

    let script = r#"
        setTimeout(() => {
            console.log("timeout executed");
        }, 50);
    "#;

    adapter.execute_script(script).unwrap();
    assert_eq!(timers.borrow().active_timers_count(), 1);

    // Tick 50ms to advance timer into event loop
    timers.borrow_mut().tick(50, &mut event_loop.borrow_mut());
    assert_eq!(timers.borrow().active_timers_count(), 0);

    // Execute event loop task
    event_loop
        .borrow_mut()
        .run_until_idle(&mut adapter)
        .unwrap();

    let logs = bridge.console_logs();
    assert_eq!(logs, vec!["timeout executed"]);
}

#[test]
fn test_wpt_dom_wrapper_cache_and_identity() {
    let html = "<html><body><div id=target><span>Child</span></div></body></html>";
    let tree = Rc::new(RefCell::new(HtmlParser::parse(html)));
    let event_loop = Rc::new(RefCell::new(EventLoop::new()));
    let timers = Rc::new(RefCell::new(TimerManager::new()));

    let bridge = DomBridge::new(tree.clone(), event_loop.clone(), timers.clone());
    let mut adapter = BoaRuntimeAdapter::new();
    bridge.install(&mut adapter).unwrap();

    let script = r#"
        const el1 = document.getElementById("target");
        const el2 = document.getElementById("target");
        console.log("identical=" + (el1 === el2));

        el1.customProp = "TulparValue";
        console.log("expando=" + el2.customProp);
    "#;

    adapter.execute_script(script).unwrap();
    let logs = bridge.console_logs();
    assert_eq!(logs, vec!["identical=true", "expando=TulparValue"]);
}

#[test]
fn test_wpt_remove_child_parent_verification() {
    let html = "<html><body><div id=p1><span id=c1></span></div><div id=p2></div></body></html>";
    let tree = Rc::new(RefCell::new(HtmlParser::parse(html)));
    let event_loop = Rc::new(RefCell::new(EventLoop::new()));
    let timers = Rc::new(RefCell::new(TimerManager::new()));

    let bridge = DomBridge::new(tree.clone(), event_loop.clone(), timers.clone());
    let mut adapter = BoaRuntimeAdapter::new();
    bridge.install(&mut adapter).unwrap();

    let script = r#"
        const p1 = document.getElementById("p1");
        const p2 = document.getElementById("p2");
        const c1 = document.getElementById("c1");

        var thrown = false;
        try {
            p2.removeChild(c1);
        } catch (e) {
            thrown = true;
            console.log("errorName=" + e.name);
        }
        console.log("thrown=" + thrown);
    "#;

    adapter.execute_script(script).unwrap();
    let logs = bridge.console_logs();
    assert_eq!(logs, vec!["errorName=NotFoundError", "thrown=true"]);
}

#[test]
fn test_wpt_remove_event_listener() {
    let html = "<html><body><button id=btn>Click</button></body></html>";
    let tree = Rc::new(RefCell::new(HtmlParser::parse(html)));
    let event_loop = Rc::new(RefCell::new(EventLoop::new()));
    let timers = Rc::new(RefCell::new(TimerManager::new()));

    let bridge = DomBridge::new(tree.clone(), event_loop.clone(), timers.clone());
    let mut adapter = BoaRuntimeAdapter::new();
    bridge.install(&mut adapter).unwrap();

    let script = r#"
        const btn = document.getElementById("btn");
        var count = 0;
        function handler() { count++; }

        btn.addEventListener("click", handler);
        btn.dispatchEvent(new Event("click"));
        console.log("afterFirst=" + count);

        btn.removeEventListener("click", handler);
        btn.dispatchEvent(new Event("click"));
        console.log("afterSecond=" + count);
    "#;

    adapter.execute_script(script).unwrap();
    let logs = bridge.console_logs();
    assert_eq!(logs, vec!["afterFirst=1", "afterSecond=1"]);
}

#[test]
fn test_wpt_reentrant_event_loop_execution() {
    let html = "<html><body></body></html>";
    let tree = Rc::new(RefCell::new(HtmlParser::parse(html)));
    let event_loop = Rc::new(RefCell::new(EventLoop::new()));
    let timers = Rc::new(RefCell::new(TimerManager::new()));

    let bridge = DomBridge::new(tree.clone(), event_loop.clone(), timers.clone());
    let mut adapter = BoaRuntimeAdapter::new();
    bridge.install(&mut adapter).unwrap();

    let script = r#"
        queueMicrotask(() => {
            console.log("nested-microtask-1");
            queueMicrotask(() => {
                console.log("nested-microtask-2");
            });
        });
    "#;

    adapter.execute_script(script).unwrap();
    event_loop
        .borrow_mut()
        .run_until_idle(&mut adapter)
        .unwrap();

    let logs = bridge.console_logs();
    assert_eq!(logs, vec!["nested-microtask-1", "nested-microtask-2"]);
}

#[test]
fn test_wpt_dom_mutation_via_js() {
    let html =
        "<html><head><title>Old Title</title></head><body><p id=msg>Original</p></body></html>";
    let tree = Rc::new(RefCell::new(HtmlParser::parse(html)));
    let event_loop = Rc::new(RefCell::new(EventLoop::new()));
    let timers = Rc::new(RefCell::new(TimerManager::new()));

    let bridge = DomBridge::new(tree.clone(), event_loop.clone(), timers.clone());
    let mut adapter = BoaRuntimeAdapter::new();
    bridge.install(&mut adapter).unwrap();

    let script = r#"
        document.title = "New Tulpar Title";
        const p = document.getElementById("msg");
        p.textContent = "Mutated Content via JS";
        p.setAttribute("class", "active-text");
    "#;

    adapter.execute_script(script).unwrap();
    event_loop
        .borrow_mut()
        .run_until_idle(&mut adapter)
        .unwrap();

    // Verify Title mutation in DOM
    let t = tree.borrow();
    let debug_tree = t.to_debug_string(t.document_id(), 0);
    assert!(
        debug_tree.contains("New Tulpar Title"),
        "Document title must be mutated"
    );
    assert!(
        debug_tree.contains("Mutated Content via JS"),
        "Text content must be mutated"
    );
    assert!(
        debug_tree.contains("active-text"),
        "Attribute class must be updated"
    );
}

#[test]
fn test_wpt_dom_create_element_and_append() {
    let html = "<html><body><div id=container></div></body></html>";
    let tree = Rc::new(RefCell::new(HtmlParser::parse(html)));
    let event_loop = Rc::new(RefCell::new(EventLoop::new()));
    let timers = Rc::new(RefCell::new(TimerManager::new()));

    let bridge = DomBridge::new(tree.clone(), event_loop.clone(), timers.clone());
    let mut adapter = BoaRuntimeAdapter::new();
    bridge.install(&mut adapter).unwrap();

    let script = r#"
        const container = document.getElementById("container");
        const newDiv = document.createElement("span");
        newDiv.id = "child-span";
        newDiv.textContent = "Dynamic Span";
        container.appendChild(newDiv);
    "#;

    adapter.execute_script(script).unwrap();
    event_loop
        .borrow_mut()
        .run_until_idle(&mut adapter)
        .unwrap();

    let t = tree.borrow();
    let debug_tree = t.to_debug_string(t.document_id(), 0);
    assert!(
        debug_tree.contains("<span"),
        "New element must be created and appended"
    );
    assert!(
        debug_tree.contains("child-span"),
        "New element ID must be set"
    );
    assert!(
        debug_tree.contains("Dynamic Span"),
        "New element text content must be attached"
    );
}

#[test]
fn test_wpt_inner_html_parser_integration() {
    let html = "<html><body><section id=app>Initial</section></body></html>";
    let tree = Rc::new(RefCell::new(HtmlParser::parse(html)));
    let event_loop = Rc::new(RefCell::new(EventLoop::new()));
    let timers = Rc::new(RefCell::new(TimerManager::new()));

    let bridge = DomBridge::new(tree.clone(), event_loop.clone(), timers.clone());
    let mut adapter = BoaRuntimeAdapter::new();
    bridge.install(&mut adapter).unwrap();

    let script = r#"
        const app = document.getElementById("app");
        app.innerHTML = "<h1 class=\"headline\">Parsed Heading</h1><p>Parsed Paragraph</p>";
    "#;

    adapter.execute_script(script).unwrap();
    event_loop
        .borrow_mut()
        .run_until_idle(&mut adapter)
        .unwrap();

    let t = tree.borrow();
    let debug_tree = t.to_debug_string(t.document_id(), 0);
    assert!(
        debug_tree.contains("<h1"),
        "innerHTML must parse and append <h1>"
    );
    assert!(
        debug_tree.contains("Parsed Heading"),
        "innerHTML must contain heading text"
    );
    assert!(
        debug_tree.contains("<p"),
        "innerHTML must parse and append <p>"
    );
    assert!(
        debug_tree.contains("Parsed Paragraph"),
        "innerHTML must contain paragraph text"
    );
}

#[test]
fn test_wpt_event_target_dispatch() {
    let html = "<html><body><button id=btn>Click me</button></body></html>";
    let tree = Rc::new(RefCell::new(HtmlParser::parse(html)));
    let event_loop = Rc::new(RefCell::new(EventLoop::new()));
    let timers = Rc::new(RefCell::new(TimerManager::new()));

    let bridge = DomBridge::new(tree.clone(), event_loop.clone(), timers.clone());
    let mut adapter = BoaRuntimeAdapter::new();
    bridge.install(&mut adapter).unwrap();

    let script = r#"
        const btn = document.getElementById("btn");
        var handled = false;
        var prevented = false;

        btn.addEventListener("click", (e) => {
            handled = true;
            e.preventDefault();
        });

        const ev = new CustomEvent("click");
        const allowed = btn.dispatchEvent(ev);
        console.log("handled=" + handled + ", allowed=" + allowed);
    "#;

    adapter.execute_script(script).unwrap();
    event_loop
        .borrow_mut()
        .run_until_idle(&mut adapter)
        .unwrap();

    let logs = bridge.console_logs();
    assert_eq!(logs, vec!["handled=true, allowed=false"]);
}

#[test]
fn test_wpt_timer_scheduler() {
    let html = "<html><body></body></html>";
    let tree = Rc::new(RefCell::new(HtmlParser::parse(html)));
    let event_loop = Rc::new(RefCell::new(EventLoop::new()));
    let timers = Rc::new(RefCell::new(TimerManager::new()));

    let bridge = DomBridge::new(tree.clone(), event_loop.clone(), timers.clone());
    let mut adapter = BoaRuntimeAdapter::new();
    bridge.install(&mut adapter).unwrap();

    let script = r#"
        var timerId = setTimeout(() => {}, 100);
        console.log("scheduled=" + (timerId > 0));
        clearTimeout(timerId);
    "#;

    adapter.execute_script(script).unwrap();
    event_loop
        .borrow_mut()
        .run_until_idle(&mut adapter)
        .unwrap();

    let logs = bridge.console_logs();
    assert_eq!(logs, vec!["scheduled=true"]);
}

#[test]
fn test_wpt_js_fetch_api_execution() {
    let server = tulpar_net::LocalTestServer::start();
    server.add_route("/api/greeting", |_req| {
        tulpar_net::TestServerResponse::json(r#"{"message":"Hello from Tulpar Network!"}"#)
            .with_header("Access-Control-Allow-Origin", "*")
    });

    let html = "<html><body></body></html>";
    let tree = Rc::new(RefCell::new(HtmlParser::parse(html)));
    let event_loop = Rc::new(RefCell::new(EventLoop::new()));
    let timers = Rc::new(RefCell::new(TimerManager::new()));

    let bridge = DomBridge::new(tree.clone(), event_loop.clone(), timers.clone());
    let mut adapter = BoaRuntimeAdapter::new();
    bridge.install(&mut adapter).unwrap();

    let script = format!(
        r#"
        fetch("{}")
            .then(res => res.json())
            .then(data => {{
                console.log("FETCH_MSG=" + data.message);
            }})
            .catch(err => {{
                console.log("FETCH_ERR=" + err);
            }});
        "#,
        server.url("/api/greeting")
    );

    adapter.execute_script(&script).unwrap();
    event_loop
        .borrow_mut()
        .run_until_idle(&mut adapter)
        .unwrap();

    let logs = bridge.console_logs();
    assert_eq!(logs, vec!["FETCH_MSG=Hello from Tulpar Network!"]);
}

#[test]
fn test_wpt_js_local_storage_and_session_storage() {
    let html = "<html><body></body></html>";
    let tree = Rc::new(RefCell::new(HtmlParser::parse(html)));
    let event_loop = Rc::new(RefCell::new(EventLoop::new()));
    let timers = Rc::new(RefCell::new(TimerManager::new()));

    let bridge = DomBridge::new(tree.clone(), event_loop.clone(), timers.clone());
    let mut adapter = BoaRuntimeAdapter::new();
    bridge.install(&mut adapter).unwrap();

    let script = r#"
        localStorage.setItem("user", "TulparTester");
        localStorage.setItem("theme", "dark");
        console.log("LS_LEN=" + localStorage.length);
        console.log("LS_USER=" + localStorage.getItem("user"));

        sessionStorage.setItem("tab_temp", "12345");
        console.log("SS_TEMP=" + sessionStorage.getItem("tab_temp"));

        localStorage.removeItem("theme");
        console.log("LS_LEN_AFTER_REM=" + localStorage.length);
        console.log("LS_THEME_NULL=" + localStorage.getItem("theme"));

        localStorage.clear();
        console.log("LS_LEN_CLEAR=" + localStorage.length);
    "#;

    adapter.execute_script(script).unwrap();
    event_loop
        .borrow_mut()
        .run_until_idle(&mut adapter)
        .unwrap();

    let logs = bridge.console_logs();
    assert_eq!(
        logs,
        vec![
            "LS_LEN=2",
            "LS_USER=TulparTester",
            "SS_TEMP=12345",
            "LS_LEN_AFTER_REM=1",
            "LS_THEME_NULL=null",
            "LS_LEN_CLEAR=0",
        ]
    );
}

#[test]
fn test_wpt_js_local_storage_origin_isolation() {
    let storage_engine = std::sync::Arc::new(tulpar_storage::StorageEngine::in_memory().unwrap());

    // Page A (origin A: https://site-a.com)
    let tree_a = Rc::new(RefCell::new(HtmlParser::parse("<html></html>")));
    let ev_a = Rc::new(RefCell::new(EventLoop::new()));
    let tm_a = Rc::new(RefCell::new(TimerManager::new()));
    let bridge_a =
        DomBridge::new(tree_a, ev_a.clone(), tm_a).with_storage_engine(storage_engine.clone());
    bridge_a.set_document_url(tulpar_net::TulparUrl::parse("https://site-a.com/page").unwrap());
    let mut adapter_a = BoaRuntimeAdapter::new();
    bridge_a.install(&mut adapter_a).unwrap();

    // Page B (origin B: https://site-b.com)
    let tree_b = Rc::new(RefCell::new(HtmlParser::parse("<html></html>")));
    let ev_b = Rc::new(RefCell::new(EventLoop::new()));
    let tm_b = Rc::new(RefCell::new(TimerManager::new()));
    let bridge_b =
        DomBridge::new(tree_b, ev_b.clone(), tm_b).with_storage_engine(storage_engine.clone());
    bridge_b.set_document_url(tulpar_net::TulparUrl::parse("https://site-b.com/page").unwrap());
    let mut adapter_b = BoaRuntimeAdapter::new();
    bridge_b.install(&mut adapter_b).unwrap();

    // Site A writes private token
    adapter_a
        .execute_script("localStorage.setItem('auth', 'token_a');")
        .unwrap();

    // Site B attempts to read 'auth'
    adapter_b
        .execute_script("console.log('SITE_B_AUTH=' + localStorage.getItem('auth'));")
        .unwrap();

    let logs_b = bridge_b.console_logs();
    assert_eq!(logs_b, vec!["SITE_B_AUTH=null"]);
}

#[test]
fn test_wpt_js_local_storage_quota_exceeded_exception() {
    let quota = tulpar_storage::QuotaManager::with_quotas(100, 1000); // 100 bytes limit
    let storage_engine = std::sync::Arc::new(
        tulpar_storage::StorageEngine::in_memory()
            .unwrap()
            .with_quota_manager(quota),
    );

    let tree = Rc::new(RefCell::new(HtmlParser::parse("<html></html>")));
    let ev = Rc::new(RefCell::new(EventLoop::new()));
    let tm = Rc::new(RefCell::new(TimerManager::new()));
    let bridge = DomBridge::new(tree, ev.clone(), tm).with_storage_engine(storage_engine);
    let mut adapter = BoaRuntimeAdapter::new();
    bridge.install(&mut adapter).unwrap();

    let script = r#"
        try {
            // Write 80 bytes (fits in 100 bytes)
            localStorage.setItem("key1", "x".repeat(80));
            console.log("FIRST_SET_OK");

            // Write another 80 bytes -> 160 > 100 -> Throws QuotaExceededError
            localStorage.setItem("key2", "y".repeat(80));
            console.log("SHOULD_NOT_REACH");
        } catch (e) {
            console.log("CAUGHT_NAME=" + e.name);
        }
    "#;

    adapter.execute_script(script).unwrap();
    ev.borrow_mut().run_until_idle(&mut adapter).unwrap();

    let logs = bridge.console_logs();
    assert_eq!(logs, vec!["FIRST_SET_OK", "CAUGHT_NAME=QuotaExceededError"]);
}

#[test]
fn test_wpt_js_session_storage_keys_and_tab_isolation() {
    let storage_engine = std::sync::Arc::new(tulpar_storage::StorageEngine::in_memory().unwrap());

    // Tab 1
    let tree1 = Rc::new(RefCell::new(HtmlParser::parse("<html></html>")));
    let ev1 = Rc::new(RefCell::new(EventLoop::new()));
    let tm1 = Rc::new(RefCell::new(TimerManager::new()));
    let bridge1 = DomBridge::new(tree1, ev1.clone(), tm1)
        .with_storage_engine(storage_engine.clone())
        .with_session_id("tab_1");
    let mut adapter1 = BoaRuntimeAdapter::new();
    bridge1.install(&mut adapter1).unwrap();

    // Tab 2 (same origin, distinct browsing context)
    let tree2 = Rc::new(RefCell::new(HtmlParser::parse("<html></html>")));
    let ev2 = Rc::new(RefCell::new(EventLoop::new()));
    let tm2 = Rc::new(RefCell::new(TimerManager::new()));
    let bridge2 = DomBridge::new(tree2, ev2.clone(), tm2)
        .with_storage_engine(storage_engine.clone())
        .with_session_id("tab_2");
    let mut adapter2 = BoaRuntimeAdapter::new();
    bridge2.install(&mut adapter2).unwrap();

    // Tab 1 writes items and checks key(index)
    let script1 = r#"
        sessionStorage.setItem("tab_key_a", "val_a");
        sessionStorage.setItem("tab_key_b", "val_b");
        console.log("TAB1_KEY0=" + sessionStorage.key(0));
        console.log("TAB1_KEY1=" + sessionStorage.key(1));
    "#;
    adapter1.execute_script(script1).unwrap();
    ev1.borrow_mut().run_until_idle(&mut adapter1).unwrap();

    // Tab 2 checks key and items (must be empty in tab 2)
    let script2 = r#"
        console.log("TAB2_LEN=" + sessionStorage.length);
        console.log("TAB2_KEY0=" + sessionStorage.key(0));
        console.log("TAB2_GET=" + sessionStorage.getItem("tab_key_a"));
    "#;
    adapter2.execute_script(script2).unwrap();
    ev2.borrow_mut().run_until_idle(&mut adapter2).unwrap();

    assert_eq!(
        bridge1.console_logs(),
        vec!["TAB1_KEY0=tab_key_a", "TAB1_KEY1=tab_key_b"]
    );
    assert_eq!(
        bridge2.console_logs(),
        vec!["TAB2_LEN=0", "TAB2_KEY0=null", "TAB2_GET=null"]
    );
}

#[test]
fn test_wpt_js_navigator_permissions_query() {
    let mut adapter = BoaRuntimeAdapter::new();
    let tree = Rc::new(RefCell::new(HtmlParser::parse(
        "<!doctype html><html><body></body></html>",
    )));
    let ev = Rc::new(RefCell::new(EventLoop::new()));
    let timers = Rc::new(RefCell::new(TimerManager::new()));
    let bridge = DomBridge::new(tree, ev.clone(), timers);

    // Initial query should return prompt
    bridge.install(&mut adapter).unwrap();

    let script = r#"
        navigator.permissions.query({ name: "geolocation" }).then(function(res) {
            console.log("INITIAL_GEO=" + res.state);
        });
    "#;
    adapter.execute_script(script).unwrap();
    ev.borrow_mut().run_until_idle(&mut adapter).unwrap();

    assert_eq!(bridge.console_logs(), vec!["INITIAL_GEO=prompt"]);

    // Now update permission manager to Granted for this origin
    let doc_origin = bridge.document_url().origin().ascii_serialization();
    let desc = tulpar_security::PermissionDescriptor {
        permission: tulpar_security::PermissionType::Geolocation,
        origin: doc_origin,
        top_level_origin: None,
    };
    bridge.permission_manager().lock().unwrap().handle_decision(
        desc,
        tulpar_security::PermissionPromptDecision::AllowAlways,
        1700000000,
    );

    let script2 = r#"
        navigator.permissions.query({ name: "geolocation" }).then(function(res) {
            console.log("AFTER_GRANT_GEO=" + res.state);
        });
        navigator.permissions.query({ name: "camera" }).then(function(res) {
            console.log("CAMERA=" + res.state);
        });
    "#;
    adapter.execute_script(script2).unwrap();
    ev.borrow_mut().run_until_idle(&mut adapter).unwrap();

    assert_eq!(
        bridge.console_logs(),
        vec![
            "INITIAL_GEO=prompt",
            "AFTER_GRANT_GEO=granted",
            "CAMERA=prompt"
        ]
    );
}

#[test]
fn test_wpt_js_canvas_2d_and_media_elements() {
    let mut adapter = BoaRuntimeAdapter::new();
    let html = r#"<!doctype html><html><body><canvas id="c"></canvas><video id="v"></video></body></html>"#;
    let tree = Rc::new(RefCell::new(HtmlParser::parse(html)));
    let ev = Rc::new(RefCell::new(EventLoop::new()));
    let timers = Rc::new(RefCell::new(TimerManager::new()));
    let bridge = DomBridge::new(tree, ev.clone(), timers);

    bridge.install(&mut adapter).unwrap();

    let script = r##"
        var canvas = document.getElementById("c");
        var ctx = canvas.getContext("2d");
        ctx.fillStyle = "#ff0000";
        ctx.fillRect(10, 10, 50, 50);
        ctx.save();
        ctx.fillStyle = "#0000ff";
        ctx.restore();

        console.log("CANVAS_OPS=" + ctx._ops.length);

        var video = document.getElementById("v");
        console.log("VIDEO_INITIAL_PAUSED=" + video.paused);
        video.play();
        console.log("VIDEO_PLAYING=" + !video.paused);
        video.currentTime = 12.5;
        console.log("VIDEO_TIME=" + video.currentTime);
        video.volume = 0.5;
        console.log("VIDEO_VOL=" + video.volume);
    "##;
    adapter.execute_script(script).unwrap();
    ev.borrow_mut().run_until_idle(&mut adapter).unwrap();

    assert_eq!(
        bridge.console_logs(),
        vec![
            "CANVAS_OPS=3",
            "VIDEO_INITIAL_PAUSED=true",
            "VIDEO_PLAYING=true",
            "VIDEO_TIME=12.5",
            "VIDEO_VOL=0.5"
        ]
    );
}
