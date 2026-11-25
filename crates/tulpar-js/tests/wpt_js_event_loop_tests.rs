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
    event_loop.borrow_mut().run_until_idle(&mut adapter).unwrap();

    let logs = bridge.console_logs();
    assert_eq!(logs, vec!["start", "end", "promise1", "promise2"]);
}

#[test]
fn test_wpt_dom_mutation_via_js() {
    let html = "<html><head><title>Old Title</title></head><body><p id=msg>Original</p></body></html>";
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
    event_loop.borrow_mut().run_until_idle(&mut adapter).unwrap();

    // Verify Title mutation in DOM
    let t = tree.borrow();
    let debug_tree = t.to_debug_string(t.document_id(), 0);
    assert!(debug_tree.contains("New Tulpar Title"), "Document title must be mutated");
    assert!(debug_tree.contains("Mutated Content via JS"), "Text content must be mutated");
    assert!(debug_tree.contains("active-text"), "Attribute class must be updated");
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
    event_loop.borrow_mut().run_until_idle(&mut adapter).unwrap();

    let t = tree.borrow();
    let debug_tree = t.to_debug_string(t.document_id(), 0);
    assert!(debug_tree.contains("<span"), "New element must be created and appended");
    assert!(debug_tree.contains("child-span"), "New element ID must be set");
    assert!(debug_tree.contains("Dynamic Span"), "New element text content must be attached");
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
    event_loop.borrow_mut().run_until_idle(&mut adapter).unwrap();

    let t = tree.borrow();
    let debug_tree = t.to_debug_string(t.document_id(), 0);
    assert!(debug_tree.contains("<h1"), "innerHTML must parse and append <h1>");
    assert!(debug_tree.contains("Parsed Heading"), "innerHTML must contain heading text");
    assert!(debug_tree.contains("<p"), "innerHTML must parse and append <p>");
    assert!(debug_tree.contains("Parsed Paragraph"), "innerHTML must contain paragraph text");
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
    event_loop.borrow_mut().run_until_idle(&mut adapter).unwrap();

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
    event_loop.borrow_mut().run_until_idle(&mut adapter).unwrap();

    let logs = bridge.console_logs();
    assert_eq!(logs, vec!["scheduled=true"]);
}
