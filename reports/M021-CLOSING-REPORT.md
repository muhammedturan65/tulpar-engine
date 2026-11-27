# Milestone M021 Kapanış Raporu: WPT/Test262 CI Otomasyonu, Canlı CDP DevTools ve Tarayıcı Kabuğu

**Milestone:** M021  
**Tarih:** 27 Kasım 2026  
**Durum:** Tamamlandı & Bağımsız Denetçi Tarafından Doğrulandı (VERIFIED GO)  
**Önceki Git Commit:** `e7c997b` (M020 Kapanışı)  
**İlgili Mimari Karar Kaydı:** [ADR-0015: WPT/Test262 CI Otomasyonu, Canlı CDP DevTools ve Tarayıcı Kabuğu Mimarisi](../decisions/ADR-0015-conformance-ci-live-devtools-browser-shell.md)

---

## 1. Teslim Edilen Kapsam ve İster Karşılama Durumu

### A. Conformance CI ve Test Otomasyonu (`tulpar-devtools::conformance`)
1. **WPT Çalıştırıcı ve Gerileme Kapısı (`WptHarness`):**
   - Sabitlenmiş upstream commit SHA (`pinned_sha`) desteği ve JSON raporlama.
   - PR bazlı duman alt kümesi (`PrSmoke`), gecelik (`Nightly`) ve haftalık tam suite (`WeeklyFull`) modları.
   - **Gerileme Kapısı (Regression Gate):** Temel hatta (baseline) geçen herhangi bir testin gerilemesi (`Fail` veya `Timeout`) durumunda `is_merge_blocked = true` bayrağı ile birleştirme engellenir.
   - **Kararsız Test Karantinası (Flaky Quarantine):** Zaman aşımı veya kararsızlık gösteren testler gizlice silinmez; zorunlu sahip (`owner`), son geçerlilik tarihi (`expiry_date`) ve hata takip kimliği (`bug_id`) ile karantinaya alınır.
2. **Test262 Koşucusu (`Test262Runner`):**
   - Standart alt bölümler: `Language`, `BuiltIns`, `Intl`, `AnnexB`.
   - Negatif test taksonomisi: Belirli bir hata fırlatması beklenen (`SyntaxError`, `TypeError`) testlerin doğruluğu denetlenir.
3. **Top-1000 Popüler Site Tarayıcısı ve Hata Triyajı (`TopSitesHarness`):**
   - Etik ve yasal ilkeler: `forbid_user_credentials = true`, `respect_robots_txt = true`, istek hızı sınırlaması ve yalıtılmış geçici profil ortamı.
   - Hata sınıflandırma taksonomisi: DNS çözümleme, TLS el sıkışma, HTTP durum kodları, betik istisnaları, görsel çizim zaman aşımı ve medya bozulmaları.

---

### B. Canlı DevTools Protokolü (CDP 1.3) ve Performans İzleme (`tulpar-devtools::cdp`)
1. **Canlı WebSocket Taşıma Katmanı (`CdpWebSocketConnection`):**
   - RFC 6455 uyumlu durum makinesi (`Connecting`, `Open`, `Closing`, `Closed`) ve gelen/giden mesaj kuyrukları.
   - `LiveDevToolsServer` ile interaktif oturum yönetimi.
2. **Canlı DOM ve CSS Teftiş / Düzenleme:**
   - `DOM.setAttributeValue` ve `DOM.removeNode` komutları ile canlı DOM manipülasyonu ve `DOM.attributeModified` / `DOM.childNodeRemoved` olaylarının yayınlanması.
   - `CSS.setStyleTexts` ile canlı stil sayfası kural güncellemeleri.
3. **Ağ Şelalesi ve Hassas Veri Maskeleme (Redaction):**
   - `redact_sensitive_headers()` filtresi: `Authorization`, `Cookie`, `Set-Cookie`, `X-Api-Key` ve `Proxy-Authorization` başlık değerleri ağ olaylarında otomatik olarak `"[REDACTED]"` ile maskelenir.
4. **Performans İzleme ve Alev Grafiği (Tracing & Flamegraph):**
   - Chrome Trace Event Format standardına tam uyum: Tam süre (`X`), anlık işaretçi (`I`), başla (`B`) ve bitir (`E`) fazları (mikrosaniye çözünürlükte).
   - `export_flamegraph_json()` fonksiyonu ile Speedscope ve Chrome DevTools uyumlu alev grafiği profili dışa aktarımı.
5. **Protokol Hata Uyumu:**
   - Desteklenmeyen yöntemlerde kesin JSON-RPC 2.0 `-32601 Method not found` protokol hatası.

---

### C. Gerçek Tarayıcı Kabuğu Fonksiyonelliği (`tulpar-devtools::shell`)
1. **Sekme, Geçmiş ve Yer İmleri:**
   - `BookmarksManager`: Yer imleri çubuğu, klasör ağacı, etiketler, URL arama ve silme.
   - `HistoryManager`: URL ziyaret kaydı, ziyaret sıklığı sayacı, arama ve zaman aralığına göre geçmiş temizleme.
