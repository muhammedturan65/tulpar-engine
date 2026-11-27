# ADR-0017: Tarayıcı Güvenliği, Gizlilik, Eklenti (Manifest V3) ve Kullanıcı Ürünü Mimarisi

- **Durum:** Kabul Edildi (Accepted)
- **Tarih:** 2026-11-27
- **Karar Vericiler:** Tulpar Engine Architecture Team & Engineering Leads
- **İlgili Milestone:** M023 (`Tulpar-Engine-v2/milestones/23-M023.md`)

---

## 1. Bağlam ve Problem Tanımı

Tulpar Engine v2; M014-M022 aşamalarında temel render motoru, çoklu işlem mimarisi, medya motoru, canlı CDP DevTools ve WPT uyumluluk programını başarıyla inşa etmiştir.

M023 aşamasında motorun gerçek bir kullanıcı ürününe ve güvenli bir tarayıcıya dönüşmesi için şu kritik gereksinimler karşılanmalıdır:
1. **Gelişmiş Gizlilik ve İzleme Koruması (Tracking Protection & Fingerprinting Defenses):**
   - Üçüncü taraf çerezlerin (3rd party cookies) engellenmesi veya bölümlendirilmesi (CHIPS).
   - Parmak izi (fingerprinting) vektörlerinin (Canvas readback, WebGL parametreleri, font sayımı, ses sentezi, yüksek çözünürlüklü zamanlayıcılar) envanteri ve yapay gürültü / hassasiyet sınırlaması (`performance.now()` $\ge 100\ \mu\text{s}$).
2. **Kişisel Veri ve Telemetri / Çökme Politikası:**
   - Telemetri varsayılan olarak kesinlikle kapalıdır (Opt-in).
   - Çökme raporlaması kullanıcı onayıyla çalışır; kullanıcı dosya yolları, kimlik belirteçleri ve sorgu parametreleri (PII) otomatik olarak temizlenir.
   - Gizli Gezinme (Private Browsing) sınırları açıkça belgelenmeli; pazarlamada "internette tamamen iz bırakmaz" gibi yanıltıcı iddialardan kaçınılmalıdır (ISP, ağ yöneticisi ve hedef sunucunun trafiği görebileceği dürüstçe belirtilmelidir).
3. **Manifest V3 Eklenti (Extensions) Mimarisi:**
   - İçerik betiklerinin (content scripts) ana sayfa JavaScript değişkenlerine erişemediği izole dünyalar (`isolated_world_id \ge 1000`).
   - Bildirimli ağ engelleme motoru (`declarativeNetRequest`).
   - Olay güdümlü arkaplan servis çalışanı (service worker) yaşam döngüsü ve bellek kotaları.
   - Kriptografik eklenti imzalama, güncelleme doğrulama ve iptal (revocation) kara listesi.
   - Geliştirici Modu (Developer Mode) güvenlik uyarıları.
4. **Kullanıcı Ürünü Yaşam Döngüsü ve Senkronizasyon (Sync) Kararı:**
   - Veri silme ("Tarama Verilerini Temizle") zaman aralıkları ve kategori seçimi.
   - Yerel şifreli import/export mekanizması.
   - Senkronizasyon (Sync) politikası: Bulut sunucusuna şifresiz veri aktarımı asla varsayılmaz; sıfır bilgi (zero-knowledge) uçtan uca şifreleme veya salt yerel profil politikası benimsenir.
   - Klavye kısayolları, çok dilli yerelleştirme (`en-US`, `tr-TR`) ve yüksek kontrast / karanlık tema desteği.

---

## 2. Mimari Kararlar ve Tasarım

### A. Güvenlik ve Gizlilik Alt Sistemleri (`tulpar-security`)
1. **İzleme Koruması (`TrackingProtectionEngine`):**
   - Bilinen izleyici alan adları listesi (Tracker Blocklist).
   - Üçüncü taraf bağlamda depolama bölümlendirmesi zorunluluğu; izleyici tespit edildiğinde istek bloklanır veya çerezler sınırlandırılır.
   - Köken bazlı istisna (allowlist) yönetimi.
