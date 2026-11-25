# HTML Yol Haritası — Teknik İnceleme ve Genişletmeler

## 1. HTML'den korunan M014–M021 konuları
- M014: canlı pencere, wgpu compositor, damage tracking, hit-testing
- M015: Flexbox, Grid, modern CSS değerleri, transform, animation
- M016: font shaping/RTL, PNG/JPEG/WebP/AVIF, forms, IME, platform accessibility
- M017: HTTP/2, HTTP/3/QUIC, compression, HSTS, DoH, disk HTTP cache
- M018: gerçek OS sandbox, COOP/COEP/CORP, OOPIF
- M019: JS performansı/JIT, Wasm, observers, workers, IndexedDB, WebSockets, Shadow DOM
- M020: media decode/A-V sync/WebAudio, embeddable SDK, C ABI, OSR
- M021: WPT/Test262 CI, Top-1000 site smoke, live CDP, fuzzing, profiles, extensions baseline

## 2. Teknik düzeltmeler / dikkat edilmesi gerekenler
### Yüzde uyumluluk tahminleri
HTML'deki %1–5, %35, %12 vb. oranlar ölçülmüş conformance skorları değilse roadmap'te metrik olarak
kullanılmamalıdır. Yerine WPT/Test262 pass-rate, test coverage, feature matrix ve gerçek site
kırılma sınıfları kullanılır.

### WPT ve Test262
"Tam WPT" tek milestone'da biten bir iş değildir. WPT çok büyük ve sürekli değişen bir test
havuzudur. Kapsam domain/domain ölçülmeli; upstream commit sabitlenmeli; test metadata,
timeout/skip ve flaky testler raporlanmalıdır. Test262 yalnızca ECMAScript'i ölçer, DOM/Web API'leri
değil.

### 60 FPS
60 FPS tek başına GPU performansını kanıtlamaz. Sabit test sahnesi, viewport, DPR, GPU/driver,
OS, güç modu, scroll/input profili ve p95/p99 frame time belirtilmelidir. 120/144 Hz ayrı test
profilidir. CPU fallback ile GPU backend sonuçları ayrı raporlanır.

### Taffy
Taffy, Flexbox/Grid algoritmalarını hızlandırabilir; ancak browser CSS layout'un tüm semantiği
değildir. Intrinsic sizing, fragmentation, writing modes, floats, tables, positioned layout,
CSS value computation ve browser integration kapsamı ayrı kalır. Entegrasyon ADR ile yapılır.

### Boa/JIT ve alternatif runtime
JIT yazmak yüksek karmaşıklık ve güvenlik riski taşır. Önce gerçek SPA benchmark'ları ve profiler
ile darboğazı belirle. Adapter sayesinde Boa, başka runtime veya ileride özel VM seçeneklerini
karşılaştır. Runtime değişimi ABI/GC/host object lifetime/WebIDL/exception semantics uyumunu
gerektirir. JIT güvenlik mitigations ve W^X/CFG/Code Signing/OS policy değerlendirilmeden
uygulanmaz.

### Wasm
Wasmtime kullanmak browser WebAssembly entegrasyonunu tek başına tamamlamaz. Browser Wasm
semantics, JS API, streaming compilation, imports/exports, memory limits, workers, CSP,
cross-origin isolation ve host bindings test edilmelidir.

### DoH
DoH her kullanıcı için otomatik daha güvenli/hızlı değildir. Resolver seçimi, enterprise policy,
captive portal, parental controls, DNS privacy, fallback ve user consent politikası gerekir.
DoH, DNSSEC veya genel anonimlik garantisi olarak sunulamaz.

### Codec ve medya
AV1/VP9/Opus desteğinde container, codec profile, hardware decode, licensing/patent, OS codec
availability ve fallback ayrıştırılır. "Tam destek" format/codec matrix olmadan kullanılmaz.

### OS sandbox
`is_sandboxed: true` gibi bir boolean yeterli kanıt değildir. Her OS için gerçek syscall/token/
entitlement policy, denied capability probes, renderer compromise testleri ve process isolation
kanıtlanmalıdır.

### OOPIF
Cross-origin iframe ayrı process'e atamak tek başına yeterli değildir. Site assignment, browsing
context groups, navigation swaps, frame tree, input routing, focus, accessibility, compositing,
postMessage, process crash recovery ve storage isolation birlikte çalışmalıdır.

### C-ABI SDK
C ABI'de panic/unwind sınırı, allocator ownership, opaque handles, ABI versioning, thread affinity,
callback reentrancy, shutdown, surface ownership ve memory lifetime tanımlanmalıdır.

### Top-1000 siteler
Otomatik tarama, site terms/robots/anti-bot/consent/login ve test reproducibility kurallarına
uygun yapılmalı. Kullanıcı hesabı veya kişisel veriyle tarama yapılmamalı. Site listesinin
sürümü ve test tarihi sabitlenmeli. Başarısızlıklar screenshot/console/network trace ile
sınıflandırılmalı; tek siteye göre optimizasyon yapılmamalı.

## 3. HTML'de eksik olup bu arşive eklenen konular
1. M013 sonrası gerçek baseline audit ve feature evidence.
2. CSS fragmentation, writing modes, tables, sticky/float, container queries, cascade layers,
   logical properties ve responsive edge cases için kapsam planı.
3. Accessibility tree'nin yanı sıra keyboard navigation, focus, selection, high contrast,
   reduced motion, screen reader ve platform API conformance.
4. Web platform güvenlik başlıkları: CSP, Permissions Policy, mixed content, CORP/COEP/COOP,
   Trusted Types/Origin isolation uygun kapsamda.
5. Service Worker/PWA lifecycle, Cache API, Push/Background Sync (izin/OS desteğine göre).
6. WebGL/WebGPU ve GPU process/device loss güvenliği için ayrı capability planı.
7. Color management, HDR, ICC profiles, compositing correctness ve high-DPI.
8. Browser security: download scanning policy, safe browsing entegrasyon opsiyonu, password store,
   autofill, phishing protections, certificate UI ve update signing.
9. Extension security, permissions, content script isolation ve MV3 service worker lifecycle.
10. Privacy: third-party cookie policy, tracking protection/storage partitioning, fingerprinting
    surfaces, telemetry opt-in, crash dump redaction.
11. Internationalization: locale, bidi, IME, clipboard, spellcheck, text selection, input method.
12. Reliability: crash recovery, tab restore, memory pressure, OOM handling, watchdogs.
13. Developer ecosystem: public API stability, SDK ABI policy, docs, conformance dashboards,
    contribution governance.
14. Release engineering: SBOM, provenance, signed builds, update rollback, vulnerability response.

## 4. Hedef konumlandırma
Chromium'u her alanda geçmek yerine önce ölçülebilir niş belirle: Rust tabanlı gömülebilir
webview, güvenlik/izolasyon odaklı motor veya düşük kaynaklı özel kullanım. Genel amaçlı masaüstü
tarayıcı ve web uyumluluğu ayrı ürün hedefleri olarak yönetilmelidir.
