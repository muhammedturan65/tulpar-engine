# ADR-0032: Release Engineering, Platform Qualification and Ecosystem Launch

## Durum
Kabul Edildi (Accepted)

## Bağlam (Context)
Tulpar Engine V3 geliştirme döngüsünün son aşaması (M032), motorun deneysel bir araştırma prototipinden standartlara uygun, güvenli, dağıtılabilir ve açık kaynaklı bir web tarayıcısı motoru ekosistemine geçişini hedefler. 

Bu geçiş; gerçek `--release` derlemesini, güvenli tedarik zinciri (Supply Chain) standartlarını, SBOM (Software Bill of Materials) üretimini, donanım/platform kalifikasyonunu, Ed25519 tabanlı anti-rollback ve kill-switch destekli otomatik güncelleme mimarisini ve dürüst ekosistem dokümantasyonunu zorunlu kılar.

## Kararlar (Decisions)

### 1. Platform Kalifikasyon ve Dağıtım Matrisi
- **Windows x86_64 (Birincil / Yerel Doğrulanan Platform):**
  - Yerel derleme (`cargo build --release -p tulpar-browser`) ile `tulpar-browser.exe` üretilir.
  - Windows Media Foundation, D3D11/wgpu ve Windows RestrictedToken sandbox yetenekleri doğrulanır.
- **Linux (x86_64) ve macOS (arm64/x86_64):**
  - GitHub Actions CI matrix altında derleme ve test hazırlığı yapılır (`CI Ready`).
  - Yerel Windows ortamında doğrudan çalıştırılmayan platformlar hiçbir zaman "Yerelde Doğrulandı" olarak iddia edilmez; raporda dürüstçe `CI Ready / Not run locally` olarak etiketlenir.
- **Mobil Platformlar (Android / iOS):**
  - M030 fizibilite kararı (ADR-0029) doğrultusunda `DEFERRED` (Ertelendi) durumunu korur. Masaüstü kod tabanına tamamlanmamış sahte mobil kodları eklenmez.

### 2. Tedarik Zinciri Güvenliği ve İmzalama Politikası
- **Gizli Anahtar (Private Key) Yasağı:**
  - Depoya, commit geçmişine veya loglara asla özel anahtar (private key) konulmaz.
  - Kod imzalama sertifikaları (Windows Authenticode EV, Apple Developer ID) yalnızca güvenli CI ortam değişkenleri ve donanım HSM'leri üzerinden enjekte edilir.
  - Yerel ortamda üretilen release adayları dürüstçe `Unsigned Local RC / Signing Policy Ready` olarak sınıflandırılır.
- **Yazılım Malzeme Listesi (SBOM):**
  - Workspace bağımlılıkları için CycloneDX ve SPDX standartlarında SBOM üretilir (`dist/tulpar-browser-sbom-cyclonedx.json` ve `dist/tulpar-browser-sbom-spdx.json`).
  - Tüm binary release paketleri için SHA256 hash listesi (`dist/SHA256SUMS.txt`) oluşturulur.
- **Otomatik Güncelleme (Auto-Update) & Anti-Rollback:**
  - Dağıtım manifestoları SHA256 paket özeti ve Ed25519 kriptografik imza doğrulaması gerektirir.
  - Sürüm monotonluğu (`target_version > current_version`) denetlenerek downgrade/rollback saldırıları engellenir.
  - Acil durumlar için **Kill-Switch** mekanizması ve aşamalı dağıtım (**Staged Rollout**) oranları desteklenir.
  - Başarısız başlatmalarda Slot-A / Slot-B çift bölümlü mimari ile önceki kararlı sürüme güvenli dönüş sağlanır.

### 3. Ekosistem ve Açık Kaynak Yönetişimi
- Katkı sağlama (`CONTRIBUTING.md`), Davranış Kuralları (`CODE_OF_CONDUCT.md`), Güvenlik Politikası (`SECURITY.md`) ve GitHub Issue şablonları (`.github/ISSUE_TEMPLATE/*`) standartlaştırılır.
- Kamuoyu ve geliştiriciler için WPT/CTS/Test262 test sonuçları, sabit/sentetik döngülerden arındırılmış gerçek test sayıları ve commit SHA'ları ile şeffaf biçimde sunulur.

## Sonuçlar (Consequences)
- Tulpar Engine V3 sürümü, izlenebilir, denetlenebilir ve dağıtıma hazır bir altyapıya kavuşur.
- Güvenlik ve platform destek durumundaki tüm kısıtlar şeffaf ve dürüst biçimde raporlanır.
