# Software Bill of Materials (SBOM) — Tulpar Engine v0.1.0

- **Package Name:** Tulpar Web Browser Engine
- **Version:** v0.1.0
- **Supplier:** The Tulpar Engine Project
- **SPDX Version:** SPDX-2.3 compliant inventory
- **Primary License:** Apache-2.0

---

## 1. Internal Workspace Modules (100% Safe Rust)

| Component | Version | Path | License | Description |
| :--- | :--- | :--- | :--- | :--- |
| `tulpar-core` | v0.1.0 | `crates/tulpar-core` | Apache-2.0 | Core types, Geometry (Point, Size, Rect), Id types |
| `tulpar-dom` | v0.1.0 | `crates/tulpar-dom` | Apache-2.0 | Generational arena DOM tree, Node hierarchy, attributes |
| `tulpar-html` | v0.1.0 | `crates/tulpar-html` | Apache-2.0 | WHATWG compliant HTML5 tokenizer & tree builder |
| `tulpar-css` | v0.1.0 | `crates/tulpar-css` | Apache-2.0 | CSS3 tokenizer, parser, selector AST & specificity |
| `tulpar-style` | v0.1.0 | `crates/tulpar-style` | Apache-2.0 | Cascade resolver, inheritance, precompiled rule engine |
| `tulpar-layout` | v0.1.0 | `crates/tulpar-layout` | Apache-2.0 | Box model, BFC/IFC formatting, text shaping & fragment tree |
| `tulpar-paint` | v0.1.0 | `crates/tulpar-paint` | Apache-2.0 | Display list builder, software 2D rasterizer, PPM visual diff |
| `tulpar-net` | v0.1.0 | `crates/tulpar-net` | Apache-2.0 | URL parser, HTTP/1.1 client, TLS, Cookie jar & CORS engine |
| `tulpar-storage` | v0.1.0 | `crates/tulpar-storage` | Apache-2.0 | SQLite-backed origin-isolated & double-keyed storage engine |
| `tulpar-js` | v0.1.0 | `crates/tulpar-js` | Apache-2.0 | HTML event loop, microtask checkpoint, WebIDL DOM bridge |
| `tulpar-process` | v0.1.0 | `crates/tulpar-process` | Apache-2.0 | Multi-process supervisor, bounded IPC, site isolation |
| `tulpar-security` | v0.1.0 | `crates/tulpar-security` | Apache-2.0 | CSP level 3, PSL, permission lifecycle, secret redaction |
| `tulpar-devtools` | v0.1.0 | `crates/tulpar-devtools` | Apache-2.0 | Chrome DevTools Protocol (CDP 1.3) & Tab/UI Shell |
| `tulpar-browser` | v0.1.0 | `crates/tulpar-browser` | Apache-2.0 | Unified browser binary, CLI runner & benchmark suite |

---

## 2. Third-Party Dependencies (Audited & Verified via cargo-deny)

All dependencies have been verified via `cargo-deny v0.22.1` with **0 license violations, 0 unapproved bans, and 0 unmanaged advisories**.

### 2.1 Major Runtime Dependencies
| Package | Version | License | Primary Usage |
| :--- | :--- | :--- | :--- |
| `boa_engine` | v0.22.0 | Apache-2.0 OR MIT | ECMAScript runtime execution |
| `boa_parser` | v0.22.0 | Apache-2.0 OR MIT | JavaScript AST parsing |
| `boa_gc` | v0.22.0 | Apache-2.0 OR MIT | Garbage collector for JS objects |
| `rustls` | v0.23.46 | Apache-2.0 OR ISC OR MIT | Modern TLS 1.2/1.3 client implementation |
| `ring` | v0.17.14 | OpenSSL AND ISC AND MIT | Cryptographic primitives for TLS |
| `webpki-roots` | v1.0.12 / v0.26.11 | CDLA-Permissive-2.0 / MPL-2.0 | Mozilla Root CA Certificate store |
| `rusqlite` / `libsqlite3-sys`| v0.32.1 / v0.30.1 | MIT / SQLite Blessing | Embedded transactional relational storage |
| `serde` / `serde_json` | v1.0.229 / v1.0.154 | Apache-2.0 OR MIT | Serialization & CDP JSON-RPC parsing |
| `dashmap` | v6.2.1 | MIT | High-performance concurrent hashmap |
| `async-channel` | v2.5.0 | Apache-2.0 OR MIT | Asynchronous bounded channels for IPC |
| `crossbeam-utils` | v0.8.23 | Apache-2.0 OR MIT | Concurrency primitives |
| `ahash` | v0.8.14 | Apache-2.0 OR MIT | Fast keyed hash function |
| `icu_*` (Unicode) | v2.3.0 / v2.4.0 | Unicode-3.0 | Internationalization & Unicode normalization |

---

## 3. Vulnerability & Advisory Management
- Audit tool: `cargo-deny v0.22.1` (advisory DB synchronized via RustSec).
- **Active Advisory Waivers:**
  - `RUSTSEC-2026-0459` on `libsqlite3-sys`: Evaluated and documented. Tulpar storage instances operate within private origin-isolated storage directories with strict permission checks and WAL integrity safeguards.
