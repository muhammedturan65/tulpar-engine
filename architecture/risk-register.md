# Tulpar Engine — Risk Kütüğü (Risk Register)

| ID | Risk Tanımı | Kategori | Severity | Etki | Önleyici Tedbir | Kapanış Kanıtı | Durum |
|---|---|---|---|---|---|---|---|
| **R-001** | Standart kapsamının belirsizliği | Standartlar | High | Eksik veya yanlış uyumluluk iddiaları | Capability matrix + WPT commit sabitleme | Sürüm/commit bazlı test raporu | Açık (M000) |
| **R-002** | Bağımlılık ve lisans uyumsuzluğu | Lisans & Hukuk | High | Dağıtım engeli, telif hakkı ihlali | `cargo-deny` denetimi, Apache-2.0 ve NOTICE | CI çıktısı + notices dosyası | Açık (M000) |
| **R-003** | JS runtime ile browser API'lerinin karıştırılması | Mimari | Medium | Yanlış web standardı desteği algısı | `JsRuntime` adapter + ayrı WebIDL katmanı | Test262 ve WPT ayrı raporlama | Açık (M005) |
| **R-004** | Tek process prototipinin güvenli sanılması | Güvenlik | High | Güvenlik sınırı eksikliği | Multiprocess mimari tasarımı, net IPC sınırları | M010 entegrasyon testleri | Açık (M010) |
| **R-005** | Public Suffix List eksikliği veya hatalı ayrıştırma | Güvenlik (Özel Blocker) | Critical | Cookie çalınması, cross-origin/site sızıntısı | PSL public+private kural desteği, fail-closed fallback | `co.uk`, `com.tr`, `github.io`, IDN testleri | **M000 Blocker - İnceleniyor** |
| **R-006** | Ayrıştırıcı kaynak tüketimi ve bellek taşması | Güvenlik / DoS | High | Çökme (crash), bellek tükenmesi (OOM) | Fuzzing, özyineleme derinlik limitleri | Fuzz corpus ve stres testleri | Açık (M001) |
| **R-007** | Platformlar arası davranış ve grafik farklılıkları | Taşınabilirlik | Medium | Build veya runtime hataları | Windows/Linux/macOS CI matrix | 3 OS üzerinde yeşil CI çıktısı | Açık (M000) |
| **R-008** | Bağımsız review mekanizmasının işletilmemesi | Kalite & Yönetişim | High | Kritik güvenlik ve mimari açıklarının kaçması | Ayrı reviewer subagent/oturum zorunluluğu | Bağımsız inceleme raporu | Açık (Sürekli) |
| **R-009** | Ortam araç zinciri eksikliği | Geliştirme Ortamı | High | Projenin derlenememesi ve test edilememesi | `rustup` / `scoop` üzerinden derleyici kurulumu | `rustc --version` ve `cargo --version` çıktısı | **M000 Çözülüyor** |
