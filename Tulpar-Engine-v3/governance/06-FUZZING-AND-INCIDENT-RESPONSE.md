# Fuzzing & Vulnerability Response

Track fuzz CPU-hours, exec/sec, coverage, corpus size, unique crashes, deduplication, time-to-triage, time-to-fix and regression tests. Keep minimized reproducers and environment metadata.

Targets include HTML/CSS/URL, fonts/images/SVG, JS/Wasm, IPC, HTTP/TLS parsers, WebGL/WebGPU validation, media and extension manifests/rules.

Use sanitizers where supported; Miri for applicable Rust components; document unsupported sanitizer/platform combinations. Nightly smoke and continuous fuzz workers run throughout development.

Bug bounty is not enabled until legal scope, safe harbor, payment, response SLA and triage staffing exist. Never claim zero vulnerabilities based on a clean soak run.
