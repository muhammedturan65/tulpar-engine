# Milestone M007 Kapanış Raporu

## Özet
- **Milestone:** M007 — Cookies, Cache ve Persistent Storage
- **Durum:** COMPLETE
- **Başlangıç ve Bitiş Commit'i:** `c1a808a` -> `11006d2`
- **Kısa Sonuç:** ADR-0006 mimari kararına tam uyumlu, `rusqlite` tabanlı Origin ve Site Partitioned (first-party ve CHIPS / double-keyed `origin|top_level_site`) kalıcı depolama alt yapısı kuruldu. `PRAGMA user_version` ile yönetilen adım adım ve idempotent şema geçişleri (v1 -> v2), WAL modu ve `PRAGMA integrity_check` ile çökme kurtarması (crash recovery), gizli gezinme (private browsing / incognito) için bellek-içi (`:memory:`) SQLite modu, 5MB köken kotası ve 1KB anahtar / 2MB değer boyut sınırları ile QuotaManager, W3C Clear-Site-Data uyumlu köken ve schemeful site temizleme motoru, ECMAScript `localStorage` ve `sessionStorage` WebIDL binding'leri (`QuotaExceededError` fırlatımı ve tarayıcı sekme izolasyonu ile), kalıcı çerez (Cookie) ve HTTP yanıt önbelleği (Cache) `tulpar-storage` crate'i altında tamamlandı. Bağımsız denetçinin (16-INDEPENDENT-REVIEWER) incelemesinde tespit ettiği 7 koşulun tamamı çözüldü; 11 crate genelindeki 130/130 test sıfır mock ile başarıyla geçti. Bağımsız denetçi tarafından **APPROVED** kararı verildi.

---

## Kapsam
- **Tamamlanan:**
  - **Storage Partitioning & Origin İzolasyonu (`crates/tulpar-storage/src/partition.rs`):**
    - `StoragePartitionKey`: Tek anahtarlı (`origin`) ve çift anahtarlı (`origin|top_level_site` - CHIPS/Partitioned Storage).
    - `tulpar-security` PSL ile schemeful site türetimi (`get_schemeful_site`).
    - IPv6 köşeli parantezli host desteği (`[::1]`).
    - Kökenler arasında tam veri izolasyonu; A kökeninin verisi B kökeni tarafından asla okunamaz ve değiştirilemez.
  - **SQLite Şema Versiyonlama ve Migrations (`crates/tulpar-storage/src/schema.rs`):**
    - `CURRENT_SCHEMA_VERSION = 2`. `PRAGMA user_version` ile dinamik takip.
    - Transaction içinde çalışan, hata durumunda güvenle geri sarılan ve idempotent geçişler.
    - V1 Tabloları: `local_storage`, `session_storage`, `cookies`, `http_cache`, `quota_usage`.
    - V2 Migrasyonu: Tablolara `top_level_site` sütunu eklenmesi ve `storage_metadata` tablosu.
  - **Kota Yönetimi & Boyut Limitleri (`crates/tulpar-storage/src/quota.rs`):**
    - Köken başına 5 MB WebStorage kotası (`DEFAULT_ORIGIN_STORAGE_QUOTA`).
    - Düşmanca veri boyut sınırları: Azami 1 KB anahtar boyutu (`MAX_KEY_SIZE`), azami 2 MB tekil değer boyutu (`MAX_VALUE_SIZE`).
    - Köken kotası aşıldığında `QuotaExceededError` üretimi.
    - 500 MB global depolama kotası (`DEFAULT_GLOBAL_STORAGE_QUOTA`).
  - **Çekirdek SQLite Depolama Motoru (`crates/tulpar-storage/src/engine.rs`):**
    - Disk tabanlı (`StorageEngine::open`) ve bellek-içi (`StorageEngine::in_memory()`) çalıştırma.
    - `PRAGMA journal_mode = WAL`, `PRAGMA synchronous = NORMAL`, `PRAGMA busy_timeout = 5000`, `PRAGMA foreign_keys = ON`.
    - `check_integrity()` ile `PRAGMA integrity_check` doğrulaması.
    - LocalStorage ve SessionStorage CRUD işlemleri (`get_item`, `set_item`, `remove_item`, `clear`, `key`, `len`, `all_keys`).
    - Kalıcı Çerez (Cookie) CRUD işlemleri ve süresi dolan çerezlerin temizlenmesi (`clear_expired_cookies`).
    - HTTP Önbellek (Cache) saklama, getirme ve LRU tabanlı tahliye (`evict_lru_cache`).
  - **W3C Clear-Site-Data ve Veri Temizleme Motoru:**
    - `ClearDataMask`: `COOKIES`, `STORAGE`, `CACHE`, `ALL`.
    - `clear_origin_data`: Belirli bir kökenin tüm verilerini veya seçilen alanlarını temizler.
    - `clear_site_data`: Hedef schemeful site (`https://example.co.uk`) ile eşleşen tüm alt alan adı ve üçüncü taraf çift anahtarlı bölümlerini siler.
    - `clear_all_data`: Tüm veritabanını temizler.
  - **Web Storage Standart Arayüzü (`crates/tulpar-storage/src/web_storage.rs`):**
    - `StorageArea` trait'i, `LocalStorageArea`, `SessionStorageArea`.
  - **JavaScript Ortamına Web Storage Entegrasyonu (`crates/tulpar-js/src/dom_bindings.rs`):**
    - `DomBridge` üzerinde sekme/pencere izolasyonu sağlayan dinamik `session_id`.
    - `__tulpar_storage_*` host fonksiyonları ile SQLite köprüsü.
    - `globalThis.Storage`, `globalThis.localStorage`, `globalThis.sessionStorage` bootstrap prototipleri.
    - Kota aşıldığında JavaScript seviyesinde `QuotaExceededError` istisnası fırlatımı.
  - **Tarayıcı CLI Entegrasyonu (`crates/tulpar-browser/src/main.rs`):**
    - `tulpar-browser --storage-dump "<origin>"`: Kalıcı disk veritabanından (`tulpar_storage.db`) ilgili kökene ait LocalStorage anahtarlarını listeler.
    - `tulpar-browser --clear-data "<origin>"`: Kalıcı disk veritabanından ilgili kökene ait verileri siler.
    - `tulpar-browser --eval-dom`: DOM ve JS ortamında `localStorage` işlemlerini çalıştırıp konsola yansıtır.
    - `tulpar-browser --diagnose`: Storage alt sistemini "Implemented and tested" olarak raporlar.
  - **Bağımsız Denetim ve Koşul Düzeltmeleri:**
    - Denetçi tarafından tespit edilen 7 koşulun (M007-01 ile M007-07) tamamı giderildi ve doğrulandı.
