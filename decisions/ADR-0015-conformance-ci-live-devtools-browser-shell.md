# ADR-0015: WPT/Test262 CI Otomasyonu, Canlı CDP DevTools ve Tarayıcı Kabuğu Mimarisi

- **Durum:** Kabul Edildi (Accepted)
- **Tarih:** 2026-11-27
- **Karar Vericiler:** Tulpar Engine Architecture Team & Engineering Leads
- **İlgili Milestone:** M021 (`Tulpar-Engine-v2/milestones/21-M021.md`)

---

## 1. Bağlam ve Problem Tanımı

Tulpar Engine v2; M014-M020 aşamalarında modern grafik boru hattı, CSS layout (Flexbox/Grid), tipografi/erişilebilirlik, HTTP/2-3 ağ altyapısı, çoklu işlem site izolasyonu, WebAssembly MVP ve medya motorunu başarıyla tamamlamıştır.

M021 aşamasında motorun endüstri standardı bir tarayıcıya dönüşmesi için üç kritik eksiklik giderilmelidir:
1. **Sürekli Uyumluluk ve Gerileme Önleme (Conformance CI):** Web Platform Tests (WPT) ve Test262 testlerinin sabitlenmiş SHA ile CI hatlarına bağlanması, gerileme kapısı (regression gate), kararsız (flaky) test karantinası ve En Popüler 1000 site (Top-1000) için etik ve izole test protokolü.
2. **Canlı DevTools Protokolü (CDP) & Performans İzleme:** Gerçek WebSocket CDP taşıma katmanı, canlı DOM/CSS teftiş ve düzenleme, çalışma zamanı konsolu/kesme noktaları, hassas veri maskelemeli ağ şelalesi (network waterfall) ve alev grafiği (flamegraph) üreten performans izleme (Tracing domain).
3. **Gerçek Tarayıcı Kabuğu (Browser Shell):** Çoklu sekme/pencere gezintisi, yer imleri, oturum geçmişi, güvenli indirme yöneticisi (MIME denetimli), çoklu profil ve geçici bellek-içi Gizli Mod (Incognito), şifrelenmiş parola kasası, eklenti (Manifest v3) altyapısı, imzalı ve geri alma (rollback) korumalı otomatik güncelleme ve çökme kurtarma (session recovery).
4. **Sürekli Bulanıklaştırma (Continuous Fuzzing):** HTML, CSS, SVG, resim, font, IPC, URL ve ağ ayrıştırıcıları için korpus yönetimi, çökme tekilleştirme ve küçültme (minimization) içeren fuzzing altyapısı.

---

## 2. Mimari Kararlar ve Tasarım

### A. Conformance CI ve Test Otomasyonu
1. **WPT & Test262 Yönetimi:**
   - Her çalıştırmada sabit upstream commit SHA'sı (`pinned_sha`) kaydedilir.
   - Per-PR smoke alt kümesi hızlı geribildirim sağlarken, gecelik (nightly) geniş suite kapsamlı doğrulama yapar.
   - **Gerileme Kapısı (Regression Gate):** Önceden geçen hiçbir testin başarısızlığa uğramasına izin verilmez (merge engellenir).
   - **Karantina Politikası (Flaky Quarantine):** Zaman aşımı veya kararsızlık gösteren testler asla gizlice silinmez; zorunlu sahip (`owner`), son geçerlilik tarihi (`expiry`) ve hata takip kimliği (`bug_id`) ile karantinaya alınır.
2. **Top-1000 Site Uyumluluk Protokolü:**
   - Sürümlendirilmiş site listesi (`top1000_v1.json`).
   - Etik ilke: Gerçek kullanıcı kimlik bilgisi (credential) veya kişisel veri kullanılmaz; robots.txt ve hız sınırlarına riayet edilir.
   - Her gezinme geçici ve izole profil ortamında gerçekleştirilir; ekran görüntüsü, ağ akışı ve konsol günlükleri hata teşhisi için kaydedilir.

