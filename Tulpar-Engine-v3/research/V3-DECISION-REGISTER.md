# V3 Technical Decision Register

| ID | Decision | Required evidence |
|---|---|---|
| TDR-025 | WebGL2 backend: native/ANGLE/other | CTS, licensing, sandbox, driver matrix |
| TDR-026 | WebGPU backend and GPU process | WebGPU CTS, resource isolation, device-loss tests |
| TDR-027 | CSS incremental/parallel layout | WPT parity, deterministic output, measured speedup |
| TDR-028 | JS runtime/JIT strategy | profiler, Test262, security ADR |
| TDR-029 | IndexedDB storage backend | WPT, transaction/crash recovery, partitioning |
| TDR-030 | Service Worker process/lifecycle | WPT, offline/update race tests |
| TDR-031 | WebCrypto provider | known-answer tests, side-channel/security review |
| TDR-032 | Media codec backend | platform matrix, patents/licenses, fuzzing |
| TDR-033 | WebRTC stack | interop, privacy/IP leak, sandbox |
| TDR-034 | EME/CDM | separate legal/commercial approval |
| TDR-035 | Extension API compatibility | API matrix, isolation, permission enforcement |
| TDR-036 | Mobile platform feasibility | OS policy, lifecycle, security, app distribution |
