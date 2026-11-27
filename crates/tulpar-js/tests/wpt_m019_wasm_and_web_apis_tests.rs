//! WPT and integration tests for Milestone M019: WebAssembly MVP and Critical Web APIs.
//! Strictly tests Wasm parsing, execution, memory quotas, WebSocket framing,
//! Streams, Observers, Web Components, and Worker messaging per ADR-0013.

use std::cell::RefCell;
use std::rc::Rc;

use tulpar_core::NodeId;
use tulpar_dom::DocumentTree;
use tulpar_js::dom_bindings::DomBridge;
use tulpar_js::event_loop::EventLoop;
use tulpar_js::timers::TimerManager;
use tulpar_js::wasm::*;
use tulpar_js::web_apis::*;
use tulpar_js::{BoaRuntimeAdapter, JsRuntime};

/// Helper to generate a minimal valid Wasm module binary that exports "add(i32, i32) -> i32".
fn create_test_wasm_add_module() -> Vec<u8> {
    let mut bytes = Vec::new();
    // 1. Magic "\0asm" and Version 1
    bytes.extend_from_slice(&[0x00, 0x61, 0x73, 0x6D]);
    bytes.extend_from_slice(&[0x01, 0x00, 0x00, 0x00]);

    // 2. Type section (id 1): 1 type, (i32, i32) -> (i32)
    bytes.push(0x01); // Section ID 1
    let type_payload = vec![
        0x01, // 1 type
        0x60, // func
        0x02, 0x7F, 0x7F, // 2 params: i32, i32
        0x01, 0x7F, // 1 result: i32
    ];
    bytes.push(type_payload.len() as u8);
    bytes.extend_from_slice(&type_payload);

    // 3. Function section (id 3): 1 func pointing to type 0
    bytes.push(0x03);
    let func_payload = vec![0x01, 0x00];
    bytes.push(func_payload.len() as u8);
    bytes.extend_from_slice(&func_payload);

    // 4. Memory section (id 5): 1 memory with min 1, max 2
    bytes.push(0x05);
    let mem_payload = vec![0x01, 0x01, 0x01, 0x02];
    bytes.push(mem_payload.len() as u8);
    bytes.extend_from_slice(&mem_payload);

    // 5. Export section (id 7): export "add" as func 0
    bytes.push(0x07);
    let mut export_payload = vec![0x01]; // 1 export
    let name = "add";
    export_payload.push(name.len() as u8);
    export_payload.extend_from_slice(name.as_bytes());
    export_payload.push(0x00); // func export
    export_payload.push(0x00); // func index 0
    bytes.push(export_payload.len() as u8);
    bytes.extend_from_slice(&export_payload);

    // 6. Code section (id 10): func 0 body: local.get 0, local.get 1, i32.add, end
    bytes.push(0x0A);
    let code_body = vec![
        0x00, // 0 local declarations
        0x20, 0x00, // local.get 0
        0x20, 0x01, // local.get 1
        0x6A, // i32.add
        0x0B, // end
    ];
    let mut code_payload = vec![0x01]; // 1 func body
    code_payload.push(code_body.len() as u8);
    code_payload.extend_from_slice(&code_body);
    bytes.push(code_payload.len() as u8);
    bytes.extend_from_slice(&code_payload);

    bytes
}

fn bytes_to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{:02x}", b)).collect()
}

#[test]
fn test_wasm_binary_parser_magic_and_version_validation() {
    // Valid magic and version
    let valid_bytes = create_test_wasm_add_module();
    let module = WasmModule::compile(&valid_bytes).expect("Valid Wasm module should parse");
    assert_eq!(module.types.len(), 1);
    assert_eq!(module.exports.len(), 1);
    assert_eq!(module.exports[0].name, "add");

    // Invalid magic
    let bad_magic = vec![0xDE, 0xAD, 0xBE, 0xEF, 0x01, 0x00, 0x00, 0x00];
    assert_eq!(
        WasmModule::compile(&bad_magic),
        Err(WasmError::InvalidMagic)
    );

    // Invalid version
    let bad_version = vec![0x00, 0x61, 0x73, 0x6D, 0x02, 0x00, 0x00, 0x00];
    assert_eq!(
        WasmModule::compile(&bad_version),
        Err(WasmError::InvalidVersion(2))
    );
}

