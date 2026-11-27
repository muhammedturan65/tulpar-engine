# Tulpar Engine Contribution Guide

Thank you for your interest in contributing to Tulpar Engine! Tulpar is an independent, standards-compliant web browser engine built entirely in safe Rust.

---

## 1. Governance and Module Ownership

Each subsystem in Tulpar Engine is stewarded by dedicated module owners:

| Subsystem | Crates | Module Owner | Primary Scope |
| :--- | :--- | :--- | :--- |
| **Core Architecture & DOM** | `tulpar-core`, `tulpar-dom`, `tulpar-html` | `@tulpar-core-team` | WHATWG HTML parser, Arena DOM, EventTarget |
| **CSS & Style Engine** | `tulpar-css`, `tulpar-style` | `@tulpar-style-team` | Tokenizer, Selector specificity, Cascade, CSS Variables |
| **Layout & Formatting** | `tulpar-layout` | `@tulpar-layout-team` | Block/Inline box model, Flexbox, CSS Grid track layout |
| **Graphics & Compositor** | `tulpar-paint` | `@tulpar-paint-team` | 2D software rasterizer, GPU compositor (`wgpu`), Display list |
| **JavaScript & WebAssembly**| `tulpar-js` | `@tulpar-js-team` | Boa ECMAScript engine, Wasm runtime, Streams, Web Workers |
| **Network & Protocol Stack**| `tulpar-net` | `@tulpar-net-team` | HTTP/1.1, HTTP/2, DNS-over-HTTPS, HSTS, partitioned cache |
| **Storage & State** | `tulpar-storage` | `@tulpar-storage-team` | SQLite WAL engine, Double-keyed CHIPS, WebStorage, Quota |
| **Multiprocess & Sandbox** | `tulpar-process` | `@tulpar-process-team` | Site Isolation, OOPIF, IPC channel, OS security sandbox |
| **Security & Privacy** | `tulpar-security` | `@tulpar-security-team`| CORB, Tracking protection, Fingerprinting defenses, Redaction |
| **Media & Synthesis** | `tulpar-media` | `@tulpar-media-team` | WebM demuxer, VP9/Opus, A/V clock sync, WebAudio graph |
| **Embeddable SDK & FFI** | `tulpar-embed` | `@tulpar-embed-team` | Rust high-level API, `tulpar.h` C-ABI, Offscreen rendering |
| **DevTools & Shell** | `tulpar-devtools`, `tulpar-browser` | `@tulpar-shell-team` | CDP protocol, UI shell, WPT harness, extensions, product |

---

## 2. Good First Issue Program

We welcome new contributors! Issues tagged with:
- `good-first-issue`: Well-defined scope, minimal cross-crate coupling, suitable for first-time Rust contributors.
- `help-wanted`: Complex bugs or feature extensions with established architectural guidance.
- `documentation`: SDK docs, examples, and tutorial improvements.

---

## 3. Engineering & Code Standards

All contributions must strictly adhere to the following non-negotiable principles:
1. **100% Safe Rust:** Unsafe code is strictly disallowed unless audited and explicitly justified with a formal `// SAFETY:` block.
2. **Deterministic Behavior:** Code paths must avoid race conditions, non-deterministic timers, or synthetic benchmark-only hacks.
3. **Quality Gates:** Every Pull Request must pass:
   - `cargo fmt --all -- --check`
   - `cargo clippy --workspace --all-targets -- -D warnings`
   - `cargo deny check`
   - `cargo test --workspace`
4. **Clean-Room Rule:** Never consult, inspect, or copy proprietary or incompatible open-source browser code (e.g. GPL-licensed code or internal engine secrets). All implementations must be clean-room derivations from official WHATWG, W3C, TC39, and IETF specifications.

---

## 4. Pull Request Workflow

1. Fork the repository and create a branch named `feature/<short-description>` or `fix/<issue-id>`.
2. Ensure new functionality includes positive, negative, and boundary tests.
3. If changing public APIs, update documentation and adhere to ADR-0018 stability guidelines.
4. Open PR with an informative description linking any relevant issues.
