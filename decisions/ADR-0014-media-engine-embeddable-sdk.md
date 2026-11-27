# ADR-0014: Medya Motoru ve Gömülebilir SDK (tulpar-embed / tulpar.h C-ABI) Mimarisi

- **Tarih:** 27 Kasım 2026
- **Durum:** Kabul Edildi (Accepted)
- **Kapsam:** Milestone M020 — Medya İşleme Hattı, A/V Senkronizasyonu, WebAudio, Gömülebilir C-ABI ve OSR
- **İlgili Modüller:** `tulpar-media`, `tulpar-embed`, `tulpar-browser`, `tulpar-paint`

---

## 1. Bağlam ve Problem Tanımı

Tulpar Engine'in bağımsız, tam donanımlı ve modern bir web motoru haline gelmesi için iki kritik yeteneğe ihtiyacı bulunmaktadır:
1. **Zengin Medya Yürütme Motoru (`tulpar-media`):**
   - Web üzerinde ses ve video (`<video>`, `<audio>`, WebAudio API) içeriklerinin çalıştırılabilmesi için konteyner ayrıştırıcılar (WebM/EBML, MP4/ISOBMFF, Ogg/WAV), codec çözücüler (VP9, AV1, Opus, FLAC, PCM), A/V saat senkronizasyonu ve otomatik oynatma (autoplay) izin denetimleri gereklidir.
   - Codec seçiminde patent ve telif hakkı riskleri (MPEG LA, Via Licensing / H.264, AAC patent havuzları) açıkça yönetilmeli; telifsiz ve açık standartlar (VP9, AV1, Opus) yerel olarak desteklenmeli, patentli formatlar işletim sistemi dekoderlerine şeffafça delege edilmelidir.
2. **Gömülebilir SDK ve Sabit C-ABI (`tulpar-embed` & `include/tulpar.h`):**
   - Motorun yalnızca bağımsız bir tarayıcı uygulaması olarak değil; masaüstü uygulamaları (Electron alternatifi), oyun motorları (HUD/UI katmanı), kiosklar ve yerel C/C++/Python/Rust uygulamaları içerisine gömülebilmesi (embedded webview) zorunludur.
   - Bu entegrasyon için kararlı, sürüm korumalı, opak tanıtıcılara (opaque handles) dayalı bir C-ABI ve ekran dışı çizim (Offscreen Rendering - OSR) yüzey tamponu yakalama mekanizması kurulmalıdır.

---

## 2. Mimari Kararlar

### 2.1 Medya İşleme Hattı ve Katman Ayrımı (`tulpar-media`)
Medya motoru birbirine gevşek bağlı 4 bağımsız katmandan oluşur:
1. **Konteyner Ayrıştırma (Demuxer):**
   - **WebM/EBML:** EBML başlığı, Track tanımları, Cluster ve Block elementlerini zaman damgalarıyla (PTS) ayrıştırır.
   - **MP4/ISOBMFF:** `ftyp`, `moov`, `mvhd`, `trak`, `mdia`, `minf`, `stbl`, `mdat` kutularını (box) ayrıştırır.
   - **Bozuk Veri Dayanıklılığı (Fuzzing Resilience):** Kesintili, bozuk veya negatif zaman damgalı girdilerde sıfır panik ile hata döndürür.
2. **Codec Çözümleme ve Lisans Politikası:**
   - **Birincil / Yerel Desteklenen Codec'ler (Royalty-Free):** VP8, VP9, AV1 (video), Opus, Vorbis, FLAC, PCM (audio).
   - **Ertelenmiş / Platform Delegasyonu (Patent-Encumbered):** H.264 (AVC) ve AAC; telif hakkı yükümlülükleri nedeniyle doğrudan dağıtılmayıp işletim sistemi yerel dekoderlerine (Media Foundation / VideoToolbox / VAAPI) devredilir veya ertelenir.
