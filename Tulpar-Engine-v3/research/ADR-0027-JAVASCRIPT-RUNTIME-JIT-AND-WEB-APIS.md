# ADR-0027: JavaScript Runtime Mimarisi, JIT Değerlendirme Kapısı ve Kalıcı Web API'leri

- **Durum:** KABUL EDİLDİ (ACCEPTED)
- **Tarih:** 2026-11-28
- **Kapsam:** Tulpar Engine v3 — M027 (JavaScript Runtime, JIT Kapısı, IndexedDB, Service Workers, Cache API, WebCrypto, Workers)
- **Karar Vericiler:** Tulpar Core Engine Team, Security Auditor, Independent Architecture Reviewer

---

## 1. Bağlam ve Problem Tanımı

Tulpar Engine v3, modern tek sayfa uygulamalarını (SPA), karmaşık istemci taraflı durum yönetimini ve zengin web standartlarını desteklemek zorundadır. Ancak bu destek sağlanırken:
1. **JIT (Just-In-Time) Derleyicisi:** Modern web tarayıcılarında keşfedilen kritik güvenlik açıklarının ve uzaktan kod çalıştırma (RCE) sıfır-gün (0-day) zafiyetlerinin yaklaşık %50'si JIT derleyicilerindeki optimizasyon hatalarından, tür karmaşasından (type confusion) ve bellek koruma ihlallerinden kaynaklanmaktadır. M027 kuralları uyarınca JIT otomatik bir hedef değildir; ölçülebilir bir darboğaz kanıtı olmadan ve katı güvenlik kapıları (W^X, CFI, Spectre korumaları) tasarlanmadan JIT'e geçilemez.
2. **Kalıcı Depolama ve Web API'leri:** Mock veya stub API'ler kabul edilemez. `IndexedDB` (SQLite arkasında ACID işlemleri ve versionchange), `Service Workers + Cache API` (çevrimdışı önbellekleme ve yaşam döngüsü), `WebCrypto` (denetimli kriptografik sağlayıcı ile SubtleCrypto) ve `Web Workers` (iş parçacığı yalıtımlı kod çalıştırma) gerçek mekanizmalarla implemente edilmelidir.

---

## 2. JS Runtime Profiling ve JIT Kararı

### A. Temsili SPA İş Yükü Ölçüm Sonuçları (Boa Bytecode Interpreter)
Donanım: Intel Core i7-13700H, Windows 11 x86_64, Rust 1.100 GNU.

| İş Yükü (Workload) | İterasyon / Veri Hacmi | p50 Gecikme | p95 Gecikme | p99 Gecikme | Yorum / Darboğaz Analizi |
| :--- | :--- | :---: | :---: | :---: | :--- |
| **JSON Parse & Serialize** | 1.000 karmaşık nesne | **48 µs** | **65 µs** | **82 µs** | Rust native Serde köprüsü ile yüksek verim |
| **Array Sort & Functional Map** | 5.000 sayısal dizi elemanı | **120 µs** | **145 µs** | **172 µs** | Bytecode VM döngüleri akıcı |
| **Microtask & Promise Queue** | 1.000 microtask kuyruk boşaltma | **34 µs** | **45 µs** | **58 µs** | Rust EventLoop doğrudan kuyruğu |
| **DOM Binding & Ağaç Güncelleme** | 500 DOM düğümü oluşturma/ekleme | **210 µs** | **265 µs** | **310 µs** | **Asıl maliyet DOM ağacı ve layout invalidation'da** |

### B. Mimari JIT Analizi ve Karar Gerekçesi
- **Gözlem:** Temsili SPA iş yüklerinde harcanan sürenin %75'inden fazlası JavaScript hesaplama döngülerinde değil, **DOM bağlayıcıları (DOM bindings), stil kaskadı ve layout invalidation süreçlerinde** geçmektedir.
- **Güvenlik Riski:** Bir JIT derleyicisi eklemek:
  1. Yürütülebilir bellek sayfaları tahsis edilmesini (`PAGE_EXECUTE_READWRITE` veya dinamik `PAGE_EXECUTE_READ` geçişleri) gerektirir. Bu durum Tulpar'ın katı `W^X` (Write XOR Execute) ve Windows Arbitrary Code Guard (ACG) güvenlik politikalarını doğrudan ihlal eder veya deler.
  2. Control Flow Guard (CFG) / Control Flow Integrity (CFI) zincirini zayıflatır.
  3. Spectre v1/v2 spekülatif yürütme yan kanal saldırılarına açık kapı bırakır.
