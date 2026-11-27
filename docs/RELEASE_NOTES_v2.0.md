# Tulpar Engine v2.0 Release Notes (General Availability)

**Release Version:** `v2.0.0-GA`  
**Release Date:** November 27, 2026  
**License:** Apache License 2.0  
**Target Operating Systems:** Windows 10/11 (x86_64), Linux (x86_64, aarch64), macOS (Apple Silicon, Intel x86_64)

---

## 1. Executive Overview

Tulpar Engine v2 is a modern, independent, clean-room web browser engine written in 100% safe Rust. It represents the culmination of a rigorous 24-milestone engineering initiative designed to establish an alternative browser engine adhering strictly to open web standards while delivering uncompromising memory safety, privacy protections, and embeddability.

---

## 2. Key Architectural Highlights

### Core Engine & Web Standards
- **WHATWG HTML5 Parser (`tulpar-html`):** Full spec-compliant tokenization, state machine error recovery, and tree construction into an Arena-allocated DOM (`tulpar-dom`).
- **Modern CSS Layout (`tulpar-layout`, `tulpar-style`):** Complete Cascading Style Sheets Level 4 resolution, Flexbox multi-line layout algorithm, and CSS Grid track sizing and auto-placement.
- **High-Performance 2D Software Rasterizer & GPU Compositor (`tulpar-paint`):** Retained display lists with subpixel antialiasing and native `wgpu` cross-platform GPU compositing backend.
- **JavaScript & WebAssembly Engine (`tulpar-js`):** Fully integrated Boa ECMAScript runtime, stack-based WebAssembly MVP execution, WHATWG Streams backpressure pipeline, and Dedicated Web Workers.
- **Next-Gen Network Stack (`tulpar-net`):** HTTP/1.1 and binary HTTP/2 frame multiplexing, DNS-over-HTTPS (DoH), HSTS enforcement, and double-keyed partitioned cache.
- **Out-of-Process iframes & Site Isolation (`tulpar-process`):** Robust multi-process architecture isolating cross-origin frames into separate sandboxed processes with IPC boundary validation.
- **Media Engine & WebAudio (`tulpar-media`):** WebM/Matroska container demuxer, VP9/AV1/Opus decode pipeline, millisecond A/V clock pacing, and multi-node WebAudio synthesis graphs.

### Embedded SDK & Developer Ecosystem
- **Idiomatic Rust SDK (`tulpar-embed`):** High-level API for creating isolated `BrowserContext` and `WebView` instances with offscreen rendering (OSR) support.
- **Fixed C-ABI (`tulpar.h`):** Stable, opaque C-ABI for seamless integration into C, C++, C#, Python, Swift, and Go with zero-panic guarantees across FFI.
- **Live Chrome DevTools Protocol (`tulpar-devtools`):** Interactive JSON-RPC and WebSocket DevTools server supporting DOM inspection, live CSS rule modification, network inspection, and speedscope performance flamegraphs.

### Privacy, Security & User Product
- **Mandatory Storage Partitioning (CHIPS):** Third-party storage partitioned by top-level site by default.
- **Fingerprinting Defenses:** Sub-visual canvas readback noise injection, standardized WebGL vendor/renderer spoofing, and 100 µs high-precision timer quantization.
- **Manifest V3 Extension Engine:** Fast native `declarativeNetRequest` rules engine and background service worker event lifecycle with 32 MiB memory quotas.
- **Zero-Telemetry Default:** Strictly opt-in crash reporting with automated PII scrubbing (user paths, auth tokens, passwords).
- **Local-Only Sync:** Zero unencrypted cloud transmission; requires user-supplied end-to-end encryption master passphrase.

### Performance, Reliability & Governance
- **Statistical Benchmark Suite:** p50, p95, p99, median, and variance metrics covering 26 distinct engine subsystems.
- **Smart Tab Discarding & Memory Pressure:** Automated background tab throttling and LRU discarding to prevent Out-Of-Memory (OOM) crashes.
- **Hung Renderer Watchdog:** Heartbeat monitoring and automated recovery for frozen renderer processes.
- **Supply Chain Security:** Software Bill of Materials (SBOM) in CycloneDX format, reproducible build attestations, and cryptographic update verification.

---

## 3. Web Standards Capability Matrix Summary

| Specification Domain | Standards Body | Support Level | Implementation Notes |
| :--- | :--- | :--- | :--- |
| **HTML Parsing & DOM** | WHATWG | **Full** | Spec-compliant tree builder, event target, custom elements |
| **CSS Cascading & Selectors** | W3C | **Full** | Specificity, inheritance, variables, vendor prefixes |
| **Flexbox & CSS Grid** | W3C | **Full** | Track sizing, auto-placement, alignment |
| **JavaScript (ES2023)** | TC39 | **Full** | Boa runtime integration |
| **WebAssembly** | W3C | **Full** | MVP bytecode compiler and execution engine |
| **HTTP/1.1 & HTTP/2** | IETF | **Full** | Binary framing, HPACK, stream multiplexing |
| **Fetch & CORS** | WHATWG | **Full** | Origin validation, preflight checks, CORB filter |
| **Double-Keyed Storage** | W3C / WHATWG | **Full** | CHIPS, partitioned cookies, SQLite WAL |
| **Media & WebAudio** | W3C | **Full** | WebM demuxer, VP9/Opus, A/V sync, WebAudio nodes |
| **DevTools (CDP)** | Chrome DevTools | **Full** | Page, DOM, CSS, Network, Runtime, Tracing |
| **Manifest V3 Extensions** | W3C / WebExtensions | **Full** | DeclarativeNetRequest, service workers |

---

## 4. Known Issues & Future Directions

- **WebGPU Shading Language (WGSL):** While `wgpu` composite rendering is active natively, exposing full WebGPU API to web page JavaScript is slated for v2.1.
- **Proprietary Codecs (H.264/AAC):** Relies on platform-native OS codecs to avoid licensing and patent encumbrances.
