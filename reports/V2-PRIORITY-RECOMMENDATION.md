# TULPAR ENGINE — V2 PRIORITY RECOMMENDATION (M014–M024)

**Date:** 2026-11-26  
**Auditor:** Chief Architect (Antigravity)  
**Target:** Tulpar Engine Engineering Leadership & User  

---

## 1. Executive Summary

Having completed the M013 baseline audit with **202 passing tests, zero linter warnings, clean license audits, and verified release packaging**, Tulpar Engine is now ready to begin the **v2 Competitiveness Roadmap (M014–M024)**.

This document outlines the recommended phase breakdown, dependency critical path, and architectural gating strategy.

---

## 2. Critical Path & Dependency Flow

The v2 roadmap follows a logical dependency pipeline:

```
[M013 Baseline Verified]
        │
        ▼
   [Phase A: Interactive Visual Pipeline]
   M014 (Live Window & wgpu GPU Compositor) ──► Interactive Rendering & Input
        │
        ▼
   M015 (Modern CSS Layout: Flexbox & Grid) ──► Real-World Page Structure
        │
        ▼
   M016 (Typography, Images, Forms & A11y) ──► Usable Document Content
        │
        ▼
   [Phase B: Platform Infrastructure]
   M017 (Modern Networking: HTTP/2, HTTP/3, Cache) ──► Fast Asset Pipeline
        │
        ▼
   M018 (True OS Sandbox, Site Isolation & OOPIF) ──► Enterprise Security Boundary
        │
        ▼
   M019 (JS Performance, Wasm & Web APIs) ──► Complex SPA Execution
        │
        ▼
   [Phase C: Productization & Ecosystem]
   M020 (Media Decode & Embeddable C-ABI SDK) ──► Multimedia & Host Integration
        │
        ▼
   M021 (WPT Regression CI & Live DevTools Shell) ──► Developer Experience
        │
        ▼
   M022 (Real-World Compatibility & Top-1000 Smoke) ──► Empirical Web Parity
        │
        ▼
   M023 (Browser Product Security, Privacy & Extensions) ──► Production Hardening
        │
        ▼
   M024 (Performance, Reliability & Ecosystem Governance) ──► Production v2.0 Release
```

---

## 3. Immediate Recommendation: Milestone M014 Kickoff

### Milestone M014 Scope: Live Window & wgpu GPU Compositor
- **Goal:** Elevate Tulpar from an offscreen/headless browser to a live, interactive desktop window with hardware-accelerated GPU compositing.
- **Key Deliverables:**
  1. **`PlatformWindow` Abstraction (ADR-0008):** Integrate `winit` behind a strict platform abstraction layer to prevent windowing types from contaminating layout/paint logic.
  2. **`wgpu` GPU Compositor Surface:** Wire the existing retained display list to a hardware swapchain, providing smooth frame presentation with automatic fallback to `SoftwareSurface` on device loss (ADR-0003).
  3. **Damage Tracking & Invalidation:** Implement dirty rectangle calculation so static tabs consume near-zero GPU/CPU cycles.
  4. **Live Input Event Dispatch:** Connect mouse, keyboard, and wheel events from `winit` to the `InputRouter` and DOM event loop.
  5. **Frame Pacing & Telemetry:** Measure p50, p95, and p99 frame times against the 16.67 ms (60 FPS) frame budget.

---

## 4. Governance & Quality Gates for Every Milestone

Every milestone in v2 will continue to enforce the strict standards proven in v1:
- Zero unapproved `unsafe` code additions.
- Zero compiler and Clippy warnings (`-D warnings`).
- Zero formatting deviations (`cargo fmt -- --check`).
- Supply chain and license compliance (`cargo-deny check`).
- Independent Reviewer audit before milestone closure.
- Empirical, repeatable benchmark evidence for all performance claims.

---

## 5. Next Action

1. User reviews and signs off on `reports/M013-BASELINE-AUDIT.md`.
2. Proceed immediately with **Milestone M014 — Live Window & wgpu GPU Compositor**.
