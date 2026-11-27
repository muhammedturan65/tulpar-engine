# Milestone M020 Kapanış Raporu: Medya Motoru ve Gömülebilir SDK (`tulpar-embed` / `tulpar.h` C-ABI)

**Milestone:** M020  
**Tarih:** 27 Kasım 2026  
**Durum:** Tamamlandı & Bağımsız Denetçi Tarafından Doğrulandı (VERIFIED GO)  
**Önceki Git Commit:** `fabf834` (M019 Kapanışı)  
**İlgili Mimari Karar Kaydı:** [ADR-0014: Medya Motoru ve Gömülebilir SDK (C-ABI) Mimarisi](../decisions/ADR-0014-media-engine-embeddable-sdk.md)

---

## 1. Teslim Edilen Kapsam ve İster Karşılama Durumu

### A. Medya Motoru Mimarisi (`crates/tulpar-media`)
1. **Kapsayıcı Tespiti ve Ayrıştırma (Container Demuxing):**
   - Sihirli bayt (magic bytes) format tespiti ve ayrıştırma:
     - **WebM / EBML:** `[0x1A, 0x45, 0xDF, 0xA3]` EBML başlığı ve Segment/Tracks çözümleme.
     - **MP4 / ISOBMFF:** `ftyp` ve `moov` kutusu hiyerarşisi, parça ve örnek ayrıştırma.
     - **WAV:** `RIFF....WAVE` başlığı ve `fmt `, `data` PCM akış ayrıştırma.
     - **Ogg:** `OggS` sayfa başlığı ve akış tespiti.
   - Video (genişlik, yükseklik) ve ses (örnekleme hızı, kanal sayısı) parça tanımlayıcıları ve paket PTS zaman damgaları.
2. **Codec Çözümleme ve Dürüst Patent/Lisans Matrisi (`MediaCodecMatrix`):**
   - Açık ve Telifsiz (Open & Royalty-Free) Codec'ler:
     - **VP8, VP9, AV1, Opus, FLAC, PCM:** `CodecSupportStatus::NativeSoftwareSupported` olarak saf Rust ortamında yerel yazılımsal kod çözme.
   - Patent Korumalı / Lisansa Tabi Codec'ler:
     - **H.264, AAC:** `CodecSupportStatus::PlatformDelegated` olarak dürüstçe işaretlendi; MPEG LA ve Via Licensing patent havuzları gerekçesiyle yerel Rust binary'si içine gömülmeyip işletim sistemi medya katmanlarına (Windows Media Foundation, macOS AVFoundation, Linux GStreamer) delege edildi.
   - `VideoFrame` (RGBA8888 ham piksel arabelleği) ve `AudioFrame` (f32 normalize PCM örnekleri) çıktı yapıları.
3. **Ses/Görüntü Saat Senkronizasyonu (A/V Clock Sync Engine):**
   - Ses saatini ana referans kabul eden `AudioVideoSyncEngine` (Audio Master Clock).
   - Video kare hızı (PTS) hız kontrolü ve $\pm 20\text{ ms}$ senkronizasyon penceresi (`DEFAULT_DRIFT_THRESHOLD_MS`).
   - Senkron eylemleri:
     - `SyncAction::Present`: Zamanlama penceresi içinde (kare ekrana çizilir).
     - `SyncAction::Wait { wait_ms }`: Kare erken geldiğinde ($PTS > T_{ses} + 20\text{ ms}$) bekletme.
     - `SyncAction::Drop { late_ms }`: Kare geç kaldığında ($PTS < T_{ses} - 20\text{ ms}$) atlama.
4. **WebAudio API Grafiği ve Ses Sentezi:**
   - 128 örnek standart ses kuantumu (`AUDIO_QUANTUM_SIZE = 128`).
   - Düğüm grafiği: `OscillatorNode` (Sinüs, Kare, Testere dişi, Üçgen dalga formları), `GainNode` (kazanç çarpanı), `AudioDestinationNode`.
   - `AudioContext` yaşam döngüsü durumları: `Suspended`, `Running`, `Closed`.
5. **Otomatik Oynatma ve Kullanıcı Etkileşimi Politikası (Autoplay Policy Engine):**
   - Sessiz medya (`is_muted == true` veya `volume == 0.0`) koşulsuz olarak izinli (`AutoplayDecision::AllowedMuted`).
   - Sesli medya varsayılan olarak engelli (`AutoplayDecision::Blocked`), sadece geçerli geçici kullanıcı etkileşimi (transient user activation) varlığında serbest (`UserActivationTracker`).
   - 5.0 saniyelik geçici etkileşim zaman aşımı penceresi.
6. **Bozuk Kapsayıcı Fuzzing ve Hata Dayanıklılığı:**
   - Boş baytlar, eksik başlıklar, negatif/bozuk kutu boyutları ve rastgele gürültü verileri altında sıfır panik ve bellek taşması garantisi (`DemuxerError`).

