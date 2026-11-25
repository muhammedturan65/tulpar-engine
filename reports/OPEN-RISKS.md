# TULPAR ENGINE — OPEN ARCHITECTURAL RISKS & TECHNICAL DEBT (M013 -> M014)

**Date:** 2026-11-26  
**Auditor:** Chief Architect (Antigravity)  
**Baseline Commit:** `d3a5333`  

---

## 1. Executive Summary

This risk register identifies key technical hurdles, architectural dependencies, and transition risks as Tulpar Engine transitions from **v1 (Foundational Prototype)** to **v2 (Chromium/Gecko Competitiveness Roadmap M014–M024)**.

---

## 2. Risk Inventory & Mitigation Strategy

### Risk 1: Window System & GPU Surface Integration (M014)
- **Severity:** High
- **Description:** Tulpar currently paints to an in-memory `SoftwareSurface` pixel buffer. Introducing a live desktop window (`winit`) and a hardware GPU surface (`wgpu`) introduces platform-specific window events, surface recreation on resize/DPI change, and GPU device loss.
- **Mitigation:**
  - Retain `SoftwareSurface` as the guaranteed zero-dependency fallback (ADR-0003).
  - Abstract windowing behind a `PlatformWindow` trait to prevent `winit` types from leaking into core layout/paint crates.
  - Implement damage tracking (`dirty_rects`) to avoid full-frame redraws.

### Risk 2: CSS Layout Algorithmic Complexity (M015)
- **Severity:** High
- **Description:** CSS Flexbox and Grid contain intricate specification rules (intrinsic sizing, flex basis, auto margins, grid track sizing, fractional `fr` units). Writing this completely from scratch could delay M015 significantly; conversely, importing `taffy` without discipline risks architectural lock-in.
- **Mitigation:**
  - Execute a formal Architectural Decision Record (ADR) evaluating Taffy vs. in-house engine.
  - If Taffy is used, restrict it strictly to layout geometry calculation; retain CSS value computation, cascade resolution, and formatting context management inside Tulpar.

### Risk 3: Font Shaping & Multilingual Text (M016)
- **Severity:** Medium-High
- **Description:** Real-world web typography requires complex text shaping (ligatures, kerning, diacritics), bidirectional text (BiDi UAX #9 for Arabic/Hebrew), and system font fallback. Simple character advance math is insufficient.
- **Mitigation:**
  - Audit `cosmic-text` and `swash` via ADR for font fallback and shaping.
  - Maintain a headless, font-agnostic fallback for deterministic CI testing.

### Risk 4: Network Multiplexing & Connection Lifecycle (M017)
- **Severity:** Medium
- **Description:** HTTP/1.1 uses linear request-response streams. HTTP/2 and HTTP/3 require concurrent stream multiplexing, flow control, frame parsing, and HPACK/QPACK decompression.
- **Mitigation:**
  - Evaluate `h2` and `quinn` crates.
  - Build a centralized `ConnectionPool` with transparent fallback to HTTP/1.1 if HTTP/2/3 ALPN negotiation fails.

### Risk 5: Native OS Kernel Sandboxing vs. Cross-Platform Maintenance (M018)
- **Severity:** Critical
- **Description:** True OS sandboxing requires OS-specific kernel calls (Windows AppContainer & Job Objects, Linux `seccomp-bpf` & namespaces, macOS seatbelt profiles). These cannot be easily unified behind a single generic API without deep OS expertise.
- **Mitigation:**
  - Define a strict `SandboxPolicy` interface in `tulpar-security`.
  - Maintain the existing capability-based in-process boundary as a testable fallback while developing platform-specific launcher daemons.

### Risk 6: JavaScript Performance on Complex SPAs (M019)
- **Severity:** High
- **Description:** Boa is an evolving pure-Rust interpreter. Heavy modern web apps (React/Vue with hundreds of thousands of instructions per second) may experience latency without JIT compilation or WebAssembly support.
- **Mitigation:**
  - Keep the `JsRuntime` adapter trait strictly decoupled from Boa internals (ADR-0002).
  - Benchmark realistic DOM operations; profile before deciding on JIT or Wasmtime runtime additions.

---

## 3. Blockers for M014 Kickoff

1. **User Sign-Off on Baseline Audit:** Mandatory requirement from `00-MASTER-V2-PROMPT.md`.
2. **ADR-0008 Preparation:** Architecture Decision Record for `winit` (Window abstraction) and `wgpu` (GPU backend presentation).