### B. Canlı CDP DevTools Mimarisi
1. **Taşıma Katmanı:**
   - JSON-RPC 2.0 spesifikasyonuna tam uyumlu WebSocket taşıma katmanı (`CdpWebSocketTransport`).
   - Çoklu hedef ve oturum (Target & Session) ayrımı ve `sessionId` yönlendirmesi.
2. **Canlı Teftiş ve Düzenleme:**
   - `DOM.setAttributeValue`, `DOM.removeNode`, `DOM.querySelector` ile canlı DOM manipülasyonu.
   - `CSS.setStyleTexts`, `CSS.getComputedStyleForNode` ile canlı stil güncellemeleri.
3. **Ağ Şelalesi ve Güvenlik Maskelemesi (Redaction):**
   - `Network.requestWillBeSent` ve `Network.responseReceived` olaylarında `Authorization`, `Cookie`, `Set-Cookie`, `X-API-Key` gibi hassas başlık değerleri otomatik olarak `[REDACTED]` ile filtrelenir.
4. **Performans İzleme (Tracing Domain & Flamegraph):**
   - Chrome Trace Event Format uyumlu olay akışı (Phase: `B` başla, `E` bitir, `X` tam süre, `I` anlık).
   - CPU profilleme ve alev grafiği (flamegraph) dışa aktarımı.

### C. Tarayıcı Kabuğu (Browser Shell)
1. **Sekme ve Oturum Yönetimi:**
   - `TabStrip`, `WindowManager`, `HistoryManager` ve `BookmarksManager`.
2. **İndirme Yöneticisi ve Güvenlik:**
   - Güvenli indirme politikası (`SafeDownloadPolicy`): Çalıştırılabilir dosya uzantıları (`.exe`, `.bat`, `.ps1`, `.scr`) indirilmeden önce kullanıcı onayı ve risk uyarısı zorunludur; içerik tipi (MIME) başlıkla uyuşmadığında engellenir.
3. **Çoklu Profil ve Gizli Mod (Incognito):**
   - Her kullanıcı profili ayrı disk dizinine sahiptir (`ProfileManager`).
   - Gizli mod oturumu (`IncognitoSession`): Kesinlikle diske yazmaz; bellek içi (in-memory) SQLite depolama ve izole çerez kavanozu kullanır. Oturum kapatıldığında tüm veriler bellekten silinir.
4. **Parola Yöneticisi ve Otomatik Doldurma:**
   - Kimlik bilgileri diskte açık metin tutulmaz; işletim sistemi güvenli depolama katmanı / AES-256-GCM ile şifrelenir.
   - Otomatik doldurma için köken (origin) doğrulaması ve kullanıcı onayı şarttır.
5. **İmzalı Güncelleme ve Geri Alma (Rollback Safety):**
   - Güncelleme paketleri Ed25519 kriptografik imzası ile doğrulanır.
   - A/B kök bölüm mantığı ile güncelleme başarısız olursa önceki kararlı sürüme otomatik geri dönülür.
6. **Çökme Kurtarma (Crash Recovery):**
   - Periyodik oturum anlık görüntüsü (`SessionRecoveryManager`). Beklenmeyen kapanmalarda önceki sekme ve geçmiş listesi kullanıcıya kurtarma seçeneği olarak sunulur.

---

## 3. Doğrulama ve Kabul Kriterleri

1. **WPT / Test262 CI Çıktıları:** Deterministik raporlama ve gerileme önleme kapısı.
2. **Uçtan Uca CDP Doğrulaması:** Canlı DOM/CSS düzenleme, Tracing ve maskelenmiş Ağ olayları.
3. **Gerçek Fonksiyonlu Kabuk:** Sahte/stub butonlar olmadan çalışan indirme, profil, yer imi, geçmiş, parola ve güncelleme mantığı.
4. **Çoklu Profil İzolasyonu:** Normal profil ile Gizli mod arasında çerez ve depolama sızıntısı olmadığını kanıtlayan testler.
5. **Kalite Kapıları:** `cargo fmt`, `cargo clippy -D warnings`, `cargo deny check`, `cargo test --workspace`.