3. **A/V Saat Senkronizasyonu (`AudioVideoSyncEngine`):**
   - Ses saati (Audio Clock) ana referans saat (master clock) olarak kabul edilir.
   - Video kareleri kendi Sunum Zaman Damgalarına (PTS) göre audio clock ile karşılaştırılır.
   - **Sürüklenme Telafisi (Drift Compensation):**
     - Video sesten geride kalırsa (`drift < -20ms`): Kare atlanır (`FrameDrop`).
     - Video sesten ileride olursa (`drift > +20ms`): Mevcut kare bekletilir (`FrameRepeat`).
     - Hedef: Senkronizasyon sapmasını sürekli $\pm 15\text{ ms}$ sınırında tutmak.
4. **WebAudio API ve Ses Grafı Çizelgeleme:**
   - `AudioContext`: Ses döngüsü zaman yöneticisi ve örnekleme hızı (sample rate, varsayılan 44.1 kHz veya 48 kHz).
   - `AudioNode` Grafı: `OscillatorNode` (sinüs, kare, üçgen, testere dişi dalga üretimi), `GainNode` (ses şiddeti kontrolü), `AudioDestinationNode` (nihai çıkış tamponu mikseri).
5. **Otomatik Oynatma ve Kullanıcı Etkileşimi Politikası:**
   - Kullanıcı jesti (User Activation / Transient Gesture) olmaksızın sesli otomatik oynatma (`autoplay`) engellenir (`NotAllowedError`).
   - Sessiz (`muted`) videoların otomatik oynatılmasına koşulsuz izin verilir.

---

### 2.2 Gömülebilir SDK ve Sabit C-ABI (`tulpar-embed`)
1. **Sabit C-ABI ve Başlık Dosyası (`include/tulpar.h`):**
   - Tamamen C99 uyumlu, C++ dostu (`extern "C"`) arayüz.
   - Opak Tanıtıcılar (Opaque Pointers):
     - `tulpar_engine_t`: Motor yaşam döngüsü.
     - `tulpar_context_t`: Depolama, çerez, kullanıcı tercihi bağlamı.
     - `tulpar_webview_t`: Görsel tarayıcı penceresi / render bağlamı.
2. **FFI Sınır Güvenliği ve Sözleşmeleri:**
   - **Sıfır Panik Sızıntısı:** Tüm C-ABI fonksiyonları istisnasız `std::panic::catch_unwind` ile sarılır. Rust paniği asla FFI sınırını geçemez; panik durumunda `TULPAR_ERROR_PANIC` hata kodu döner.
   - **Rust Tipleri Gizliliği:** Hiçbir Rust tipi (`String`, `Vec`, `Result`, trait) C-ABI üzerinden doğrudan dışa açılmaz; temel C tipleri (`int32_t`, `uint32_t`, `const char*`, `void*`) ve opak işaretçiler kullanılır.
   - **Bellek Sahipliği ve Tahsis Sınırı:** SDK tarafından üretilen dizeler veya tamponlar yalnızca tahsis eden tarafın serbest bırakma fonksiyonu (`tulpar_string_free`, `tulpar_webview_destroy` vb.) ile serbest bırakılır.
3. **Offscreen Rendering (OSR) ve Dış Yüzey Entegrasyonu:**
   - `tulpar_webview_render_to_buffer`: Penceresiz (headless) veya oyun motoru içi kullanım için render edilmiş piksel tamponunu (BGRA/RGBA, 32-bit) ayrılmış bir C bellek tamponuna aktarır.
4. **Gezinme Geri Çağrıları (NavigationDelegate):**
   - `on_navigate_start`, `on_navigate_complete`, `on_title_change`, `on_render_frame` fonksiyon işaretçileriyle gömen uygulamaya (host) anlık durum bildirilir.

---

## 3. Uygunluk ve Kabul Ölçütleri

1. **Bellek Güvenliği:** `tulpar-media` 100% Safe Rust; `tulpar-embed` C-FFI katmanı ise katı `catch_unwind`, null pointer kontrolleri ve `tulpar_string_free` bellek tahliye güvenliğiyle korunur.
2. **Şeffaf Destek Matrisi:** Desteklenen ve ertelenen medya kodekleri release notlarında ve belgelerde şeffafça ilan edilir.
3. **Çalışan Entegrasyon Testi:** Hem Rust yerel API hem de C-ABI üzerinden bir webview oluşturup, DOM yükleyip, OSR piksel tamponuna render alan uçtan uca test çalıştırılır.