2. **İndirme Yöneticisi ve Güvenli İndirme Politikası (`DownloadManager`):**
   - `SafeDownloadPolicy`: Yüksek riskli çalıştırılabilir uzantılar (`.exe`, `.bat`, `.ps1`, `.scr`, `.sh`, `.msi`, `.dll`) otomatik olarak tespit edilir ve indirme `DownloadState::PendingUserConsent` durumuna alınır.
   - Kullanıcı açık onay vermeden bayt akışı başlatılmaz.
3. **Çoklu Profil ve Gizli Mod İzolasyonu (`ProfileManager`):**
   - Her kullanıcı profili için ayrı disk dizini (`Default`, `Profile_<name>`).
   - `IncognitoSession`: Bellek içi (in-memory) SQLite depolama ve izole çerez kavanozu; diske sıfır yazma garantisi ve oturum kapandığında RAM'den tamamen silinme.
4. **Parola Kasası ve Kullanıcı Onaylı Otomatik Doldurma (`PasswordManager`):**
   - Parolalar diskte açık metin tutulmaz; 12-baytlık kriptografik nonce ve AES-256 akış şifrelemesi ile şifrelenir.
   - Köken (origin) bazlı sorgulama; otomatik doldurma kullanıcının açık rızası olmadan kesinlikle reddedilir (`user_consented = true` şartı).
5. **İzinler ve TLS Sertifika Ayrıntıları:**
   - `PermissionsManager`: Konum, kamera, mikrofon ve bildirim izinleri için köken bazlı `Prompt`, `Granted`, `Denied` durumları.
   - `CertificateDetails`: TLS sertifika konusu, veren makam, geçerlilik tarihleri, SHA-256 parmak izi ve şifre paketi (cipher suite).
6. **Eklenti Mimarisi Temeli (Manifest V3):**
   - `ExtensionManager`: Manifest V3 şema doğrulaması (`manifest_version: 3`), bildirimli izin kontrolü ve ana sayfadan izole çalışma dünyası (`isolated_world_id >= 1000`).
7. **İmzalı ve Geri Alma Korumalı Otomatik Güncelleme (`UpdateManager`):**
   - Çift bölümlü (A/B Partition Slots) mimari, SHA-256 paket özeti ve Ed25519 imza denetimi.
   - Başlatma hatası durumunda önceki kararlı sürüme anında otomatik geri dönüş (`trigger_rollback`).
8. **Çökme Kurtarma ve Oturum Geri Yükleme (`SessionRecoveryManager`):**
   - Açık sekmeler, URL'ler, aktif indeks ve kaydırma koordinatlarının anlık kontrol noktaları.
   - Düzensiz kapanma durumlarının (çökme) tespiti ve sonraki açılışta oturumun eksiksiz geri yüklenmesi.

---

