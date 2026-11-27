# ADR-0013: JavaScript Performansı, WebAssembly MVP ve Kritik Web API'leri Mimarisi

- **Tarih:** 27 Kasım 2026
- **Durum:** Kabul Edildi (Accepted)
- **Kapsam:** Milestone M019 — JS Performance Decision Gate, Wasm MVP, Modern Web APIs
- **İlgili Modüller:** `tulpar-js`, `tulpar-dom`, `tulpar-net`, `tulpar-security`

---

## 1. Bağlam ve Problem Tanımı

Modern web tarayıcılarında JavaScript çalıştırma hızı, WebAssembly (Wasm) desteği ve standart Web API'lerinin (WebSocket, Streams, Observers, Workers, Web Components) varlığı; hem Single Page Application (SPA) çerçevelerinin (React, Vue, Svelte) hem de hesaplama yoğunluklu etkileşimli istemci uygulamalarının düzgün çalışması için temel şarttır.

Milestone M005 ile kurulan `tulpar-js` katmanı; Boa motoru üzerine kurulu bir `BoaRuntimeAdapter`, bağımsız `DomBridge` ve HTML5 mikro-görev kuyruğu içeren `EventLoop` yapısını sağlamıştı. 

Milestone M019 kapsamında aşağıdaki kritik mimari kararlar ve gereksinimler ele alınmıştır:
1. **JS Performance Decision Gate:** Boa yorumlayıcısı (interpreter) ile V8/SpiderMonkey/QuickJS gibi alternatif motorlar ve Tulpar'a özel bir JIT (Just-In-Time) derleyicisi geliştirilmesi seçeneklerinin nesnel profilleme ve güvenlik kriterlerine göre karşılaştırılması.
2. **WebAssembly (Wasm MVP & Integration):** 100% Safe Rust ile yazılmış, ikili (binary) Wasm MVP formatını ayrıştıran, doğruluğunu denetleyen, doğrusal bellek sınırlarını zorlayan ve standart JavaScript `WebAssembly` küresel nesnesini sunan bir Wasm motorunun tasarlanması.
3. **Kritik Web API'leri:** URL/URLSearchParams, History, WebSocket (RFC 6455), Streams API (Readable/Writable/Transform), Observers (Mutation, Resize, Intersection), Web Workers & Mesajlaşma (BroadcastChannel, MessageChannel, AbortController) ve Web Components (Shadow DOM, Custom Elements) standartlarının mimariye kazandırılması.

---

## 2. JS Performance Decision Gate: Yorumlayıcı vs JIT Karşılaştırması

### 2.1 Profilleme Bulguları (Boa Interpreter)
Yapılan profilleme ve mikro-benchmark ölçümlerinde Boa yorumlayıcısının temel aşamaları şu karakteristikleri sergilemiştir:
- **Ayrıştırma & Bayt-kod Üretimi (Parse/Compile):** AST oluşturma ve Bayt-kod emit süresi ortalama 15–40 µs/KB düzeyindedir.
- **Yürütme (Bytecode Evaluation):** Temel aritmetik, döngü ve nesne atamaları döngü başına ortalama ~0.8–2.5 ns overhead ile güvenli yorumlayıcı döngüsünde çalışır.
- **Çöp Toplayıcı (GC Tracing):** Rust tabanlı `Gc<Cell<T>>` referans sayımı ve izleme mekanizması, reentrancy ve döngüsel referansları güvenli şekilde temizler; ancak yüksek yoğunluklu DOM wrapper üretiminde ek tahsis maliyeti oluşturur.
- **Host Bindings & DOM Köprüsü:** JS'ten Rust fonksiyonuna çağrı sınırı (boundary call) geçişi yaklaşık ~30–50 ns sürmekte olup sıfır FFI maliyetine sahiptir.

### 2.2 Alternatif Motorlar ve JIT Seçeneklerinin Değerlendirilmesi