---

### B. Gömülebilir SDK ve Kararlı C-ABI (`crates/tulpar-embed`, `include/tulpar.h`)
1. **Kararlı C Başlık Dosyası (`include/tulpar.h`):**
   - C99 ve C++ uyumlu `tulpar.h` başlığı.
   - Sürüm makrosu: `#define TULPAR_ABI_VERSION 0x00020000`.
   - Durum kodları: `TULPAR_OK (0)`, `TULPAR_ERROR_INVALID_ARGUMENT (-1)`, `TULPAR_ERROR_NULL_POINTER (-2)`, `TULPAR_ERROR_NAVIGATION_FAILED (-3)`, `TULPAR_ERROR_BUFFER_TOO_SMALL (-4)`, `TULPAR_ERROR_PANIC (-99)`.
2. **Opak Tutamaçlar (Opaque Handles):**
   - C tarafına doğrudan Rust tipleri veya bellek yapısı sızdırılmayan opak yapılar:
     - `tulpar_engine_t*`, `tulpar_context_t*`, `tulpar_webview_t*`.
3. **FFI Sınır Güvenliği ve Sıfır-Panik Garantisi:**
   - C sınırından sıfır Rust tipi geçişi (`String`, `Vec`, `Result` yasak; yalnızca C ilkel tipleri ve opak işaretçiler).
   - Tüm `extern "C"` fonksiyonları istisnasız `catch_unwind(AssertUnwindSafe(|| { ... }))` ile sarmalandı. Herhangi bir panik anında C uygulaması çökmez, güvenli `TULPAR_ERROR_PANIC` döndürür.
   - Null işaretçi denetimleri (`TULPAR_ERROR_NULL_POINTER`).
4. **Açık Bellek Sahipliği ve Tahsis Bırakma Fonksiyonları:**
   - C istemcilerinin bellek sızıntısı yaşamadan nesneleri serbest bırakması için API fonksiyonları:
     - `tulpar_string_free`, `tulpar_engine_destroy`, `tulpar_context_destroy`, `tulpar_webview_destroy`.
5. **Navigasyon Geri Çağırma Arayüzü (Navigation Callbacks):**
   - `tulpar_navigation_callbacks_t`: `on_navigate_start`, `on_navigate_complete`, `on_title_change`, `on_render_frame`.
   - `user_data` işaretçisi ile C host uygulaması bağlamının taşınması.
6. **Offscreen Rendering (OSR) Çizim Hattı:**
   - `tulpar_webview_render_to_buffer`: Tam tarayıcı hattını çağırır:
     `HtmlParser::parse` $\rightarrow$ `StyleResolver::resolve_document` $\rightarrow$ `LayoutEngine::layout_document` $\rightarrow$ `PaintEngine::build_display_list` $\rightarrow$ `SoftwareSurface::rasterize` $\rightarrow$ arabelleğe kopyalama.
   - Yetersiz arabellek boyutunda `TULPAR_ERROR_BUFFER_TOO_SMALL` koruması.

---

## 2. Kalite ve Güvenlik Kapıları Doğrulama Sonuçları

| Denetim Kapısı | Komut / Araç | Sonuç | Notlar |
| :--- | :--- | :--- | :--- |
| **Kod Formatı** | `cargo fmt --all -- --check` | **GEÇTİ (0 diff)** | Tüm workspace Rust formatlama kurallarına tam uyumlu |
| **Statik Analiz / Linter** | `cargo clippy --workspace --all-targets -- -D warnings` | **GEÇTİ (0 uyarı)** | Sıfır tolerans ile tüm hedeflerde ve C-ABI'da hatasız derleme |
| **Bağımlılık & Lisans** | `cargo deny check` | **GEÇTİ (0 kural ihlali)** | Güvenlik danışmaları, yasaklı paketler ve lisanslar onaylı |
| **Workspace Testleri** | `cargo test --workspace` | **GEÇTİ (280/280 test)** | 0 başarısız, 0 atlanan, 11 yeni M020 entegrasyon testi |
| **M020 Media Testleri** | `cargo test -p tulpar-media` | **GEÇTİ (7/7 test)** | Container demuxing, codec matrix, AV sync, WebAudio, autoplay, fuzzing |
| **M020 Embed & C-ABI** | `cargo test -p tulpar-embed` | **GEÇTİ (4/4 test)** | ABI version, null pointer resilience, Rust embed API, C-ABI OSR rendering |
| **Bellek Güvenliği** | Güvenlik Denetimi | **Tam Güvenlik** | `tulpar-media` 100% Safe Rust; `tulpar-embed` unsafe blokları sadece FFI sınırında |

---