#[test]
fn test_wasm_linear_memory_page_allocation_and_bounds_checking() {
    let limits = WasmLimits {
        min: 1,
        max: Some(3),
    };
    let mut memory = WasmMemory::new(limits, Some(4)).expect("Memory creation succeeds");
    assert_eq!(memory.size_pages(), 1);
    assert_eq!(memory.buffer().len(), 65536);

    // Safe read and write within page 1
    let write_bytes = [10, 20, 30, 40];
    memory
        .write(100, &write_bytes)
        .expect("Write within bounds");
    let read_back = memory.read(100, 4).expect("Read within bounds");
    assert_eq!(read_back, &write_bytes);

    // Out of bounds write
    let err = memory.write(65535, &[1, 2]);
    assert!(matches!(
        err,
        Err(WasmError::OutOfBoundsMemoryAccess { .. })
    ));

    // Grow within quota limit
    let prev = memory.grow(1).expect("Grow 1 page");
    assert_eq!(prev, 1);
    assert_eq!(memory.size_pages(), 2);
    assert_eq!(memory.buffer().len(), 131072);

    // Grow exceeding max quota (max is 3, currently 2, requesting 2 more = 4 > 3)
    let failed_grow = memory.grow(2).expect("Grow returns failure indicator");
    assert_eq!(failed_grow, u32::MAX);
    assert_eq!(memory.size_pages(), 2);
}

#[test]
fn test_wasm_module_compilation_and_execution() {
    let bytes = create_test_wasm_add_module();
    let module = WasmModule::compile(&bytes).expect("Compile Wasm");
    let instance = WasmInstance::instantiate(module, None).expect("Instantiate Wasm");

    // Invoke exported "add(17, 25)" -> 42
    let args = [WasmValue::I32(17), WasmValue::I32(25)];
    let res = instance
        .call_export("add", &args)
        .expect("Execute export add");
    assert_eq!(res, vec![WasmValue::I32(42)]);

    // Unknown export returns error
    let unknown_res = instance.call_export("multiply", &args);
    assert!(matches!(unknown_res, Err(WasmError::UnknownExport(_))));
}

#[test]
fn test_wasm_js_api_integration() {
    let mut runtime = BoaRuntimeAdapter::new();
    let tree = Rc::new(RefCell::new(DocumentTree::new()));
    let event_loop = Rc::new(RefCell::new(EventLoop::new()));
    let timers = Rc::new(RefCell::new(TimerManager::new()));
    let bridge = DomBridge::new(tree, event_loop, timers);
    bridge
        .install(&mut runtime)
        .expect("Bridge installs cleanly");

    let hex_bytes = bytes_to_hex(&create_test_wasm_add_module());
    let script = format!(
        r#"
        let modId = __tulpar_wasm_compile("{}", true);
        let instId = __tulpar_wasm_instantiate(modId);
        let sum = __tulpar_wasm_call(instId, "add", 19, 23);
        sum;
    "#,
        hex_bytes
    );

    let res = runtime.execute_script(&script).expect("Execute Wasm in JS");
    assert_eq!(res.as_number(), Some(42.0));

    // Test CSP blocking when allow_eval = false
    let csp_script = format!(
        r#"
        try {{
            __tulpar_wasm_compile("{}", false);
            "allowed";
        }} catch (e) {{
            String(e);
        }}
    "#,
        hex_bytes
    );
    let csp_res = runtime
        .execute_script(&csp_script)
        .expect("Execute CSP test");
    assert!(
        csp_res.as_string().unwrap().contains("SecurityError")
            || csp_res
                .as_string()
                .unwrap()
                .contains("Content-Security-Policy")
    );
}

#[test]
fn test_url_and_url_search_params_conformance() {
    // Full URL parsing
    let url = DomUrl::parse(
        "https://tulpar.engine:8080/browse/doc?topic=wasm&lang=tr#overview",
        None,
    )
    .expect("URL parse");
    assert_eq!(url.protocol, "https:");
    assert_eq!(url.hostname, "tulpar.engine");
    assert_eq!(url.port, "8080");
    assert_eq!(url.origin(), "https://tulpar.engine:8080");
    assert_eq!(url.pathname, "/browse/doc");
    assert_eq!(url.hash, "#overview");

    // URLSearchParams operations
    let mut params = UrlSearchParams::from_query_string("topic=wasm&lang=tr");
    assert_eq!(params.get("topic"), Some("wasm"));
    assert_eq!(params.get("lang"), Some("tr"));
    assert!(params.has("topic"));
    assert!(!params.has("author"));

    params.append("topic", "security");
    assert_eq!(
        params.get_all("topic"),
        vec!["wasm".to_string(), "security".to_string()]
    );

    params.set("lang", "en");
    assert_eq!(params.get("lang"), Some("en"));

    params.delete("topic");
    assert!(!params.has("topic"));
    assert_eq!(params.to_query_string(), "lang=en");
}