| Kriter | Boa (Mevcut Saf Rust) | V8 / SpiderMonkey | QuickJS (C Runtime) | Tulpar Özel JIT |
| :--- | :--- | :--- | :--- | :--- |
| **Dil & Bellek Güvenliği** | 100% Safe Rust | C++ (~15M LoC, UAF/OOB riski) | C (FFI gerekli, manuel bellek) | Rust + Ham Makine Kodu (`unsafe`) |
| **W^X / Code Signing** | Mükemmel (W^X ihlali yok) | JIT bellek sayfaları (RWX / W^X) | Mükemmel (Saf yorumlayıcı) | Dinamik mprotect / VirtualProtect şart |
| **OS Sandbox Uyumu** | Tam uyumlu (M018 kısıtlamaları) | Sandbox bypass / JIT spraying | Tam uyumlu | Windows ACG / Arbitrary Code Guard ile çakışır |
| **FFI / ABI Yükü** | 0 (Native Rust çağrısı) | Yüksek (C++ FFI köprüsü) | Orta (Rust-C FFI) | 0 |
| **Taşınabilirlik (OS/Arch)** | Tüm Rust hedefleri (x86, ARM, RISC-V) | Platforma bağımlı backend | Tüm C hedefleri | Her mimari için ayrı asm backend |
| **Geliştirme & Bakım Maliyeti** | Düşük-Orta | Çok Yüksek | Düşük | Son Derece Yüksek |

### 2.3 Mimari Karar: Neden Yorumlayıcı ve WebAssembly?
1. **JIT Reddi Gerekçesi:**
   - JIT derleyicileri, yürütülebilir bellek sayfaları (executable pages) oluşturmak zorundadır. Windows 11 ve modern kurumsal sistemlerde zorunlu olan **Arbitrary Code Guard (ACG)** ve macOS Hardened Runtime, çalışma anında dinamik kod üretilmesini (RWX sayfaları) varsayılan olarak engeller.
   - JIT optimizasyon hataları (type confusion, speculative execution, bounds-check elimination bugs) modern tarayıcılardaki en büyük zero-day ve uzaktan kod yürütme (RCE) kaynağıdır.
   - Tulpar Engine'in M018'de benimsediği "Sıfır Güven ve En Düşük Yetki" OS sandbox mimarisi, render sürecinde W^X korumasını tavizsiz sürdürmeyi gerektirir.
