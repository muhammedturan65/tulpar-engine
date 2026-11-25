# TULPAR ENGINE — CAPABILITY MATRIX (POST-M013 BASELINE)

**Date:** 2026-11-26  
**Auditor:** Chief Architect (Antigravity)  
**Baseline Commit:** `d3a5333`  

---

## 1. Subsystem Capability Inventory

| Area | Feature / Capability | Classification | Evidence & File Location | Notes |
| :--- | :--- | :--- | :--- | :--- |
| **HTML** | WHATWG HTML5 Tokenizer | `Implemented & verified` | `crates/tulpar-html/src/tokenizer.rs` | Passes `wpt_conformance.rs` |
| **HTML** | Tree Construction & Insertion Modes | `Implemented & verified` | `crates/tulpar-html/src/tree_builder.rs` | Foster parenting, auto-closing |
| **DOM** | Generational Arena Tree | `Implemented & verified` | `crates/tulpar-dom/src/arena.rs` | Cycle prevention, leaf node checks |
| **DOM** | Mutation Observers & Events | `Partial` | `crates/tulpar-js/src/dom_bindings.rs` | Event listeners active; Observers planned |
| **CSS** | CSS Syntax Level 3 Tokenizer | `Implemented & verified` | `crates/tulpar-css/src/tokenizer.rs` | Unquoted URL parsing, tokens |
| **CSS** | Selectors Level 4 & Specificity | `Implemented & verified` | `crates/tulpar-css/src/parser.rs` | Complex selector specificity |
| **CSS** | Cascade Level 4 & Inheritance | `Implemented & verified` | `crates/tulpar-style/src/cascade.rs` | `!important`, origin order |
| **CSS** | Precompiled Rule Engine | `Implemented & verified` | `crates/tulpar-style/src/resolver.rs` | Optimized $O(R)$ rule matching |
| **CSS** | CSS Variables (`var(--name)`) | `Implemented & verified` | `crates/tulpar-style/src/resolver.rs` | Circular reference detection |
| **CSS** | Flexbox (`display: flex`) | `Unimplemented` | Planned in M015 | Deferred to M015 |
| **CSS** | Grid (`display: grid`) | `Unimplemented` | Planned in M015 | Deferred to M015 |
| **Layout** | Block Formatting Context (BFC) | `Implemented & verified` | `crates/tulpar-layout/src/engine.rs` | Margin collapse, box model |
| **Layout** | Inline Formatting Context (IFC) | `Implemented & verified` | `crates/tulpar-layout/src/context.rs` | Line box wrapping |
| **Layout** | Fragment Tree | `Implemented & verified` | `crates/tulpar-layout/src/fragment.rs` | Geometry bounding boxes |
| **Graphics** | 2D Software Rasterizer | `Implemented & verified` | `crates/tulpar-paint/src/rasterizer.rs` | Fast-path row copy, 480KB buffer |
| **Graphics** | Retained Display List | `Implemented & verified` | `crates/tulpar-paint/src/display_list.rs` | CSS 2.1 Stacking contexts |
| **Graphics** | HTML5 Canvas 2D API | `Implemented & verified` | `crates/tulpar-paint/src/canvas.rs` | Paths, affine transforms, fill/stroke |
| **Graphics** | Safe SVG Subset | `Implemented & verified` | `crates/tulpar-paint/src/svg.rs` | Script & external resource blocking |
| **Graphics** | BMP / PPM Image Decoders | `Implemented & verified` | `crates/tulpar-paint/src/image.rs` | Decompression bomb protection |
| **Graphics** | Hardware GPU (`wgpu`) Compositor | `Partial` | `crates/tulpar-paint/src/gpu.rs` | Abstraction active; live surface in M014 |
| **JavaScript**| Boa ECMAScript Adapter | `Implemented & verified` | `crates/tulpar-js/src/boa_adapter.rs` | ADR-0002 compliance |
| **JavaScript**| HTML Living Standard Event Loop | `Implemented & verified` | `crates/tulpar-js/src/event_loop.rs` | Macro-task, micro-task checkpoints |
| **JavaScript**| Timers (`setTimeout`/`clearTimeout`)| `Implemented & verified` | `crates/tulpar-js/src/timers.rs` | Millisecond tick integration |
| **JavaScript**| WebIDL DOM Bridge | `Implemented & verified` | `crates/tulpar-js/src/dom_bindings.rs` | `document.title`, `getElementById` |
| **JavaScript**| WebAssembly (Wasm) | `Unimplemented` | Planned in M019 | Deferred to M019 |
| **Network** | WHATWG URL Standard | `Implemented & verified` | `crates/tulpar-net/src/url.rs` | Scheme, host, port, path parsing |
| **Network** | HTTP/1.1 Client Pipeline | `Implemented & verified` | `crates/tulpar-net/src/client.rs` | Connection reuse, chunked encoding |
| **Network** | Modern TLS 1.2 / 1.3 (`rustls`) | `Implemented & verified` | `crates/tulpar-net/src/tls.rs` | Webpki root CA validation |
| **Network** | Cookie Jar (RFC 6265bis) | `Implemented & verified` | `crates/tulpar-net/src/cookie.rs` | Secure, HttpOnly, SameSite |
| **Network** | CORS Engine | `Implemented & verified` | `crates/tulpar-net/src/cors.rs` | Preflight, allowed headers |
| **Network** | HTTP/2 & HTTP/3 (QUIC) | `Unimplemented` | Planned in M017 | Deferred to M017 |
| **Storage** | Double-Keyed Storage Engine | `Implemented & verified` | `crates/tulpar-storage/src/engine.rs` | SQLite backing, origin isolation |
| **Storage** | Quota Management (5 MB Cap) | `Implemented & verified` | `crates/tulpar-storage/src/quota.rs` | Origin exhaustion defense |
| **Storage** | LRU HTTP Cache | `Implemented & verified` | `crates/tulpar-storage/src/engine.rs` | In-memory cache with eviction |
| **Process** | Browser Process Coordinator | `Implemented & verified` | `crates/tulpar-process/src/coordinator.rs` | PID 1 authority |
| **Process** | Bounded IPC Channels | `Implemented & verified` | `crates/tulpar-process/src/channel.rs` | Async FIFO queue with backpressure |
| **Process** | Site Isolation Pool | `Implemented & verified` | `crates/tulpar-process/src/site_isolation.rs`| Schemeful site separation |
| **Process** | Crash Supervisor & Tab Recovery | `Implemented & verified` | `crates/tulpar-process/src/crash.rs` | Sanitized crash reports |
| **Security** | Public Suffix List (PSL) | `Implemented & verified` | `crates/tulpar-security/src/psl.rs` | ICANN & private suffix matching |
| **Security** | Content Security Policy (CSP L3)| `Implemented & verified` | `crates/tulpar-security/src/csp.rs` | Source expressions, fallback |
| **Security** | W3C Permissions Lifecycle | `Implemented & verified` | `crates/tulpar-security/src/permission.rs` | Prompt / Grant / Deny states |
| **Security** | Sensitive Data Redactor | `Implemented & verified` | `crates/tulpar-security/src/redaction.rs` | Strips Bearer, Basic, passwords |
| **Security** | Native OS Kernel Sandboxing | `Unimplemented` | Planned in M018 | AppContainer/seccomp planned |
| **DevTools** | CDP 1.3 JSON-RPC Transport | `Implemented & verified` | `crates/tulpar-devtools/src/cdp/dispatcher.rs`| Method routing, error `-32601` |
| **DevTools** | CDP 9 Domains | `Implemented & verified` | `crates/tulpar-devtools/src/cdp/` | Page, DOM, CSS, Runtime, Target... |
| **DevTools** | WebSocket Live Server | `Unimplemented` | Planned in M021 | In-memory protocol active |
| **UI Shell** | TabStrip & WindowManager | `Implemented & verified` | `crates/tulpar-devtools/src/shell/` | Back/forward stack, tab strip |
| **UI Shell** | Live OS Windowing (`winit`) | `Unimplemented` | Planned in M014 | Headless shell active |