#[test]
fn test_history_api_push_replace_and_traversal() {
    let mut history = DomHistory::new("https://tulpar.dev/home");
    assert_eq!(history.length(), 1);
    assert_eq!(
        history.current_entry().map(|e| e.url.as_str()),
        Some("https://tulpar.dev/home")
    );

    history.push_state(
        Some("{\"page\":1}".to_string()),
        "Page 1",
        "https://tulpar.dev/page1",
    );
    history.push_state(
        Some("{\"page\":2}".to_string()),
        "Page 2",
        "https://tulpar.dev/page2",
    );
    assert_eq!(history.length(), 3);
    assert_eq!(
        history.current_entry().map(|e| e.url.as_str()),
        Some("https://tulpar.dev/page2")
    );

    // Back to page 1
    assert!(history.back());
    assert_eq!(
        history.current_entry().map(|e| e.url.as_str()),
        Some("https://tulpar.dev/page1")
    );

    // Replace state on page 1
    history.replace_state(
        Some("{\"page\":\"1-revised\"}".to_string()),
        "Revised Page 1",
        "https://tulpar.dev/page1-revised",
    );
    assert_eq!(
        history.current_entry().map(|e| e.url.as_str()),
        Some("https://tulpar.dev/page1-revised")
    );

    // Forward to page 2
    assert!(history.forward());
    assert_eq!(
        history.current_entry().map(|e| e.url.as_str()),
        Some("https://tulpar.dev/page2")
    );
}

#[test]
fn test_websocket_framing_and_masking() {
    let mask_key = [0x12, 0x34, 0x56, 0x78];
    let original_text = "Hello, Tulpar WebSocket!";
    let frame = WebSocketFrame::text(original_text, Some(mask_key));
    let wire_bytes = frame.to_bytes();

    // Verify wire bytes has mask bit set
    assert!((wire_bytes[1] & 0x80) != 0);

    // Parse back and verify XOR unmasking gives back original payload
    let (parsed_frame, consumed) =
        WebSocketFrame::parse(&wire_bytes).expect("WebSocket parse frame");
    assert_eq!(consumed, wire_bytes.len());
    assert_eq!(parsed_frame.opcode, WebSocketOpcode::Text);
    assert_eq!(
        String::from_utf8(parsed_frame.payload).unwrap(),
        original_text
    );
}

#[test]
fn test_websocket_client_lifecycle_and_state_machine() {
    let mut ws = WebSocketClient::new("wss://echo.tulpar.dev/ws").expect("Valid WS URL");
    assert_eq!(ws.ready_state, WebSocketReadyState::Connecting);

    // Transition to Open
    ws.on_open();
    assert_eq!(ws.ready_state, WebSocketReadyState::Open);

    // Send message
    ws.send_text("Ping from client").expect("Send text");
    assert_eq!(ws.outgoing_frames.len(), 1);
    assert_eq!(ws.outgoing_frames[0].opcode, WebSocketOpcode::Text);

    // Receive message from server
    let incoming_frame = WebSocketFrame::text("Pong from server", None);
    ws.handle_incoming_frame(incoming_frame)
        .expect("Handle incoming");
    assert_eq!(ws.received_messages, vec!["Pong from server"]);

    // Server sends ping -> client must auto-reply with pong
    let ping_frame = WebSocketFrame::ping(b"heartbeat", None);
    ws.handle_incoming_frame(ping_frame).expect("Handle ping");
    assert_eq!(
        ws.outgoing_frames.last().unwrap().opcode,
        WebSocketOpcode::Pong
    );

    // Close handshake
    ws.close(1000, "Normal closure");
    assert_eq!(ws.ready_state, WebSocketReadyState::Closed);
}

#[test]
fn test_streams_readable_writable_pipe_to() {
    let mut readable = ReadableStream::new();
    let mut writable = WritableStream::new();

    readable
        .enqueue(StreamChunk::Text("Chunk 1".to_string()))
        .expect("Enqueue");
    readable
        .enqueue(StreamChunk::Text("Chunk 2".to_string()))
        .expect("Enqueue");
    readable.close();

    let chunks_transferred = readable.pipe_to(&mut writable).expect("Pipe streams");
    assert_eq!(chunks_transferred, 2);
    assert_eq!(
        writable.written_chunks(),
        &[
            StreamChunk::Text("Chunk 1".to_string()),
            StreamChunk::Text("Chunk 2".to_string()),
        ]
    );
}

