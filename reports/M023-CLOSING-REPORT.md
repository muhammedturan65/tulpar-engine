# Milestone M023 Kapanış Raporu: Tarayıcı Güvenliği, Gizlilik, Eklentiler (Manifest V3) ve Kullanıcı Ürünü

**Milestone:** M023  
**Tarih:** 27 Kasım 2026  
**Durum:** Tamamlandı & Bağımsız Denetçi Tarafından Doğrulandı (VERIFIED GO)  
**Önceki Git Commit:** `7b793cd` (M022 Kapanışı)  
**İlgili Mimari Karar Kaydı:** [ADR-0017: Tarayıcı Güvenliği, Gizlilik Korumaları, Manifest V3 Eklenti Modeli ve Kullanıcı Ürünü Mimarisi](../decisions/ADR-0017-browser-security-privacy-extensions.md)

---

## 1. Teslim Edilen Kapsam ve İster Karşılama Durumu

### A. Güvenlik ve Gizlilik Mimarisi (`tulpar-security`)
1. **Üçüncü Taraf Çerez Politikası ve Bölümlendirilmiş Depolama (CHIPS):**
   - Üçüncü taraf bağlamındaki çerezler ve depolama alanları varsayılan olarak üst düzey siteye çift anahtarla bölümlendirilir (`TrackingProtectionDecision::PartitionStorageOnly`).
   - Siteler arası örtük çerez veya depolama sızıntısı engellenmiştir.
2. **İzleme Koruması Motoru (`TrackingProtectionEngine`):**
   - Bilinen izleyici ağları için yerel blok listesi kontrolü (`doubleclick.net`, `google-analytics.com`, `criteo.com`, vb.).
   - Kullanıcı tanımlı alan adı istisna beyaz listesi (`add_exception`), blok listesinin önüne geçerek kullanıcı kontrolünü ve site kırılmalarının önüne geçilmesini garanti eder.
3. **Parmak İzi Yüzey Envanteri ve Aktif Savunmalar (`FingerprintingDefenses`):**
   - **Envanter:** Canvas, WebGL, Font Sayımı, AudioContext, Yüksek Çözünürlüklü Zamanlayıcılar ve Cihaz Sensörlerini kapsayan `FingerprintSurfaceKind` sınıflandırması.
   - **Canvas Readback Parazit Enjeksiyonu (`inject_canvas_noise`):** `getImageData` ve `toDataURL` okumalarında 32-bit RGBA piksel tamponuna insan gözüyle fark edilemeyecek seviyede deterministik parazit eklenerek hash tabanlı aygıt parmak izi tespiti engellenir.
   - **WebGL Üretici/Sürücü Maskeleme (`spoof_webgl_renderer`):** `UNMASKED_VENDOR_WEBGL` ve `UNMASKED_RENDERER_WEBGL` sorgularına standart genel dizgeler (`Tulpar Engine Graphics Foundation` / `Generic High-Performance WebGL Device`) döndürülür.
   - **Zamanlayıcı Kuantalama (`clamp_timing_micros`):** `performance.now()` mikrosaniye zaman damgaları 100 µs adımlarına yuvarlanarak Spectre ve mikro-mimari yan kanal saldırıları etkisiz kılınır.