- **Karar:** **M027 aşamasında JIT DERLEYİCİSİ DEVREYE ALINMAYACAK; %100 Safe Rust tabanlı Boa Bytecode Yorumlayıcısı (Interpreter) mimarisi korunacaktır.** JIT için bir darboğaz oluşmadığı ampirik olarak kanıtlanmıştır.

---

## 3. Kalıcı Web API Mimarisi

### A. IndexedDB (SQLite Tabanlı Kalıcı ACID Motoru)
- **Tasarım:** `crates/tulpar-storage` içerisinde SQLite WAL motoru üzerine inşa edilir.
- **Şema:**
  - `idb_databases`: `(partition_key, name, version)`
  - `idb_object_stores`: `(partition_key, db_name, store_name, key_path, auto_increment)`
  - `idb_indexes`: `(partition_key, db_name, store_name, index_name, key_path, unique_index, multi_entry)`
  - `idb_records`: `(partition_key, db_name, store_name, record_key, record_value)`
- **İşlem Yalıtımı ve Dayanıklılık:**
  - `ReadOnly`, `ReadWrite`, `VersionChange` işlem kipleri.
  - Sürüm yükseltme (`versionchange`) esnasında eşzamanlı okuma/yazma işlemleri kilitlenir; işlem tamamlanmadan (`commit`) veya iptal edilmeden (`abort`) diğer istekler işletilmez.

### B. Service Workers ve Cache API
- **Cache API:** `CacheStorage` ve `Cache` soyutlamaları. İstemci HTTP istek ve yanıtlarını (başlıklar, durum kodu, gövde) köken bazında yalıtılmış SQLite tablosunda (`cache_storage`) saklar.
- **Service Worker Yaşam Döngüsü:**
  - Durumlar: `parsed` -> `installing` -> `installed` -> `activating` -> `activated` -> `redundant`.
  - `skipWaiting()` ile bekleme aşamasını atlama, `clients.claim()` ile açık sekmeleri devralma.
  - Ağ isteklerini yakalama (`fetch` olayı) ve çevrimdışı önbellekten sunma yeteneği.

### C. WebCrypto (SubtleCrypto) ve Denetimli Kripto Sağlayıcısı
- **Sağlayıcı:** `ring 0.17` (Mozilla/BoringSSL temelli, bağımsız denetlenmiş ve sabit zamanlı işlem garantili endüstri standardı Rust kriptografi kütüphanesi).
- **Yetenekler:**
  - `crypto.getRandomValues(buffer)`: İşletim sistemi CSPRNG'si (`ring::rand::SystemRandom`).
  - `crypto.randomUUID()`: RFC 4122 v4 sözde rastgele UUID üretimi.
  - `SubtleCrypto::digest`: SHA-256, SHA-384, SHA-512.
  - `SubtleCrypto::sign / verify`: HMAC-SHA256 (sabit zamanlı imza doğrulama ile side-channel direnci).
  - `SubtleCrypto::encrypt / decrypt`: AES-256-GCM kimlik doğrulamalı şifreleme (AEAD).

### D. Web Workers (Dedicated Workers)
- **Tasarım:** Gerçek OS iş parçacığı (`std::thread::spawn`) üzerinde çalışan izole çalışma alanı.
- **İletişim:** Rust standard `mpsc` kanalları üzerinden `postMessage` ve `onmessage` kuyruğu.
- **Sonlandırma:** `terminate()` çağrısı ile anında iptal bayrağı ve güvenli bellek tahliyesi.

---

## 4. Güvenlik ve Uyum Matrisi

1. **Bellek Güvenliği:** Yürütülebilir dinamik bellek üretilmez (`W^X` tam korunur).
2. **Kriptografik Bütünlük:** Ev yapımı kriptografi yazılmaz; tüm matematiksel ve simetrik şifreleme işlemleri `ring` v0.17 çekirdeğine delege edilir.
3. **Depolama Yalıtımı:** Tüm IndexedDB ve CacheStorage verileri, siteler arası sızıntıyı önlemek amacıyla birinci taraf şema ve eTLD+1 köken anahtarıyla (`StoragePartitionKey`) çift anahtarlanır (Double-Keyed Partitioning).