#[test]
fn test_observers_mutation_resize_intersection() {
    // 1. MutationObserver
    let mut observer = MutationObserver::new();
    let target_node = NodeId::new(101);
    observer.observe(
        target_node,
        MutationObserverInit {
            child_list: true,
            attributes: true,
            ..Default::default()
        },
    );

    observer.notify_mutation(MutationRecord {
        record_type: "childList".to_string(),
        target: target_node,
        added_nodes: vec![NodeId::new(102)],
        removed_nodes: vec![],
        attribute_name: None,
        old_value: None,
    });

    let records = observer.take_records();
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].target, target_node);
    assert_eq!(records[0].added_nodes, vec![NodeId::new(102)]);

    // 2. ResizeObserver
    let mut resize_obs = ResizeObserver::new();
    resize_obs.observe(target_node);
    resize_obs.notify_resize(
        target_node,
        DomRectReadOnly {
            x: 0.0,
            y: 0.0,
            width: 800.0,
            height: 600.0,
        },
    );
    let resize_entries = resize_obs.take_entries();
    assert_eq!(resize_entries.len(), 1);
    assert_eq!(resize_entries[0].content_rect.width, 800.0);

    // 3. IntersectionObserver
    let mut inter_obs = IntersectionObserver::new(vec![0.0, 0.5, 1.0]);
    inter_obs.observe(target_node);

    let target_box = DomRectReadOnly {
        x: 50.0,
        y: 50.0,
        width: 100.0,
        height: 100.0,
    };
    let viewport = DomRectReadOnly {
        x: 0.0,
        y: 0.0,
        width: 100.0,
        height: 100.0,
    };
    inter_obs.compute_intersection(target_node, target_box, viewport);

    let inter_entries = inter_obs.take_records();
    assert_eq!(inter_entries.len(), 1);
    assert!(inter_entries[0].is_intersecting);
    assert_eq!(inter_entries[0].intersection_ratio, 0.25); // (50x50) / (100x100) = 0.25
}

#[test]
fn test_workers_and_messaging_channels() {
    // 1. AbortController / AbortSignal
    let mut controller = AbortController::new();
    assert!(!controller.signal.aborted);
    assert!(controller.signal.throw_if_aborted().is_ok());

    controller.abort(Some("User requested cancel"));
    assert!(controller.signal.aborted);
    assert!(controller.signal.throw_if_aborted().is_err());

    // 2. MessageChannel
    let mut channel = MessageChannel::new();
    channel
        .port1
        .post_message("Hello from Port 1")
        .expect("Post port 1");
    channel.transfer_port1_to_port2();
    let msgs = channel.port2.take_messages();
    assert_eq!(msgs, vec!["Hello from Port 1"]);

    // 3. BroadcastHub
    let mut hub = BroadcastHub::new();
    let listener_a = hub.register_listener("chat");
    let listener_b = hub.register_listener("chat");

    hub.post_message("chat", listener_a, "Broadcast message from A");
    let received_b = hub.poll_messages("chat", listener_b);
    assert_eq!(received_b, vec!["Broadcast message from A"]);

    // 4. Performance Timeline
    let mut perf = PerformanceTimeline::new();
    let _mark1 = perf.mark("init");
    let _mark2 = perf.mark("render");
    let duration = perf
        .measure("init_to_render", Some("init"), Some("render"))
        .expect("Measure");
    assert!(duration >= 0.0);
    assert_eq!(perf.get_marks().len(), 2);
}

#[test]
fn test_web_components_shadow_dom_and_slot_distribution() {
    let host_id = NodeId::new(1);
    let shadow_root_id = NodeId::new(2);
    let mut shadow = ShadowRoot::new(host_id, ShadowRootMode::Open, shadow_root_id);
    let shadow_child = NodeId::new(3);
    shadow.append_child(shadow_child);
    assert_eq!(shadow.inner_nodes, vec![shadow_child]);

    // Slot distribution
    let light_children = vec![
        (NodeId::new(10), Some("header".to_string())),
        (NodeId::new(11), None), // default slot
        (NodeId::new(12), Some("footer".to_string())),
    ];
    let slots = vec![
        (NodeId::new(20), Some("header".to_string())),
        (NodeId::new(21), None), // default slot
    ];

    let distribution = distribute_nodes_to_slots(&light_children, &slots);
    assert_eq!(
        distribution.get(&NodeId::new(20)),
        Some(&vec![NodeId::new(10)])
    );
    // Both 11 (unnamed) and 12 (unmatched "footer") fall back to default slot 21
    assert_eq!(
        distribution.get(&NodeId::new(21)),
        Some(&vec![NodeId::new(11), NodeId::new(12)])
    );

    // CustomElementRegistry
    let mut registry = CustomElementRegistry::new();
    // Valid custom element name with hyphen
    assert!(registry
        .define("tulpar-card", 42, vec!["title".to_string()])
        .is_ok());
    assert!(registry.contains("tulpar-card"));

    // Invalid custom element name without hyphen must fail
    assert!(registry.define("invalidcard", 43, vec![]).is_err());
}
