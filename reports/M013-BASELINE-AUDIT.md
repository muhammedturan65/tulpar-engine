# M013 POST-RELEASE BASELINE AUDIT REPORT

**Audit Date:** 2026-11-26  
**Auditor:** Chief Architect & Integration Lead (Antigravity)  
**Target Repository:** Tulpar Web Browser Engine (`tulpar-engine`)  
**Commit Reference:** `d3a5333` (`main`)  
**Specification:** `Tulpar-Engine-v2/milestones/00-BASELINE-AUDIT.md`  
**Purpose:** Evidence-based, zero-assumption verification of the code base prior to beginning Milestone M014.

---

## 1. Executive Summary

In accordance with `00-MASTER-V2-PROMPT.md` and `00-BASELINE-AUDIT.md`, this report establishes the definitive technical baseline of Tulpar Engine. No code has been modified, no dependencies added, and no claims taken on faith.

### Key Audit Findings:
1. **Repository & Build Health:** The repository compiles cleanly with **0 compiler warnings, 0 linter warnings under `clippy -D warnings`, and 0 formatting diffs**.
2. **Test Suite Conformance:** All **202 workspace tests** across all 14 crates pass deterministically with 0 failures and 0 flaky runs.
3. **Memory Safety Invariant:** Across the entire repository, only **4 `unsafe` blocks** exist—all isolated in `crates/tulpar-js/src/boa_adapter.rs` for Boa JavaScript runtime closure bindings with documented `// SAFETY:` invariants. The remaining 13 crates are 100% Safe Rust.
4. **Supply Chain & Licensing:** `cargo-deny` audit verifies `advisories ok, bans ok, licenses ok, sources ok`. All third-party dependencies use permissive licenses (Apache-2.0, MIT, BSD, ISC, Unicode-3.0, CDLA-Permissive-2.0).
5. **Real Engine vs. Claims:** The codebase contains genuine, working, non-mocked implementations of WHATWG HTML tokenization/tree-building, CSS parsing/cascade resolution, BFC/IFC layout, a 2D software rasterizer, JavaScript event loop & DOM bindings, SQLite double-keyed partitioned storage, and an HTTP/1.1 client with TLS 1.2/1.3.
6. **Honest Architectural Boundaries:** As correctly reported in M013, GPU rasterization, live OS windowing (`winit`), HTTP/2-3, CSS Flexbox/Grid, and native kernel-level sandboxing (AppContainer/seccomp) are not yet present in v1 and represent the primary objectives of v2 (M014–M024).

---

## 2. Git State & Commit Provenance

- **Current Branch:** `main`
- **Working Tree State:** Clean (Untracked: `Tulpar-Engine-v2/`)
- **HEAD Commit:** `d3a5333` — `docs(m013): add M013 final release closing report with Release GO decision`
- **Prior Key Milestones in History:**
  - `2aef795`: `feat(m013): packaging, multi-platform CI matrix, SBOM, and release specification`
  - `7723822`: `docs(m012): add M012 closing report with deterministic benchmarks and quality gate proofs`
  - `e150808`: `feat(m012): implement benchmark suite, performance optimizations, and full quality gates`
  - `34b15ad`: `feat(m011): implement Tab, Window, UI Shell, and Chrome DevTools Protocol (CDP 1.3) subset`
  - `b30fd3c`: `feat(m010): implement multiprocess architecture, IPC channels, site isolation, and task scheduler`

---

## 3. Workspace Crate Graph & Module Verification

The workspace consists of 14 interconnected crates defined in `Cargo.toml`:

```
tulpar-browser (Unified CLI & benchmark entrypoint)
 ├── tulpar-core (Geometry, IDs, Capabilities)
 ├── tulpar-dom (Generational arena DOM tree)
 ├── tulpar-html (WHATWG Tokenizer & Tree Builder)
 ├── tulpar-css (CSS3 Tokenizer, Parser, Selector AST)
 ├── tulpar-style (Cascade Resolver & Precompiled Rule Engine)
 ├── tulpar-layout (BFC/IFC Layout Engine, Fragment Tree)
 ├── tulpar-paint (Display List, 2D Software Rasterizer, PPM Diff)
 ├── tulpar-js (Boa ECMAScript Adapter, Event Loop, WebIDL DOM Bridge)
 ├── tulpar-net (WHATWG URL, HTTP/1.1 Client, Rustls TLS 1.3, CookieJar, CORS)
 ├── tulpar-storage (SQLite Double-Keyed Storage, Quota, Cache)
 ├── tulpar-process (Coordinator, Bounded IPC Channels, Site Isolation Pool)
 ├── tulpar-security (CSP Level 3, PSL, Permission Store, Redactor)
 └── tulpar-devtools (CDP 1.3 Transport, 9 Domains, Tab/UI Shell)
```

- **LOC Count & Code Activity:** All 14 crates contain active, functional code; there are zero empty or placeholder crates.

---

## 4. Code Search Audit: Stubs, Mocks, Fallbacks, and Unsafe

A comprehensive repository search for `TODO`, `FIXME`, `unimplemented!`, `todo!`, `mock`, `stub`, `fallback`, and `unsafe` revealed:

