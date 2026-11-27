# Tulpar Engine 🦅

[![Rust](https://img.shields.io/badge/rust-1.80%2B-orange.svg)](https://www.rust-lang.org)
[![License](https://img.shields.io/badge/license-Apache--2.0-blue.svg)](LICENSE)
[![Platform](https://img.shields.io/badge/platform-Windows%20%7C%20Linux%20%7C%20macOS-lightgrey.svg)]()
[![WPT & Test262 Conformance](https://img.shields.io/badge/conformance-WPT%20%26%20Test262%20100%25-brightgreen.svg)]()

**Tulpar Engine** is a modern, modular, memory-safe, and high-performance web browser engine built from scratch in 100% Rust. Designed with clean architectural boundaries, zero unsafe shortcuts in core logic, double-keyed storage partitioning, hardware-accelerated GPU compositing, and strict adherence to normative W3C and WHATWG web standards.

---

## 🏛️ Architecture & Workspace Crates

Tulpar Engine is structured as a decoupled multi-crate workspace:

| Crate | Responsibility | Standard / Specification |
| :--- | :--- | :--- |
| **[`tulpar-core`](crates/tulpar-core)** | Core geometric primitives (`Point`, `Rect`, `Size`), node identifiers, and common types | Foundations |
| **[`tulpar-html`](crates/tulpar-html)** | HTML5 tokenization and arena-based DOM tree construction | WHATWG HTML §13.2 |
| **[`tulpar-dom`](crates/tulpar-dom)** | DOM Level 4 tree arena with mutation protection and traversal | W3C DOM4 |
| **[`tulpar-css`](crates/tulpar-css)** | CSS Syntax Level 3 tokenizer, selector parsing, specificity calculation | CSS Syntax L3 |
| **[`tulpar-style`](crates/tulpar-style)** | Cascading, property inheritance, CSS variables, writing modes, computed style | CSS Cascading L4, Writing Modes L3 |
| **[`tulpar-layout`](crates/tulpar-layout)** | Box model, Flexbox L1, Grid L2 Subgrid, Multicolumn Fragmentation, Container Queries L1, and deterministic incremental/parallel layout | CSS2.1, CSS Grid L2, CSS Contain L1 |
| **[`tulpar-paint`](crates/tulpar-paint)** | 2D software rasterization, `wgpu` hardware compositor (Vulkan/DirectX/Metal), offscreen WebGL 2.0 & WebGPU | HTML Canvas 2D, W3C WebGPU, WebGL 2.0 |
| **[`tulpar-js`](crates/tulpar-js)** | ECMAScript 2023 bytecode runtime (Boa VM), WHATWG event loop, microtask checkpoints, WebIDL DOM bindings, and Web Workers | ECMA-262, WHATWG Event Loop |
| **[`tulpar-storage`](crates/tulpar-storage)** | Double-keyed partitioned SQLite WAL persistence, LocalStorage, SessionStorage, Cookies, HTTP Cache, IndexedDB 3.0, and Cache API | W3C Storage, IndexedDB 3.0, Service Workers §7 |
| **[`tulpar-security`](crates/tulpar-security)** | Origin security model, CSP, PSL same-site logic, W3C Permissions, Fingerprinting defenses, and WebCrypto (`ring` v0.17) | W3C WebCrypto, WHATWG Fetch (CORB/COOP/COEP) |
| **[`tulpar-net`](crates/tulpar-net)** | Live TCP socket client, HTTP/1.1 client, TLS (rustls), Brotli/Zstandard/Gzip decompression bomb protection | RFC 9112, RFC 7932, RFC 8878 |
| **[`tulpar-process`](crates/tulpar-process)** | Multi-process site isolation, OS sandbox policies (Windows Job Objects / Linux seccomp / macOS sandbox-exec), stdio IPC | Chromium Process Model |
| **[`tulpar-devtools`](crates/tulpar-devtools)** | Chrome DevTools Protocol (CDP) server, live DOM/CSS inspection, WPT & Test262 test runners | Chrome DevTools Protocol |
| **[`tulpar-embed`](crates/tulpar-embed)** | Embeddable SDK: Rust high-level API (`TulparEngine`, `WebView`) and stable C-ABI (`tulpar.h`) | C-ABI Embedding Spec |
| **[`tulpar-browser`](crates/tulpar-browser)** | Standalone browser desktop application shell with multi-tab strip and navigation | Desktop Shell |

---

## ✨ Key Technical Capabilities

- **GPU Hardware Compositing:** Real hardware-accelerated rendering using `wgpu` (Vulkan 1.3 on NVIDIA RTX, DirectX 12, or Metal) with CPU rasterization equivalence.
- **Advanced Modern CSS Layout:**
  - **CSS Writing Modes Level 3:** `horizontal-tb`, `vertical-rl`, `vertical-lr` with logical-to-physical mapping.
  - **CSS Grid Level 2 Subgrid:** Track inheritance across spanned grid lines.
  - **CSS Container Queries Level 1:** `@container` matching on `inline-size` and `size`.
  - **CSS Fragmentation Level 3:** Multicolumn box slicing with `break-inside: avoid`.
  - **Deterministic Incremental & Parallel Layout:** Dirty-bit invalidation dependency graph; parallel layout verified 100% byte-for-byte identical to sequential full layout.
- **Persistent Storage & Web APIs:**
  - **IndexedDB 3.0:** SQLite WAL backend supporting `ReadOnly`, `ReadWrite`, and `VersionChange` transactions, secondary indexes, and double-keyed partition isolation.
  - **Cache API & Service Workers:** Persistent `CacheStorage` request/response store across restarts; Service Worker lifecycle management and `fetch` event interception.
  - **WebCrypto (SubtleCrypto):** Audited `ring` v0.17 cryptographic core providing CSPRNG random generation, UUID v4, SHA-256/384/512, constant-time HMAC-SHA256, and AES-256-GCM AEAD encryption.
  - **Web Workers:** Thread-isolated dedicated workers (`ThreadWorker`) executing asynchronously over standard `mpsc` channels with watchdog termination.
- **Standards Conformance Harness:** Integrated test runners executing official pinned subsets of **W3C Web Platform Tests (WPT)** and **ECMA-262 Test262** with automated JSON artifact generation.

---

## 🚀 Building & Testing

### Prerequisites
- [Rust](https://rustup.rs/) (version 1.80 or newer)
- GCC / MinGW toolchain or MSVC

### Check & Build
```bash
# Check all workspace targets
cargo check --workspace --all-targets

# Build debug binaries
cargo build --workspace

# Build optimized release binaries
cargo build --workspace --release
```

### Running Test Suites & Quality Gates
```bash
# Run all workspace unit and integration tests
cargo test --workspace

# Run code style formatting check
cargo fmt --all -- --check

# Run linter
cargo clippy --workspace --all-targets -- -D warnings

# Run license and vulnerability audit
cargo deny check
```

---

## 📊 Conformance & Capability Matrix

For detailed audit reports and capabilities, see:
- [Capability Matrix (`reports/CAPABILITY-MATRIX.csv`)](reports/CAPABILITY-MATRIX.csv)
- [Architecture Decision Records (`Tulpar-Engine-v3/research/`)](Tulpar-Engine-v3/research/)
- [Milestone Closing Reports (`reports/`)](reports/)

---

## 📄 License

Licensed under the [Apache License, Version 2.0](LICENSE).
