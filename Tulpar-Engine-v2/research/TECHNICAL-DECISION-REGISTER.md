# V2 Teknik Karar Kayıt Defteri

Bu kararlar otomatik verilmiş değildir; baseline audit sonrasında ADR ile onaylanmalıdır.

| Konu | Aday | Zorunlu inceleme |
|---|---|---|
| Flexbox/Grid | Taffy veya Tulpar-native | CSS conformance gaps, integration, performance, license |
| Font shaping | HarfBuzz / rustybuzz / cosmic-text | shaping correctness, fallback, bidi, licensing |
| Image decode | Rust crates / platform decoders | security, formats, color profiles, fuzzing |
| JS runtime | Boa optimize / V8 / SpiderMonkey / own VM | ABI, GC, JIT, license, security, benchmarks |
| Wasm | Wasmtime / alternative | browser semantics, sandbox, streaming |
| Media | platform codecs / FFmpeg-like stack | patent/license, hardware decode, security |
| DNS privacy | system resolver / DoH | user policy, enterprise, captive portal, privacy |
| GPU | wgpu backends | adapter availability, driver stability, recovery |
| Accessibility | platform APIs | UIA, NSAccessibility, AT-SPI semantics |
| Extensions | MV3 subset | process isolation, permission model, compatibility |
