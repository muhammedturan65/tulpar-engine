# Tulpar Engine 🦅 🇹🇷

[![Rust](https://img.shields.io/badge/rust-1.80%2B-orange.svg)](https://www.rust-lang.org)
[![License](https://img.shields.io/badge/license-Apache--2.0-blue.svg)](LICENSE)
[![Platform](https://img.shields.io/badge/platform-Windows%20%7C%20Linux%20%7C%20macOS-lightgrey.svg)]()
[![WPT & Test262 Conformance](https://img.shields.io/badge/conformance-WPT%20%26%20Test262%20Verified-brightgreen.svg)]()

[🇹🇷 **Türkçe**](#-türkçe-açıklama) | [🇬🇧 **English**](#-english-description)

---

## :tr: Türkçe Açıklama

### Türkiye'nin Bağımsız, Modern ve Bellek Güvenli Web Tarayıcı Motoru

**Tulpar Engine**, Türk mitolojisindeki efsanevi kanatlı attan adını alan, Türkiye menşeli, tamamen sıfırdan ve %100 **Rust** programlama diliyle geliştirilen bağımsız, modern ve yüksek performanslı bir web tarayıcı motorudur (browser engine).

Tulpar Engine; Chromium, Gecko veya WebKit çatallaması (fork) **değildir**. HTML5 ayrıştırmasından CSS layout motoruna, GPU kompozitöründen JavaScript çalışma zamanına, SQLite tabanlı kalıcı depolamadan WebRTC ve ağ yığınına kadar tüm bileşenleri temiz mimari prensipleriyle sıfırdan inşa edilmiştir.

### 🏛️ Mimari ve Crate Yapısı

Tulpar motoru, modüler ve gevşek bağlı (loosely coupled) 18 alt kütüphaneden (crate) oluşur:

| Kütüphane (Crate) | Görev ve Sorumluluk Alanı | İlgili Standart / Şartname |
| :--- | :--- | :--- |
| **[`tulpar-core`](crates/tulpar-core)** | Temel geometrik yapılar (`Point`, `Rect`, `Size`), düğüm kimlikleri ve ortak türler | Çekirdek |
| **[`tulpar-html`](crates/tulpar-html)** | HTML5 tokenizasyonu ve generational arena tabanlı DOM ağacı inşası | WHATWG HTML §13.2 |
| **[`tulpar-dom`](crates/tulpar-dom)** | DOM Level 4 düğüm ağacı, mutasyon denetimi ve hiyerarşik gezinme | W3C DOM4 |
| **[`tulpar-css`](crates/tulpar-css)** | CSS Syntax L3 tokenizer, seçici ayrıştırma ve özgüllük (specificity) hesaplama | CSS Syntax L3 |
| **[`tulpar-style`](crates/tulpar-style)** | CSS basamaklama (cascade), değişkenler (`var(--x)`), kalıtım ve hesaplanmış stil | CSS Cascading L4, Writing Modes L3 |
| **[`tulpar-layout`](crates/tulpar-layout)** | Kutu modeli, Flexbox L1, CSS Grid L2 Subgrid, Multicolumn Fragmentation, Container Queries L1 ve deterministik paralel layout | CSS2.1, CSS Grid L2, CSS Contain L1 |
| **[`tulpar-paint`](crates/tulpar-paint)** | 2D yazılım rasterizer, `wgpu` GPU kompozitörü (Vulkan / D3D12 / Metal), WebGL 2.0 & WebGPU | HTML Canvas 2D, W3C WebGPU, WebGL 2.0 |
| **[`tulpar-media`](crates/tulpar-media)** | Donanım kod çözme (D3D11VA / VA-API), MediaSource Extensions (MSE), WebRTC 1.0, STUN, DTLS-SRTP, mDNS gizlilik koruması | W3C WebRTC, W3C MSE |
| **[`tulpar-js`](crates/tulpar-js)** | ECMAScript 2023 baytkod çalışma zamanı (Boa VM), WHATWG event loop, mikro-görevler, WebIDL bağlayıcıları ve Web Workers | ECMA-262, WHATWG Event Loop |
| **[`tulpar-storage`](crates/tulpar-storage)** | SQLite WAL tabanlı çift anahtarlı depolama, IndexedDB 3.0, Cache API, LocalStorage, Çerezler | W3C Storage, IndexedDB 3.0 |
| **[`tulpar-security`](crates/tulpar-security)** | Köken güvenliği, CSP, PSL same-site kuralları, parmak izi koruması, WebCrypto (`ring` v0.17) | W3C WebCrypto, WHATWG Fetch |
| **[`tulpar-net`](crates/tulpar-net)** | Canlı TCP/TLS HTTP/1.1 ve HTTP/2 soketleri, canlı UDP HTTP/3 QUIC soketleri, DoH ve sıkıştırma bombası kalkanı | RFC 9112, RFC 9113, RFC 9114 |
| **[`tulpar-process`](crates/tulpar-process)** | Çoklu süreç mimarisi, site izolasyonu (OOPIF), OS sandbox politikaları, stdio IPC | Süreç Güvenlik Modeli |
| **[`tulpar-devtools`](crates/tulpar-devtools)** | Chrome DevTools Protocol (CDP), W3C WebDriver Classic & BiDi otomasyonu, WPT/Test262 test koşucuları | CDP, W3C WebDriver |
| **[`tulpar-embed`](crates/tulpar-embed)** | Gömülebilir SDK: Rust üst düzey API (`TulparEngine`, `WebView`) ve kararlı C-ABI (`tulpar.h`) | C-ABI Embedding Spec |
| **[`tulpar-browser`](crates/tulpar-browser)** | Bağımsız masaüstü tarayıcı kabuğu, sekme çubuğu ve adres çubuğu arayüzü | Masaüstü Tarayıcı |

### ✨ Öne Çıkan Yetenekler

* **Gerçek Donanım GPU Hızlandırması:** NVIDIA RTX Vulkan 1.3, DirectX 12 ve Metal üzerinde çalışan `wgpu` donanım hattı; yazılım CPU rasterizasyonu ile piksel piksel eşdeğerlik doğrulaması.
* **Modern CSS ve Düzenleme Gücü:**
  * **Yazma Modları (Writing Modes Level 3):** `horizontal-tb`, `vertical-rl`, `vertical-lr` fiziksel koordinat eşlemeleri.
  * **CSS Grid Level 2 Subgrid:** Üst ızgaradan hat ve kanal miras alma.
  * **CSS Container Queries Level 1:** `@container` kuralı ile bileşen bazlı duyarlı (responsive) tasarım.
  * **Multicolumn Parçalanması:** `break-inside: avoid` ile çok sütunlu sayfalama ve bölme.
  * **Deterministik Artımlı ve Paralel Düzen:** Dirty-bit ağacı ve ardışık motor ile %100 bayt bayt özdeş deterministik paralel hesaplama.
* **Kalıcı Web API'leri:**
  * **IndexedDB 3.0:** SQLite WAL arkasında `ReadOnly`, `ReadWrite` ve `VersionChange` ACID izolasyonu.
  * **WebCrypto (SubtleCrypto):** `ring` v0.17 tabanlı güvenli rastgele sayı üretimi, UUID v4, SHA-256/384/512, sabit zamanlı HMAC ve AES-256-GCM şifreleme.
  * **Medya ve WebRTC:** MSE adaptif video akışı (ABR 360p-4K), eşler arası WebRTC DataChannel iletişimi ve yerel IP sızıntılarını önleyen RFC 8828 mDNS `.local` maskelemesi.
* **W3C Standart Uyumluluk Testleri (WPT & Test262):** Resmi Web Platform Tests (WPT), ECMA-262 Test262 ve WebGL/WebGPU CTS test paketleri ile 120 sayfalık temsilî gerçek dünya test corpus'unda otomatik doğrulama.

### 🛠️ Derleme ve Test

```bash
# Tüm kütüphaneleri kontrol et
cargo check --workspace --all-targets

# Hata ayıklama modunda derle
cargo build --workspace

# Optimize edilmiş sürüm (release) derle
cargo build --workspace --release

# Tüm test paketlerini çalıştır
cargo test --workspace

# Lisans ve güvenlik açıklarını denetle
cargo deny check
```

---

## 🇬🇧 English Description

### An Independent, Modern, and Memory-Safe Web Browser Engine Built from Scratch in Rust

**Tulpar Engine** (named after the legendary winged horse in Turkic mythology) is a modern, modular, memory-safe, and high-performance web browser engine engineered from scratch in 100% **Rust**.

Tulpar Engine is **not** a fork of Chromium, WebKit, or Gecko. Every major subsystem—from the WHATWG HTML5 tokenizer to the CSS styling cascade, GPU compositor, Boa ECMAScript bytecode runtime, SQLite-backed partitioned persistence, WebRTC data plane, and network stack—is cleanly designed from the ground up with strict adherence to normative W3C and WHATWG standards.

### 🏛️ Architecture & Workspace Crates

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
| **[`tulpar-media`](crates/tulpar-media)** | Hardware video decode (D3D11VA / VA-API), MediaSource Extensions (MSE), WebRTC 1.0, STUN, DTLS-SRTP, mDNS privacy leak protection | W3C WebRTC, W3C MSE |
| **[`tulpar-js`](crates/tulpar-js)** | ECMAScript 2023 bytecode runtime (Boa VM), WHATWG event loop, microtask checkpoints, WebIDL DOM bindings, and Web Workers | ECMA-262, WHATWG Event Loop |
| **[`tulpar-storage`](crates/tulpar-storage)** | Double-keyed partitioned SQLite WAL persistence, LocalStorage, SessionStorage, Cookies, HTTP Cache, IndexedDB 3.0, and Cache API | W3C Storage, IndexedDB 3.0 |
| **[`tulpar-security`](crates/tulpar-security)** | Origin security model, CSP, PSL same-site logic, W3C Permissions, Fingerprinting defenses, and WebCrypto (`ring` v0.17) | W3C WebCrypto, WHATWG Fetch |
| **[`tulpar-net`](crates/tulpar-net)** | Live TCP/TLS HTTP/1.1 and HTTP/2 sockets, live UDP HTTP/3 QUIC sockets, DoH, and decompression bomb shield | RFC 9112, RFC 9113, RFC 9114 |
| **[`tulpar-process`](crates/tulpar-process)** | Multi-process site isolation, OS sandbox policies (Windows Job Objects / Linux seccomp / macOS sandbox-exec), stdio IPC | Process Security Model |
| **[`tulpar-devtools`](crates/tulpar-devtools)** | Chrome DevTools Protocol (CDP) server, W3C WebDriver Classic & BiDi automation, WPT & Test262 test runners | CDP, W3C WebDriver |
| **[`tulpar-embed`](crates/tulpar-embed)** | Embeddable SDK: Rust high-level API (`TulparEngine`, `WebView`) and stable C-ABI (`tulpar.h`) | C-ABI Embedding Spec |
| **[`tulpar-browser`](crates/tulpar-browser)** | Standalone browser desktop application shell with multi-tab strip and navigation | Desktop Shell |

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

# Run license and vulnerability audit
cargo deny check
```

---

## 📊 Documentation & Reports

- **Architecture Decision Records:** [decisions/](decisions/)
- **Milestone Closing Reports:** [reports/](reports/)
- **Conformance Test Results:** [reports/conformance/](reports/conformance/)

---

## 📄 License

Licensed under the [Apache License, Version 2.0](LICENSE).