2. **Parmak İzi Savunmaları (`FingerprintingDefenses`):**
   - **Canvas & WebGL:** Piksel okuma işlemlerine (`toDataURL`, `getImageData`, `readPixels`) insan gözünün algılayamayacağı oranda deterministik mikro gürültü (noise) enjekte edilir; parmak izi hash tekilliği kırılır.
   - **Yüksek Çözünürlüklü Zamanlama:** Specter / yan kanal saldırılarını önlemek için `performance.now()` çözünürlüğü minimum 100 mikrosaniyeye yuvarlanır ve rastgele titreşim (jitter) eklenir.
   - **Font Sayımı:** Sistem font listeleme sorguları sınırlandırılmış güvenli font kümesine eşlenir.
3. **Telemetri ve PII Redaksiyonu (`TelemetryPrivacyPolicy`):**
   - Telemetri `Opt-In` bayrağı ile korunur; varsayılan: `false`.
   - Çökme raporlarında `SensitiveDataRedactor` kullanılarak kullanıcı adları (`C:\Users\username`), yetki belirteçleri ve IP adresleri `[REDACTED]` ile filtrelenir.
   - Gizli Gezinme Garantisi: Bellek-içi oturum kapanınca yerel diskte sıfır iz bırakılır; ancak uzak sunucular ve ağ sağlayıcılarının trafiği gördüğü şeffafça belgelenir.

### B. Manifest V3 Eklenti Mimarisi (`tulpar-devtools::extensions`)
1. **İzole Çalışma Dünyası (Isolated Worlds):**
   - Sayfa betikleri ile içerik betikleri arasında doğrudan JavaScript nesne paylaşımı engellenir.
   - İletişim yalnızca JSON serileştirilmiş güvenli mesajlaşma köprüsü üzerinden yürütülür.
2. **`declarativeNetRequest` Kuralları:**
   - Eklentinin keyfi ağ isteklerini okumasına gerek kalmadan, motor seviyesinde regex / url-filter bazlı bloklama veya yönlendirme kuralları işletilir (Performans ve gizlilik güvencesi).
3. **Servis Çalışanı (Service Worker) ve Kota Yönetimi:**
   - Sürekli çalışan arkaplan sayfaları (Manifest v2) yasaklanmıştır.
   - Olay bittiğinde servis çalışanı uykuya alınır; bellek tüketimi 32 MB kotası ile sınırlandırılır.
4. **Güven Modeli ve Paket İmzalama:**
   - Paketler Ed25519 açık anahtar imzası ile doğrulanır.
   - Güvenilmeyen veya geliştirici modunda açılmış eklentiler için tarayıcı kabuğunda belirgin uyarı başlığı gösterilir.

### C. Kullanıcı Ürünü Özellikleri (`tulpar-devtools::product`)
1. **Veri Temizleme ve İçe/Dışa Aktarma:**
   - `BrowsingDataCleaner`: Son 1 saat, son 24 saat, son 7 gün veya tüm zamanlar için geçmiş, çerezler, önbellek ve kaydedilmiş parolaları temizler.
   - `DataExportImport`: Yer imleri ve geçmiş için standart JSON dışa/içe aktarımı.
2. **Senkronizasyon (Sync) Kararı:**
   - Buluta varsayılan veri gönderme özelliği kabul edilmemiştir.
   - Kullanıcı açık rıza vermedikçe tüm veriler yerel şifreli depolanır.
3. **Klavye Kısayolları ve Temalandırma:**
   - Standart tarayıcı kısayolları (`Ctrl+T`, `Ctrl+W`, `Ctrl+Shift+N`, `Ctrl+H`, `Ctrl+Shift+Delete`).
   - Erişilebilirlik için sistem teması, koyu mod ve yüksek kontrast desteği.

---

## 3. Doğrulama ve Kabul Kriterleri

1. **İzleme Koruması & Parmak İzi:** Canvas gürültüsü ve 100 µs zamanlama yuvarlama testleri.
2. **Eklenti Sandbox'ı:** MV3 declarativeNetRequest kuralları, izole dünya ve servis çalışanı yaşam döngüsü testleri.
3. **Kullanıcı Verisi & PII:** Çökme raporundan kullanıcı yollarının temizlendiği ve telemetrinin varsayılan kapalı olduğu testleri.
4. **Dürüst Gizlilik Bildirimi:** Gizli mod sınırlamalarının dürüstçe raporlandığı doğrulama.
5. **Kalite Kapıları:** `cargo fmt`, `cargo clippy -D warnings`, `cargo deny check`, `cargo test --workspace`.