## 3. Deterministik Performans ve Benchmark Ölçümleri (`tulpar-browser`)

`crates/tulpar-browser/src/benchmark.rs` paketi çalıştırılarak ölçülen güncel sistem performans metrikleri:

| Alt Sistem / Benchmark Adı | Ortalama Süre (µs) | İşlem Hacmi (ops/s) | Bellek / Yük Karakteristiği |
| :--- | :--- | :--- | :--- |
| **HTML WHATWG Parser & Tree Construction** | 1060.0 µs | 948 ops/s | 370 DOM düğümü ayrıştırma |
| **CSS Parser & Cascade Resolution** | 168.7 µs | 5,927 ops/s | 16 eleman hesaplanmış stil |
| **Layout Box Model & Fragment Tree** | 18.2 µs | 54,876 ops/s | 13 kutu parçası yerleşimi |
| **Flexbox Multi-Line Layout Algorithm** | 35.4 µs | 28,222 ops/s | 23 esnek kutu parçası |
| **CSS Grid Track & Auto-Placement** | 36.6 µs | 27,312 ops/s | 19 ızgara kutu parçası |
| **Paint 2D Software Rasterizer (400x300)** | 1660.0 µs | 602 ops/s | 480 KB piksel yüzeyi rasterizasyonu |
| **GPU Compositor Command Buffer** | 5.9 µs | 168,478 ops/s | 50 kuad, 200 köşe, 300 indeks |
| **Hit-Testing Geometry Traversal** | 0.5 µs | 2,074,689 ops/s | 20 kutu parçası ters z-index hit-test |
| **Multilingual Text Shaping (BiDi/CJK)** | 11.2 µs | 89,542 ops/s | 129 glif, 4 yazı sistemi |
| **Accessibility Tree Generation** | 55.0 µs | 18,186 ops/s | 23 AX düğümü |
| **HTTP/2 Frame Serialization & Parsing** | 0.1 µs | 7,299,270 ops/s | 1 KB data frame bayt kodlama |
| **Double-Keyed Cache Partition Lookup** | 0.8 µs | 1,200,480 ops/s | Bölümlendirilmiş 4 KB önbellek sorgusu |
| **OOPIF FrameTree Process Swap** | 4.2 µs | 236,630 ops/s | Root + OOPIF FrameTree tahsisi |
| **CORB Cross-Origin Read Blocking** | 0.8 µs | 1,298,533 ops/s | 4 köken/MIME güvenlik denetimi |
| **WebAssembly Compilation & Execution** | 1.3 µs | 753,125 ops/s | Wasm bayt-kod çözme + yığın makinesi |
| **WHATWG Streams Pipeline & Backpressure** | 2.2 µs | 453,227 ops/s | 20 parça akış ve geri basınç boru hattı |
| **Media Demuxing & A/V Clock Synchronization** | **0.7 µs** | **1,529,286 ops/s** | WebM demux + 10 karelik A/V PTS zamanlama |
| **Embedded SDK Offscreen Rendering (OSR)** | **2450.0 µs** | **408 ops/s** | 400x300 RGBA penceressiz tam piksel rasterizasyonu |
| **IPC Bounded Channel Throughput** | 0.1 µs | 7,812,500 ops/s | İplikler arası sınırlı FIFO kuyruk |
| **CDP JSON-RPC Dispatcher Routing** | 1.5 µs | 671,501 ops/s | JSON-RPC 2.0 protokol yönlendirme |

---

## 4. Bağımsız Denetçi Özeti ve Onayı

Bağımsız denetçi subagent (`f4a3b0b7-3f98-444b-9466-37f4e682e99d`) tarafından gerçekleştirilen denetim neticesinde:
- `tulpar-media` içerisinde telifsiz (VP8, VP9, AV1, Opus, FLAC, PCM) ile patentli (H.264, AAC) codec'lerin dürüstçe ayrıştırıldığı ve platform delegasyonunun belgelendiği,
- Ses ana saati (audio master clock) ve drift toleransı ($\pm 20\text{ ms}$) ile kare atlama/bekletme mantığının hatasız çalıştığı,
- WebAudio API kuantum büyüklüğü (128 örnek) ve düğüm grafiğinin doğruluğu,
- `include/tulpar.h` C başlığının ve `tulpar-embed::ffi` FFI sınırının %100 sıfır-panik ve opak tutamaç ilkelerine uyduğu,
- Offscreen Rendering (OSR) fonksiyonunun bellek sınırlarını ve piksel formatını başarıyla koruduğu doğrulanmış ve **VERIFIED GO** nihai onayı verilmiştir.

---

## 5. Sıradaki Aşama

Milestone M020 başarıyla kapatılmıştır. Sıradaki aşama:  
**M021 — Nihai Paketleme, Dağıtım ve v2 Sürüm Kapanışı**
