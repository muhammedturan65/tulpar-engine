# Tulpar Engine — Mimari Genel Bakış (Architecture Overview)

## 1. Proje Kimliği ve İlkeler
Tulpar Engine, modern web standartlarına (WHATWG HTML/DOM, CSSWG, Fetch, URL vb.) uyumlu, bağımsız, bellek güvenli (memory-safe) ve modüler bir web tarayıcı motorudur.
- **Dil:** Rust (Edition 2021/2024).
- **Hedef Platformlar:** Windows (Tier 1), Linux (Tier 1), macOS (Tier 1).
- **Bağımsızlık:** Chromium/Blink, Firefox/Gecko veya WebKit kod tabanlarından türetilmemiştir (fork değildir). Çekirdek pipeline (HTML tokenizasyon, ağaç inşası, DOM, CSS çözümleme, kaskad, yerleşim, boyama ve kompozitör) Tulpar'ın özgün mimarisiyle geliştirilir.
- **Lisans:** Apache-2.0.

## 2. Katmanlı Mimari ve Sorumluluk Sınırları

Aşağıdaki 19 temel sorumluluk alanı birbirine döngüsel bağımlılık (circular dependency) oluşturmayacak şekilde soyutlanmıştır:

1. **Browser / Process Orchestration:** Süreç yönetimi, sekme yönetimi, pencere koordinasyonu.
2. **Page & Navigation Lifecycle:** Belge yaşam döngüsü, oturum geçmişi, navigation state.
3. **HTML Tokenizer & Tree Construction:** WHATWG HTML parsing state machine ve foster parenting.
4. **DOM Node Model & Mutation:** Bellek arena tabanlı DOM hiyerarşisi, mutasyon invariant'ları.
5. **CSS Tokenizer / Parser:** CSS Syntax Module Level 3 ayrıştırıcı ve selector AST.
6. **Cascade, Computed Style & Inheritance:** Özgüllük (specificity), origin sıralaması ve stil hesaplama.
7. **Layout / Fragment Tree:** Box modeli, blok/satır içi akış, bağımsız fragment ağacı.
8. **Display List & Paint:** Çizim komut listesi, istifleme bağlamı (stacking context).
9. **Rasterization & Compositor:** `wgpu` tabanlı GPU hızlandırmalı katman kompozisyonu.
10. **JavaScript Runtime Adapter:** Boa motorunu saran, motordan bağımsız `JsRuntime` arayüzü.
11. **WebIDL & DOM Bindings:** JS nesneleri ile native DOM düğümleri arasındaki köprü.
12. **Event Loop:** Görev kuyrukları (task queues), mikro-görev kontrol noktaları ve zamanlayıcılar.
13. **Fetch & Network:** `hyper` + `rustls` + `quinn` tabanlı HTTP/1.1, HTTP/2, HTTP/3 ve TLS.
14. **Origin & Security Policy:** Same-Origin Policy (SOP), Public Suffix List (PSL), CORS, CSP.
15. **Storage:** SQLite tabanlı, origin/site ayrıştırmalı (partitioned) kalıcı depolama.
16. **Platform, Windowing & Input:** `winit` soyutlaması üzerinden platform pencereleri ve olaylar.
17. **IPC & Process Isolation:** Çok süreçli (multiprocess) mimari mesajlaşma ve denetim.
18. **DevTools Protocol:** Chrome DevTools Protocol (CDP) onaylanmış alt kümesi.
19. **Test Harness & Conformance:** WPT, Test262, fuzz hedefleri ve regresyon koruması.

## 3. Planlanan Crate Sınırları (Workspace)
- `tulpar-core`: Temel tipler, typed IDs, geometri, genel veri yapıları.
- `tulpar-security`: Origin, site, Public Suffix List (PSL), güvenlik denetimleri.
- `tulpar-html`: Tokenizer, tree builder, entity decoding.
- `tulpar-dom`: Node hiyerarşisi, Document, Element, Attribute, Arena storage.
- `tulpar-css`: CSS tokenizer, CSS parser, selector matching.
- `tulpar-style`: Cascade, inheritance, computed styles.
- `tulpar-layout`: Formatting context, box model, fragment tree.
- `tulpar-paint`: Display list, paint items, stacking context.
- `tulpar-compositor`: wgpu 2D/3D kompozisyon ve rasterizasyon.
- `tulpar-js`: JavaScript runtime adapter (`JsRuntime`), Boa entegrasyonu.
- `tulpar-network`: HTTP/1.1, HTTP/2, HTTP/3, TLS, Fetch motoru.
- `tulpar-storage`: SQLite origin-partitioned cookie, cache ve local storage.
- `tulpar-browser`: CLI, pencere, orchestration ve `--diagnose` altyapısı.
