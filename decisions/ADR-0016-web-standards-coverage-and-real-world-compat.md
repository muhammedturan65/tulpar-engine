# ADR-0016: Web Standartları Kapsamı, Uyumluluk Triyajı ve Gerçek Dünya Uyumluluk Programı

- **Durum:** Kabul Edildi (Accepted)
- **Tarih:** 2026-11-27
- **Karar Vericiler:** Tulpar Engine Architecture Team & Engineering Leads
- **İlgili Milestone:** M022 (`Tulpar-Engine-v2/milestones/22-M022.md`)

---

## 1. Bağlam ve Problem Tanımı

Tulpar Engine v2; grafik kompozitörü, modern CSS layout, tipografi, ağ katmanı, çoklu işlem site izolasyonu, WebAssembly, medya motoru ve canlı DevTools/kabuk altyapısını başarıyla tamamlamıştır.

Bununla birlikte, modern web standartları yaşayan standartlardır (Living Standards). Sadece kod yazmak ve anlık testleri geçmek yeterli değildir. Chromium, Gecko ve WebKit ile ölçülebilir rekabet edebilmek için:
1. **Şeffaf Standart Kapsam Matrisi (Feature/Spec Matrix):** HTML, DOM, CSS, Fetch, URL, Encoding, Storage, Workers, WebSocket, Canvas, WebGL/WebGPU, Accessibility ve Media standartları için spesifikasyon bağlantıları, bölüm referansları, uygulama sahipleri, bilinen sapmalar (known deviations) ve güvenlik notları dürüstçe belgelenmelidir.
2. **WPT Triyaj Gösterge Paneli & Interop Hata Takibi:** WPT başarısızlıklarının kaynağı (Upstream gerilemesi, Motor hatası, Harness sorunu, Beklenen başarısızlık) kesin olarak sınıflandırılmalı, diğer motorların açık hata kayıtlarından ders çıkarılmalı (kod kopyalamaksızın) ve her hatanın sahibi atanmalıdır.
3. **Gerçek Dünya Uyumluluk Programı:** Sadece popülerlik değil, temsili kategorilere (Arama, Sosyal, Medya, E-Ticaret, Geliştirici, Üretkenlik/Belgeler, Kamu/Bankacılık) göre test yapılmalı; yerel ayar (`en-US`, `tr-TR`), zaman dilimi (`UTC`, `Europe/Istanbul`) ve DPR (1.0, 2.0) kontrol edilerek tekrarlanabilir temiz profillerle ekran görüntüsü özeti, ağ şelalesi ve DOM anlık görüntüleri üretilmelidir.
4. **Web Uyumluluk Quirks ve Vendor Prefix Politikası:** Yaygın web sitelerinin çökmesini önlemek için dar kapsamlı, iyi belgelenmiş quirks modu (`document.all`, body height %100) ve `-webkit-` önek standart eşleme mekanizması işletilmelidir.
5. **Standart Değişim Takibi:** WHATWG, W3C ve TC39 güncellemeleri aylık triyaj kuyruğunda izlenmeli ve motorun güncelliği korunmalıdır.

---

## 2. Mimari Kararlar ve Tasarım

### A. Standart Kapsam ve Kabiliyet Matrisi (`StandardsMatrix`)
- Her standart girdisi (`SpecCapabilityEntry`) şu alanları içerir:
  - `standard_domain`: HTML, DOM, CSS, Fetch, URL, Encoding, Storage, Workers, WebSocket, Canvas, WebGL/WebGPU, Accessibility, Media.
  - `feature_name`: Standardın veya API'nin kesin adı.
  - `spec_url` & `spec_section`: W3C/WHATWG/TC39 resmi spesifikasyon referansı.
  - `implementation_owner`: Crate ve modül sahipliği.
  - `support_status`: `ImplementedVerified`, `Partial`, `Experimental`, `Unsupported`.
  - `test_identifiers`: İlgili WPT ve birim test kimlikleri.
  - `known_deviations`: Spesifikasyondan bilinen küçük ayrışmalar veya ertelenmiş kısımlar.
  - `security_notes`: Güvenlik sınırları ve sandbox kısıtlamaları.

### B. WPT Triyaj Gösterge Paneli ve Interop Hata Takibi (`WptTriageDashboard`)
- WPT test başarısızlıkları 4 kesin kategoriye ayrılır:
  1. `UpstreamRegression`: WPT upstream deposundaki hatalı veya tartışmalı test değişimi.
  2. `EngineBug`: Tulpar motorundaki gerçek uyumsuzluk veya hata.
  3. `HarnessIssue`: Test çalıştırıcı zaman aşımı veya çevre uyumsuzluğu.
  4. `ExpectedFailure`: Henüz desteklenmeyen veya kasıtlı ertelenmiş ileri düzey özellik testi.
- `InteropBugTracker`: Diğer tarayıcı motorlarının (Chromium/Gecko/WebKit) herkese açık hata kayıtlarından ilham alarak motorlar arası uyumsuzlukları listeler; yabancı kaynak kodu kopyalamak kesinlikle yasaktır (Clean-Room prensibi).

### C. Kontrollü Test Ortamı ve Gerçek Dünya Suite (`RealWorldCompatibilityHarness`)
- Tekrarlanabilir test ortamı parametreleri (`TestEnvironmentConfig`):
  - `locale`: Sabit `"en-US"` veya `"tr-TR"`.
  - `timezone`: Sabit `"UTC"` veya `"Europe/Istanbul"`.
  - `device_pixel_ratio`: `1.0` (Standart) veya `2.0` (HiDPI/Retina).
  - `viewport`: Standart `1280x720` veya `1920x1080`.
- Çıktı Eserleri (Artifacts):
  - Ekran görüntüsü hash özeti (Golden Visual Diff).
  - Ağ istek şelalesi (zamanlama, bayt büyüklükleri, durum kodları).
  - Konsol hata günlüğü (Console logs).
  - DOM Snapshot serileştirmesi.

### D. Quirks ve Vendor Prefix Politikası (`QuirksEngine`)
- **Vendor Prefixes:** Modern web sitelerinde hâlâ bulunan `-webkit-` önekli CSS özellikleri doğrudan standart karşılıklarına eşlenir:
  - `-webkit-box-sizing` $\rightarrow$ `box-sizing`
  - `-webkit-border-radius` $\rightarrow$ `border-radius`
  - `-webkit-transform` $\rightarrow$ `transform`
  - `-webkit-transition` $\rightarrow$ `transition`
  - `-webkit-animation` $\rightarrow$ `animation`
  - `-webkit-user-select` $\rightarrow$ `user-select`
- **Quirks Mode:** Doctype bulunmayan veya eski doctype kullanan sayfalarda HTML spesifikasyonu Bölüm 13.2 uyumlu Quirks Mode aktif edilir.

---

## 3. Doğrulama ve Kabul Kriterleri

1. **Eksiksiz Kapsam:** 13 standart alanının tümü için yüksek değerli yetenekler kayıt altına alınmalıdır.
2. **Triyaj ve Hata Atamaları:** Tüm triyaj kategorileri ve hata sahipleri aktif olarak doğrulanmalıdır.
3. **Tekrarlanabilir Gerçek Dünya Testleri:** Ortam değişkenleri (locale, tz, DPR) altında tutarlı sonuçlar üretilmelidir.
4. **Quirks Doğrulaması:** `-webkit-` öneklerinin standart CSS kurallarına hatasız eşlendiği kanıtlanmalıdır.
5. **Kalite Kapıları:** `cargo fmt`, `cargo clippy -D warnings`, `cargo deny check`, `cargo test --workspace`.