- **Tamamlanmayan:** Yok.
- **Kapsam Dışı:**
  - OS Sandbox & IPC İzolasyonu (M008 ve M010 kapsamında ele alınacaktır).

---

## Değişiklikler
| Dosya/crate | Değişiklik | Gerekçe |
|---|---|---|
| `Cargo.toml` | Workspace üyelerine `tulpar-storage` eklendi | M007 Depolama crate entegrasyonu |
| `crates/tulpar-storage/Cargo.toml` | Yeni crate bildirimi, `rusqlite = "0.32"` (bundled) | ADR-0006 SQLite kalıcı depolama |
| `crates/tulpar-storage/src/partition.rs` | `StoragePartitionKey`, `split_origin`, IPv6 desteği | Origin ve schemeful site ayrıştırması |
| `crates/tulpar-storage/src/schema.rs` | `migrate`, v1 ve v2 DDL tanımları, `user_version` | İdempotent şema geçişleri |
| `crates/tulpar-storage/src/quota.rs` | `QuotaManager`, `QuotaError`, boyut sınırları | 5MB köken kotası ve DoS koruması |
| `crates/tulpar-storage/src/engine.rs` | `StorageEngine`, `ClearDataMask`, CRUD, LRU önbellek | Çekirdek SQLite depolama motoru |
| `crates/tulpar-storage/src/web_storage.rs` | `StorageArea`, `LocalStorageArea`, `SessionStorageArea` | HTML §11.2 Web Storage arayüzü |
| `crates/tulpar-storage/tests/wpt_storage_tests.rs` | 7 adet WPT depolama, kota, izolasyon ve çökme kurtarma testi | Standart uyumluluk testleri |
| `crates/tulpar-js/Cargo.toml` | `tulpar-storage` bağımlılığı eklendi | JS DOM köprüsüne storage bağlama |
| `crates/tulpar-js/src/dom_bindings.rs` | `__tulpar_storage_*` host fonksiyonları, `session_id`, `Storage` prototipi | JS `localStorage` ve `sessionStorage` API'si |
| `crates/tulpar-js/tests/wpt_js_event_loop_tests.rs` | `test_wpt_js_local_storage_quota_exceeded_exception`, `test_wpt_js_session_storage_keys_and_tab_isolation` | JS kota ve sekme izolasyonu testleri |
| `crates/tulpar-browser/Cargo.toml` | `tulpar-storage` bağımlılığı eklendi | CLI depolama komutları |
| `crates/tulpar-browser/src/main.rs` | `--storage-dump`, `--clear-data`, kalıcı disk DB, `--diagnose` güncellemesi | CLI depolama yönetimi ve yetenek raporu |
| `crates/tulpar-core/src/capability.rs` | Storage durumunun `ImplementedAndTested` yapılması | M007 durumunun yetenek matrisine dürüst yansıması |
| `.gitignore` | `*.db`, `*.db-wal`, `*.db-shm` eklendi | Test ve profil SQLite dosyalarının temiz tutulması |