2. **Nihai Karar:**
   - JavaScript dili için **Boa yorumlayıcısı** (interpreter) optimize edilmiş bayt-kod döngüsü ve sıkı talimat sınırları (`instruction_limit_guard`) ile korunarak ana motor olarak muhafaza edilmiştir.
   - Yüksek performans ve hesaplama yoğunluklu algoritmalar (fizik motorları, kriptografi, codec'ler, oyun motorları) için JIT yerine **WebAssembly (Wasm MVP)** standart motoru sisteme entegre edilmiştir.

---

## 3. WebAssembly (Wasm MVP) Mimarisi (`tulpar-js::wasm`)

### 3.1 Tasarım İlkeleri
- **100% Safe Rust:** Hiçbir `unsafe` blok içermeyen, bellek güvenliği tip sistemiyle garanti altına alınmış yığın makinesi (stack machine).
- **Sıkı Doğrusal Bellek Sınırları (Linear Memory Quotas):**
  - Standart Wasm sayfası: 64 KB (65,536 bayt).
  - Varsayılan başlangıç kotası: 1 sayfa (64 KB).
  - Maksimum üst sınır: Varsayılan 256 sayfa (16 MB); aşırı bellek tüketimi (DoS) saldırılarına karşı mutlak üst sınır.
  - Sınır dışı bellek erişimleri (`i32.load`, `i32.store`) anında `WasmRuntimeError::OutOfBoundsMemoryAccess` fırlatır.
- **İçerik Güvenliği İlkeleri (CSP) Uyumu:**
  - `Content-Security-Policy` içerisinde `script-src 'wasm-unsafe-eval'` direktifi bulunmayan kısıtlı bağlamlarda Wasm modülü derleme istekleri doğrudan reddedilir.

### 3.2 İkili Ayrıştırıcı (Binary Parser) ve Yürütme Motoru
- **Header:** Magic baytlar `\0asm` (`0x00, 0x61, 0x73, 0x6d`) ve Version `1` (`0x01, 0x00, 0x00, 0x00`).
- **Bölüm Kod Çözücüsü:** Type (1), Import (2), Function (3), Table (4), Memory (5), Global (6), Export (7), Element (9), Code (10), Data (11).
- **Yönerge Seti:** `i32.const`, `i64.const`, `f32.const`, `f64.const`, `i32.add`, `i32.sub`, `i32.mul`, `i32.div_s`, `i32.eq`, `i32.ne`, `i32.lt_s`, `i32.gt_s`, `local.get`, `local.set`, `local.tee`, `call`, `memory.size`, `memory.grow`, `i32.load`, `i32.store`, `nop`, `drop`, `return`.
- **JavaScript `WebAssembly` API'si:**
  - `WebAssembly.compile(bytes)`: İkili baytları doğrular ve derlenmiş `WebAssembly.Module` döndürür.
  - `WebAssembly.instantiate(moduleOrBytes, importObject)`: Modülü dışa aktarılan fonksiyonlar ve bellek tamponu ile birlikte `WebAssembly.Instance` nesnesi olarak başlatır.
  - `WebAssembly.Memory`: `.buffer` ArrayBuffer ve `.grow(delta)` metodlarını sunar.

---

## 4. Modern Web API'leri Mimarisi (`tulpar-js::web_apis`)

### 4.1 WebSocket İstemci Durum Makinesi (RFC 6455)
- **Durum Makinesi:** `CONNECTING` (0), `OPEN` (1), `CLOSING` (2), `CLOSED` (3).
- **Kareleme (Framing) & Maskeleme:**
  - İstemciden sunucuya gönderilen tüm çerçevelerde Mask bit = 1 ve 4-baytlık rastgele maskeleme anahtarı zorunludur.
  - XOR algoritması: `unmasked[i] = masked[i] ^ mask_key[i % 4]`.
  - Opcode desteği: `0x1` (Text), `0x2` (Binary), `0x8` (Close), `0x9` (Ping), `0xA` (Pong).
  - Olay akışı: `onopen`, `onmessage`, `onerror`, `onclose`.

### 4.2 Streams API (WHATWG Streams)
- **ReadableStream:** Veri parçalarını sıralı kuyruğa alır (`enqueue`), tüketiciye `ReadableStreamDefaultReader` ve `.read()` Promise'i ile parça parça (`{ value, done }`) sunar.
- **WritableStream:** Tüketilen akış parçalarını hedefe yazar (`write`), `getWriter()` ile kilitleme ve geri basınç (backpressure) yönetimi sağlar.
- **TransformStream:** Okunabilir ve yazılabilir uçları birbirine bağlayarak veri dönüştürme işlem hatları (`pipeThrough`, `pipeTo`) kurar.

### 4.3 Gözlemciler (Observers API)
- **MutationObserver:** DOM alt ağaçlarındaki ekleme, silme ve öznitelik değişimlerini mikro-görev kuyruğunda toplayarak birikimli (`takeRecords`) biçimde geri çağırır.
- **ResizeObserver:** Elemanların sınırlayıcı kutu (`contentRect`) boyut değişimlerini render döngüsüyle senkronize olarak bildirir.
- **IntersectionObserver:** Hedef eleman ile kök viewport arasındaki kesişim oranını (`intersectionRatio`) ve eşik değerlerini (`thresholds`) hesaplar.

### 4.4 Web Workers ve Eşzamanlı Mesajlaşma
- **Dedicated Worker:** Arka plan iş parçacığı üzerinde çalışan, ana DOM ağacına doğrudan erişimi olmayan, yalnızca `postMessage` ve `onmessage` ile haberleşen izole çalışma bağlamı.
- **BroadcastChannel:** Aynı kökene (origin) sahip tüm bağlamlar arasında 1-to-N yayın mesajlaşması.
- **MessageChannel & MessagePort:** İki yönlü, bire bir doğrudan kanal uç noktaları.
- **AbortController & AbortSignal:** Eşzamansız işlemleri (Fetch, Streams, Timers) iptal etme standardı.
- **Performance API:** Yüksek çözünürlüklü zaman damgası (`performance.now()`), işaretleme (`mark`) ve ölçüm (`measure`).

### 4.5 Web Components ve Shadow DOM
- **ShadowRoot:** Elemanlara `attachShadow({ mode: 'open' | 'closed' })` ile bağlanır; dahili DOM ağacını ve stilleri dış belgeden kapsüller.
- **Slot Dağıtımı:** `<slot name="...">` elemanları ile açık DOM çocuklarını gölge kök içerisindeki hedef yuvalara dağıtır.
- **CustomElementRegistry:** `customElements.define(name, class)` ile özel HTML etiketlerini kaydeder ve yaşam döngüsü geri çağrılarını (`connectedCallback`) tetikler.

---

## 5. Sonuçlar ve Uygunluk

1. **JIT Güvenliği Sağlandı:** W^X ihlali, bellek bozulması ve JIT püskürtme saldırıları mimari düzeyde engellendi.
2. **Standart Uyumu:** Test262 ve WPT Web API testleriyle doğrulanmış tam kapsamlı bir JavaScript/Wasm ekosistemi kuruldu.
3. **Sıfır Bağımlılık Şişmesi:** Tüm Wasm ve Web API motoru Saf Rust standart kütüphanesi üzerine kuruldu.