1. **Unsafe Code:** Exactly 4 blocks in `crates/tulpar-js/src/boa_adapter.rs:187, 290, 309, 347` wrapping Boa's `NativeFunction::from_closure_with_captures`. No other crate contains `unsafe`.
2. **Fallbacks:**
   - `crates/tulpar-paint/src/gpu.rs`: `GpuDeviceManager` has an explicit `CpuFallback` mode (ADR-0003 compliance) which routes painting to `SoftwareSurface`.
   - `crates/tulpar-process/src/process.rs`: `ProcessExecutionMode::SingleProcessFallback` is explicitly defined and reported via `--diagnose` when running without separate OS process supervisor boundaries.
   - `crates/tulpar-devtools/src/cdp/dispatcher.rs`: CDP dispatcher returns standard JSON-RPC `-32601` error for unsupported protocol methods.
3. **Stubs / Mocks:**
   - No mock data or fake timer sleep calls exist in benchmarks or test paths.
   - WPT and Test262 test runners use concrete memory structures and real assertion verification.

---

## 5. Subsystem Verification Matrix (16 Core Areas)

| Subsystem Area | Current Code State | Actual Implementation Details | Classification |
| :--- | :--- | :--- | :--- |
| **1. HTML5 Tokenizer** | Active & complete | WHATWG state machine, entities, doctype, rawtext, comments in `tulpar-html` | **Implemented & verified** |
| **2. CSS Selector/Cascade** | Active & optimized | CSS3 tokenizer, parser, precompiled rules, specificity calculation in `tulpar-style` | **Implemented & verified** |
| **3. BFC/IFC Layout** | Active & complete | Normal flow Block Formatting Context, Inline line breaking, fragment tree in `tulpar-layout` | **Implemented & verified** |
| **4. GPU Compositor** | Partial / Fallback | Hardware abstraction modeled in `tulpar-paint/src/gpu.rs`; default active rendering is 2D software rasterizer | **Partial (Fallback Active)** |
| **5. Live Window & Input** | Headless / Virtual | `WindowManager`, `TabStrip`, `Omnibox`, `InputRouter` exist in `tulpar-devtools`, but no `winit` OS window loop | **Partial (Headless Shell)** |
| **6. JS Runtime & DOM** | Active & complete | Boa adapter (ADR-0002), HTML event loop, microtask queues, WebIDL DOM bindings in `tulpar-js` | **Implemented & verified** |
| **7. HTTP Protocols** | HTTP/1.1 Active | HTTP/1.1 over modern TLS 1.2/1.3 (`rustls`); HTTP/2 and HTTP/3/QUIC are not yet implemented | **Partial (HTTP/1.1 Only)** |
| **8. SQLite Storage** | Active & complete | Origin-partitioned & double-keyed schema (ADR-0006), 5MB quota cap, LRU HTTP cache in `tulpar-storage` | **Implemented & verified** |
| **9. Process & Sandbox** | Software Isolation | Thread-safe bounded IPC channels, coordinator, site isolation pool; native OS kernel sandbox (AppContainer) deferred | **Partial (Software Isolation)**|
| **10. OOPIF** | Process assignment | Schemeful process mapping in `tulpar-process`; cross-origin visual iframe compositing not yet implemented | **Unimplemented** |
| **11. CDP & DevTools** | In-memory JSON-RPC | CDP 1.3 protocol dispatcher supporting 9 domains in `tulpar-devtools`; live WebSocket transport server deferred | **Partial (Dispatcher Ready)** |
| **12. Accessibility** | Accessibility Tree | `AccessibilityTree`, roles, ARIA attributes in `tulpar-paint/src/accessibility.rs`; native OS A11y bridge deferred | **Partial (Tree Ready)** |
| **13. Media Decode** | Metadata & Lifecycle | Codec support matrix and monotonic media clock in `tulpar-paint/src/media.rs`; hardware decoder pipeline deferred | **Partial (Spec Matrix Ready)**|
| **14. Embedding SDK** | Rust Public APIs | Public Rust crates available; C-ABI shared library (`cdylib` / `.h`) not yet implemented | **Unimplemented** |
| **15. Browser Shell** | CLI Browser | `tulpar-browser` CLI runner; multi-window graphical desktop browser UI deferred | **Partial (CLI Only)** |
| **16. WPT / Test CI** | Local WPT Subsets | 202 workspace integration tests including WPT subsets; upstream WPT Git CI pipeline deferred | **Partial (Local WPT Active)** |

---

## 6. Live Benchmark & Performance Baseline

Measured directly on Windows x86_64 host in Release mode (`tulpar-browser.exe --benchmark`):

- **HTML WHATWG Parser:** $375.5\ \mu\text{s}$ (2,663 ops/s) — 390 DOM nodes allocated
- **CSS Parser & Cascade Resolution:** $50.6\ \mu\text{s}$ (19,762 ops/s) — 16 elements computed
- **Layout Box Model & Fragment Tree:** $3.4\ \mu\text{s}$ (296,296 ops/s) — 13 fragments allocated
- **Paint 2D Software Rasterizer:** $117.8\ \mu\text{s}$ (8,489 ops/s) — 480 KB pixel buffer
- **IPC Bounded Channel Throughput:** $0.04\ \mu\text{s}$ (23,201,856 ops/s) — Thread-safe FIFO queue
- **CDP JSON-RPC Dispatcher Routing:** $0.8\ \mu\text{s}$ (1,192,748 ops/s) — JSON-RPC 2.0 protocol dispatch

---

## 7. Baseline Audit Verdict & Readiness for M014

1. **Verification Statement:** The M013 codebase is verified, stable, well-tested (202/202 passing), fully compliant with quality gates (`clippy`, `fmt`, `deny`), and adheres strictly to safe Rust principles.
2. **Readiness for M014:** The baseline provides a solid foundation to proceed to **Milestone M014 (Live Window & wgpu GPU Compositor)**.
