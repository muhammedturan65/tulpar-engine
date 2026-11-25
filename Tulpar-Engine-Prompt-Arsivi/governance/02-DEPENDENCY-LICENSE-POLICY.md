# Bağımlılık, Lisans ve Tedarik Zinciri Politikası

- Her bağımlılık için kullanım amacı, sürüm, lisans, bakım durumu ve güvenlik geçmişi kaydedilir.
- Tulpar kodu Apache-2.0'dır; üçüncü taraf bağımlılıklar kendi lisanslarıyla dağıtılır.
- `LICENSE` dosyası Apache-2.0 metnini içerir; gerekiyorsa `NOTICE` hazırlanır.
- Copyleft, MPL ve özel lisans yükümlülükleri hukuki/teknik incelemeden geçirilir.
- Bağımlılıklar gerekçesiz eklenmez; transitive dependency etkisi incelenir.
- Sürüm güncellemeleri lockfile ve CI ile doğrulanır.
- `cargo-deny` advisory, bans, licenses ve sources kontrolleri CI'da çalışır.
- Kaynağı belirsiz git dependency veya doğrulanmamış binary blob kabul edilmez.
- TLS sertifika doğrulaması kapatılamaz; insecure mode yalnızca açık test fixture'ında olabilir.
- Bağımlılık lisansı Tulpar'ın lisansıymış gibi gösterilmez.