4. **Telemetri ve Kilitlenme Raporlama Gizlilik Politikası (`TelemetryPrivacyManager`):**
   - **Kesinlikle Varsayılan Olarak Kapalı:** Telemetri ve kilitlenme raporları varsayılan olarak kapalıdır (`telemetry_enabled: false`, `crash_reporting_enabled: false`). Açık kullanıcı onayı olmadan tek bir bayt dahi harici sunucuya iletilmez.
   - **Otomatik PII Temizliği:** Kilitlenme raporlarında kullanıcı dizin yolları (`C:\Users\<user>\` $\rightarrow$ `<USER>`), yetkilendirme jetonları (`Bearer ...` $\rightarrow$ `[REDACTED]`), parolalar ve hassas URL parametreleri otomatik olarak maskelenir.
   - **Dürüst Gizli Gezinme Beyanı:** Yanıltıcı "internette tamamen iz bırakmazsınız" pazarlaması reddedilmiştir. Gizli pencere kapandığında yerel disk ve RAM izlerinin silindiği, ancak İSS, ağ yöneticileri ve hedef web sitelerinin IP/ağ trafiğini görmeye devam ettiği açıkça belgelenmiştir (`private_browsing_guarantee_statement`).

---

### B. Eklenti Sistemi (`tulpar-devtools::extensions`, Manifest V3)
1. **DeclarativeNetRequest (DNR) Kural Motoru (`DeclarativeNetRequestEngine`):**
   - Ağ paketlerini ve istek gövdelerini eklenti JavaScript koduna ifşa etmeden yerel kodda yüksek hızlı kural eşleme.
   - `Block`, `Redirect`, `Allow`, `UpgradeScheme` eylemleri, öncelik sıralaması (`sort_by_key`), URL filtre maskeleri (`||` alan adı çapaları dahil), alan adı filtreleri ve kaynak türü (`script`, `image`, vb.) filtreleri desteklenir.
2. **Arka Plan Servis Çalışanı Yaşam Döngüsü (`ExtensionServiceWorker`):**
   - Manifest V3 uyumlu olay odaklı durum makineleri (`Stopped` $\rightarrow$ `Running` $\rightarrow$ `Idle` $\rightarrow$ `Sleeping`).
   - Olaylar işlendikten sonra boşta uykuya geçme ve kaynak tasarrufu.
   - **32 MiB Bellek Kotası:** 32 MiB sınırını aşan eklenti servis çalışanları anında sonlandırılır (`Stopped`), böylece tarayıcının şişmesi engellenir.
3. **Kriptografik Paket Güven Modeli (`ExtensionTrustModel`):**
   - Eklenti paketlerinin Ed25519 imzaları ve SHA-256 bütünlük doğrulaması (`SignedPackageManifest`, `PackageSignatureVerifier`).
   - Kötü amaçlı veya tehlikeye girmiş eklenti kimlikleri için iptal blok listesi (`RevocationBlocklist`).
   - Paketlenmemiş eklentilerin yüklenmesi için Geliştirici Modu zorunluluğu ve zorunlu güvenlik uyarı şeridi.

---

### C. Kullanıcı Ürünü Özellikleri (`tulpar-devtools::product`)
1. **Tarama Verisi Yaşam Döngüsü (`BrowsingDataCleaner`):**
   - Zaman aralıklarına göre temizleme (`LastHour`, `Last24Hours`, `Last7Days`, `Last4Weeks`, `AllTime`).
   - Kategori bazında seçimli temizlik (`BrowsingHistory`, `CookiesAndSiteData`, `CachedImagesAndFiles`, `SavedPasswords`, `AutofillFormData`).
2. **Yer İmleri ve Geçmiş Dışa/İçe Aktarımı (`DataExportImport`):**
   - Standart JSON formatında yer imleri ve gezinti geçmişi dışa ve içe aktarımı.
3. **Klavye Kısayolları ve Erişilebilirlik Temaları (`KeyboardShortcutManager`, `ThemeSettings`):**
   - Standart tuş kombinasyonları (`Ctrl+T`, `Ctrl+W`, `Ctrl+Shift+N`, `Ctrl+H`, `Ctrl+Shift+Delete`, `Ctrl+R`, `F12`).
   - Yüksek kontrastlı kenarlıklar, koyu/açık tema ve yazı tipi ölçekleme seçenekleri.
4. **Yerelleştirme Sözlükleri (`LocalizationDictionary`):**
   - Türkçe (`tr-TR`) ve İngilizce (`en-US`) yerel arayüz dizgi karşılıkları ve anahtar bazlı geri düşme güvencesi.
5. **Eşitleme (Sync) Mimarisi Kararı (`SyncPolicyManager`):**
   - Varsayılan olarak kesinlikle yerel (`LocalOnlyDefault`).
   - Sıfır şifresiz bulut iletimi. İsteğe bağlı eşitleme yalnızca kullanıcı tarafından sağlanan uçtan uca şifreleme ana parolası ($\ge 8$ karakter) ile etkinleştirilebilir (`OptInEndToEndEncrypted`).

---

## 2. Kalite ve Güvenlik Kapıları Doğrulama Sonuçları

| Denetim Kapısı | Komut / Araç | Sonuç | Notlar |
| :--- | :--- | :--- | :--- |
| **Kod Formatı** | `cargo fmt --all -- --check` | **GEÇTİ (0 diff)** | Tüm workspace Rust biçimlendirme kurallarına tam uyumlu |
| **Statik Analiz / Linter** | `cargo clippy --workspace --all-targets -- -D warnings` | **GEÇTİ (0 uyarı)** | Sıfır tolerans ile tüm hedeflerde hatasız derleme |
| **Bağımlılık & Güvenlik Denetimi** | `cargo deny check` | **GEÇTİ** | Lisanslar, güvenlik tavsiyeleri ve kaynaklar onaylandı |
| **Workspace Test Paketi** | `cargo test --workspace` | **GEÇTİ (309/309)** | Tüm alt modül birim ve entegrasyon testleri başarılı |
| **M023 Entegrasyon Testleri** | `tests/wpt_m023_security_privacy_extensions_tests.rs` | **GEÇTİ (8/8)** | Tüm M023 güvenlik, eklenti ve ürün test senaryoları doğrulandı |
| **Deterministik Performans Ölçümü** | `cargo run -p tulpar-browser --bin tulpar-browser -- --benchmark` | **GEÇTİ (26/26)** | 26 çekirdek alt sistem metriği başarıyla ölçüldü |
| **Bağımsız Denetçi İncelemesi** | Alt ajan (`research`) denetimi | **VERIFIED GO** | M023 isterleri ve yönetişim kuralları eksiksiz doğrulandı |

---

## 3. Deterministik Performans Ölçümleri (Benchmark Sonuçları)

M023 ile birlikte tarayıcı benchmark paketine eklenen yeni alt sistem testleri:

- **Parmak İzi Savunmaları & İzleme Koruması:** `785.5 µs` (1,273 ops/s) — 200x150 piksel tamponunda canvas parazit enjeksiyonu ve izleyici blok listesi sorgulaması.
- **Declarative Net Request (DNR) Kural Eşleme:** `5.4 µs` (185,219 ops/s) — 50 öncelikli DNR kuralının URL, domain ve kaynak tipi filtreleriyle eşlenmesi.

---

## 4. Sonraki Aşama

Tulpar Engine v2 yol haritasının nihai aşaması:
👉 **`Tulpar-Engine-v2/milestones/24-M024.md`** — **M024: Tier-1 Performans, Reliability, Ekosistem ve Release Governance**