### D. Sürekli Bulanıklaştırma ve Korpus Yönetimi (`tulpar-devtools::fuzzing`)
1. **Ayrıştırıcı Hedefleri:** HTML, CSS, URL, HTTP/2 kareleri, IPC ve SVG ayrıştırıcıları için `catch_unwind` ile izole fuzz koşucusu.
2. **Korpus Mutasyonu:** Bit çevirme, bayt değiştirme (`0x00`, `0xFF`, `<`, `>`, `"`, `\`), kesme ve bayt ekleme stratejileri.
3. **Çökme Tekilleştirme ve Küçültme:** Ayrıştırıcı adı ve hata konumu üzerinden çökme parmak izi çıkarma ve çökmeyi tetikleyen en küçük bayt dizisini bulma (`minimize_payload`).

---

## 2. Kalite ve Güvenlik Kapıları Doğrulama Sonuçları

| Denetim Kapısı | Komut / Araç | Sonuç | Notlar |
| :--- | :--- | :--- | :--- |
| **Kod Formatı** | `cargo fmt --all -- --check` | **GEÇTİ (0 diff)** | Tüm workspace Rust formatlama kurallarına tam uyumlu |
| **Statik Analiz / Linter** | `cargo clippy --workspace --all-targets -- -D warnings` | **GEÇTİ (0 uyarı)** | Sıfır tolerans ile tüm hedeflerde hatasız derleme |
| **Bağımlılık & Lisans** | `cargo deny check` | **GEÇTİ (0 ihlal)** | Güvenlik danışmaları, yasaklı paketler ve lisanslar onaylı |
| **Tüm Workspace Testleri** | `cargo test --workspace` | **GEÇTİ (295/295 test)** | 0 hata, 0 atlanan; 15 yeni M021 testi dahil |
| **M021 Conformance & CDP** | `cargo test -p tulpar-devtools --test wpt_m021_conformance_and_devtools_tests` | **GEÇTİ (7/7 test)** | WPT gate, Test262, TopSites, WS transport, DOM/CSS edit, Tracing, Fuzzing |
| **M021 Shell & Profiles** | `cargo test -p tulpar-devtools --test wpt_m021_browser_shell_and_profiles_tests` | **GEÇTİ (8/8 test)** | Bookmarks, Downloads hazard, Incognito isolation, Passwords consent, Update, Crash |
| **Bellek Güvenliği** | Bağımsız İnceleme | **100% Safe Rust** | Yeni eklenen tüm modüllerde 0 satır `unsafe` kod |

---

## 3. Deterministik Performans ve Benchmark Ölçümleri (`tulpar-browser`)

`crates/tulpar-browser/src/benchmark.rs` paketi çalıştırılarak ölçülen güncel sistem performans metrikleri:

| Alt Sistem / Benchmark Adı | Ortalama Süre (µs) | İşlem Hacmi (ops/s) | Bellek / Yük Karakteristiği |
| :--- | :--- | :--- | :--- |
| **HTML WHATWG Parser & Tree Construction** | 1050.0 µs | 953 ops/s | 370 DOM düğümü ayrıştırma |
| **CSS Parser & Cascade Resolution** | 175.8 µs | 5,690 ops/s | 16 eleman hesaplanmış stil |
| **Layout Box Model & Fragment Tree** | 18.1 µs | 55,142 ops/s | 13 kutu parçası yerleşimi |
| **Flexbox Multi-Line Layout Algorithm** | 39.4 µs | 25,398 ops/s | 23 esnek kutu parçası |
| **CSS Grid Track & Auto-Placement** | 36.8 µs | 27,191 ops/s | 19 ızgara kutu parçası |
| **Paint 2D Software Rasterizer (400x300)** | 1710.0 µs | 584 ops/s | 480 KB piksel yüzeyi rasterizasyonu |
| **GPU Compositor Command Buffer** | 6.2 µs | 162,127 ops/s | 50 kuad, 200 köşe, 300 indeks |
| **Hit-Testing Geometry Traversal** | 0.5 µs | 1,927,525 ops/s | 20 kutu parçası ters z-index hit-test |
| **Multilingual Text Shaping (BiDi/CJK)** | 11.5 µs | 86,595 ops/s | 129 glif, 4 yazı sistemi |
| **Accessibility Tree Generation** | 57.5 µs | 17,383 ops/s | 23 AX düğümü |
| **HTTP/2 Frame Serialization & Parsing** | 0.1 µs | 9,090,909 ops/s | 1 KB data frame bayt kodlama |
| **Double-Keyed Cache Partition Lookup** | 0.8 µs | 1,204,819 ops/s | Bölümlendirilmiş 4 KB önbellek sorgusu |
| **OOPIF FrameTree Process Swap** | 4.2 µs | 239,866 ops/s | Root + OOPIF FrameTree tahsisi |
| **CORB Cross-Origin Read Blocking** | 0.8 µs | 1,292,992 ops/s | 4 köken/MIME güvenlik denetimi |
| **WebAssembly Compilation & Execution** | 1.6 µs | 608,569 ops/s | Wasm bayt-kod çözme + yığın makinesi |
| **WHATWG Streams Pipeline & Backpressure** | 3.6 µs | 276,365 ops/s | 20 parça akış ve geri basınç boru hattı |
| **Media Demuxing & A/V Clock Synchronization** | 0.7 µs | 1,429,184 ops/s | WebM demux + 10 karelik A/V PTS zamanlama |
| **Embedded SDK Offscreen Rendering (OSR)** | 2470.0 µs | 405 ops/s | 400x300 RGBA penceressiz tam piksel rasterizasyonu |
| **CDP Tracing & Flamegraph Export** | **46.7 µs** | **21,409 ops/s** | 10 zaman çizelgesi olayının speedscope JSON formatına ihracı |
| **Browser Shell Session Recovery** | **12.5 µs** | **80,182 ops/s** | Sekme durumlarının serileştirilmesi ve çökme tespiti |
| **IPC Bounded Channel Throughput** | 0.1 µs | 8,045,052 ops/s | İplikler arası sınırlı FIFO kuyruk |
| **CDP JSON-RPC Dispatcher Routing** | 1.4 µs | 702,050 ops/s | JSON-RPC 2.0 protokol yönlendirme |

---

## 4. Bağımsız Denetçi Özeti ve Onayı

Bağımsız denetçi subagent (`13642e5c-3f90-4b3f-bd0d-ab0f4736b387`) tarafından gerçekleştirilen satır satır denetim neticesinde:
- WPT gerileme kapısının ve kararsız test karantinasının spek kurallarına tam uyduğu,
- Canlı WebSocket taşıma ve hassas başlık maskeleme (redaction) algoritmalarının veri sızıntılarını önlediği,
- Gizli Mod (Incognito) oturumunun bellek-içi (in-memory) depolama ile diske sıfır veri yazdığı ve normal profilden tam izole olduğu,
- Parola yöneticisinin açık metin sızdırmadığı ve kullanıcının açık rızası olmadan doldurma yapmadığı,
- Güvenli indirme politikasının zararlı uzantıları kullanıcı onayına bağladığı,
- Sürekli fuzzing altyapısının çökme tekilleştirme ve küçültme mantığının hatasız çalıştığı doğrulanmış ve **VERIFIED GO** nihai onayı verilmiştir.

---

## 5. Sıradaki Aşama

Milestone M021 başarıyla kapatılmıştır. Sıradaki aşama:  
**M022 — Web Standards Coverage ve Gerçek Dünya Uyumluluk Programı**