---

## Test Kanıtı
| Komut/test kümesi | Sonuç | Kanıt/log |
|---|---|---|
| `cargo test -p tulpar-storage` | 17 passed, 0 failed | 10 unit tests + 7 WPT tests passed (0.04s) |
| `cargo test -p tulpar-js` | 34 passed, 0 failed | 8 unit + 9 test262 + 17 WPT tests passed (0.10s) |
| `cargo test --workspace` | 130 passed, 0 failed | 11 crate genelinde 130 test eksiksiz geçti |
| `tulpar-browser --storage-dump` | Başarılı | `tulpar_storage.db` üzerinden LocalStorage dökümü alındı |
| `tulpar-browser --clear-data` | Başarılı | Belirtilen kökene ait tüm veriler diskten temizlendi |
| `tulpar-browser --diagnose` | Başarılı | Storage Engine: Active SQLite Origin Partitioning, QuotaManager (5MB) & Cache |

```text
running 7 tests (wpt_storage_tests)
test test_wpt_double_keyed_partition_chips ... ok
test test_wpt_cookie_storage_persistence_and_expiry ... ok
test test_wpt_http_cache_put_get_lru_eviction ... ok
test test_wpt_cross_origin_isolation_strictly_enforced ... ok
test test_wpt_local_storage_quota_exceeded ... ok
test test_wpt_clear_site_data_subdomains_cookie_and_storage ... ok
test test_wpt_sqlite_crash_recovery_and_wal ... ok

test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.03s
```

---

## Kabul Kriterleri Doğrulaması
1. **Origin/site partitioning kanıtlı:** Test suite (`test_wpt_cross_origin_isolation_strictly_enforced` ve `test_wpt_double_keyed_partition_chips`) ile farklı şema, host, port ve top-level siteler arasındaki tam izolasyon kanıtlanmıştır.
2. **Migration idempotent ve güvenli:** `test_schema_migration_idempotent` ve `test_stepwise_migration_from_v1_to_v2` ile v1'den v2'ye şema yükseltmesi ve tekrarlı çalıştırmanın güvenliği doğrulanmıştır.
3. **Kullanıcı verisi silme/temizleme davranışı testli:** `test_wpt_clear_site_data_subdomains_cookie_and_storage` ile schemeful site temizliğinin tüm alt alan adlarını kapsadığı, ilgisiz sitelere ise dokunmadığı doğrulanmıştır.
4. **Storage kapsamı ve limitleri belgeli:** 5MB köken kotası, 500MB global kota, 1KB anahtar / 2MB değer boyut sınırları koda ve belgelere işlenmiştir.

---

## Bağımsız Denetçi Kararı
- **Denetçi:** 16-INDEPENDENT-REVIEWER
- **Karar:** **APPROVED**
- **Değerlendirme:**
  > "Milestone M007 meets all criteria outlined in Tulpar-Engine-Prompt-Arsivi/milestones/07-M007.md and Tulpar-Engine-Prompt-Arsivi/governance/01-QUALITY-GATES.md. The subsystem is APPROVED for sign-off and milestone closure."

---

## Sıradaki Adım
- Kullanıcı onayı alındıktan sonra **M008 — Process Model, IPC ve Sandbox Temeli** milestone'una geçilecektir.
