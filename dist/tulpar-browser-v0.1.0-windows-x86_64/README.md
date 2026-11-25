# Tulpar Browser Engine — v0.1.0 (Windows x86_64)

Tulpar is an independent, memory-safe, modular web browser engine built from scratch in 100% Safe Rust.

## Release Metadata
- **Version:** v0.1.0
- **Target Triple:** `x86_64-pc-windows-gnu` / `x86_64-pc-windows-msvc`
- **Build Profile:** Release (`opt-level = 3`, LTO enabled)
- **Local Verification:** Verified on Windows (Passes all 202 workspace integration tests)

## Quick Start
Run the built-in diagnostic and capability overview:
```cmd
tulpar-browser.exe --diagnose
```

Run the deterministic engine subsystem benchmark:
```cmd
tulpar-browser.exe --benchmark
```

Navigate to a web URL:
```cmd
tulpar-browser.exe --navigate "https://example.com"
```

Inspect security and permission state:
```cmd
tulpar-browser.exe --security-status
tulpar-browser.exe --permissions-dump
```

Evaluate JavaScript with DOM manipulation:
```cmd
tulpar-browser.exe --eval-dom "<html><body><h1 id='title'>Hello</h1></body></html>" "document.title = 'Tulpar Web'; 42 * 2;"
```

## Known Limitations in v0.1.0 (Honest Support Matrix)
- **Software 2D Rasterizer:** Software rasterization is the default rendering pipeline. Hardware GPU accelerated rasterization (via `wgpu`) is deferred to v0.2+.
- **HTTP/1.1 & TLS 1.2/1.3:** Networking supports HTTP/1.1 over modern TLS. HTTP/2 and HTTP/3 multiplexing are deferred to future milestones.
- **Normal Flow Layout:** Block Formatting Context (BFC) and Inline Formatting Context (IFC) are fully supported. CSS Flexbox and CSS Grid are deferred to future milestones.
- **Process Isolation:** Multi-process architecture, bounded IPC, and process supervisor are active. OS-level kernel sandboxing (e.g. Windows AppContainer / Linux seccomp-bpf) is abstracted and planned for future OS package releases.

## License
Licensed under Apache License 2.0. See `LICENSE` and `NOTICE` for details.
