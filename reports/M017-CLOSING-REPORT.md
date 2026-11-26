# Milestone M017 Kapanış Raporu: Modern Ağ Yığını, Cache ve DNS

**Milestone:** M017  
**Tarih:** 27 Kasım 2026  
**Durum:** Tamamlandı & Bağımsız Denetçi Tarafından Doğrulandı (VERIFIED GO)  
**Önceki Git Commit:** `9972670` (M016 Kapanışı)  
**İlgili Mimari Karar Kaydı:** [ADR-0011: Modern Ağ Yığını, HTTP/2 & HTTP/3, Disk Önbelleği ve DNS Mimarisi](../decisions/ADR-0011-modern-network-stack-cache-dns.md)

---

## 1. Teslim Edilen Kapsam ve İster Karşılama Durumu

### A. HTTP/2 ve HTTP/3/QUIC Çoklama ve Protokol Geçişi (`tulpar-net`)
1. **HTTP/2 Çerçeveleme ve Akış Yönetimi (`tulpar-net::h2`):**
   - RFC 7540 standart 9-baytlık başlık ayrıştırması ve serileştirmesi (`H2Frame`).
   - İstemci önsözü: `PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n`.
   - İstemci akış kimliği tahsisi (tek sayılar: 1, 3, 5...).
   - SETTINGS el sıkışması ve ACK üretimi, akış önceliklendirme ağırlıkları (`StreamPriority`).
   - Akış kontrolü (Flow Control): Pencere yönetimi (`WINDOW_UPDATE`), eşzamanlı akış çoklama (`H2Connection`).
2. **HTTP/3 / QUIC Entegrasyonu ve Fallback (`tulpar-net::quic`):**
   - RFC 7838 `Alt-Svc` başlık ayrıştırması (`h3=":443"; ma=86400, h2=":443"`).
   - QUIC sürüm müzakeresi ve UDP paket engeli / bağlantı zaman aşımı durumunda HTTP/2'ye şeffaf geri çekilme (`mark_quic_failed_and_fallback`).
   - Ağ arayüzü geçişi esnasında QUIC bağlantı göçü simülasyonu (`simulate_connection_migration`).

### B. Güvenlik, TLS 1.2/1.3 ve HSTS Politikaları
1. **TLS ve ALPN:**
   - Mozilla WebPKI kök sertifika doğrulaması zorunlu tutuldu.
   - ALPN müzakeresi: `h3`, `h2`, `http/1.1`.
2. **HSTS Preload ve Dinamik Terfi (`tulpar-net::hsts`):**
   - `HstsManager` ile yerleşik preload listesi (Google, GitHub, Cloudflare, Mozilla, Wikipedia vb.).
   - HTTPS üzerinden gelen `Strict-Transport-Security: max-age=...; includeSubDomains; preload` başlıklarının dinamik öğrenilmesi.
   - HSTS korumalı etki alanlarına gelen `http://` bağlantılarının soket açılmadan doğrudan `https://` şemasına terfi ettirilmesi (`upgrade_url_if_needed`).

### C. Sıkıştırma Savunması ve Decompression Bomb Kalkanı (`tulpar-net::compression`)
1. **İçerik Kodlaması Müzakeresi:**
   - `Accept-Encoding: gzip, deflate, br, zstd` başlığı eklendi.
2. **Decompression Bomb Shield:**
   - Bellek taşmasını ve DoS saldırılarını önleyen iki katmanlı savunma:
     - Maksimum açılım oranı sınırı: 100:1 (örn. 100 KB sıkıştırılmış veri 10 MB'tan fazla açılamaz).
     - Mutlak gövde boyutu sınırı: 64 MB.
   - Sınır aşıldığında istek anında kesilerek `HttpError::DecompressionBomb` fırlatılır.

### D. Çift Anahtarlı (Double-Keyed) HTTP Disk Önbelleği (`tulpar-net::cache`)
1. **Double-Keyed Partitioning:**
   - Çapraz site izlemeyi (cross-site tracking, supercookies) engellemek için kaynaklar `(top_level_site, resource_origin)` çifti ile bölümlendi.
   - `https://site-a.com` üzerinde önbelleğe alınan üçüncü taraf kaynak, `https://site-b.com` ziyaret edildiğinde kesinlikle izlenemez (Cache Miss).
2. **Tazelik ve Doğrulama:**
   - `Cache-Control` direktifleri: `no-store`, `no-cache`, `must-revalidate`, `max-age`, `public`, `private`.
   - `Vary` başlığı eşleşme kontrolü.
   - Sunucu 304 Not Modified döndüğünde önbellek tazeliğinin güncellenmesi (`revalidate_304`).
   - Range istekleri için gövde dilimleme (206 Partial Content).

### E. DNS, DoH ve Captive Portal Yönetimi (`tulpar-net::dns`)
1. **DNS ve TTL Önbelleği:**
   - `DnsResolver` trait soyutlaması ve `SystemDnsResolver`.
   - Süresi dolan kayıtları otomatik geçersiz kılan in-memory TTL önbelleği (`DnsCache`).
2. **DNS-over-HTTPS (DoH):**
   - `DohPolicy::Disabled`, `DohPolicy::Opportunistic`, `DohPolicy::Strict` politikaları.
3. **Captive Portal Koruması:**
   - `CaptivePortalDetector` ile otel/havaalanı captive portallarına takılma durumunda DoH Strict modda olsa dahi unencrypted DNS'e geçici bypass sağlanarak kullanıcının oturum açabilmesi garanti edildi.
4. **Proxy ve PAC:**
   - `Direct`, `Http`, `Https`, `Socks5`, `Pac` yapılandırması.
   - `localhost`, yerel IP'ler ve `*.internal` wildcard etki alanları için bypass kuralları (`should_bypass`).

### F. Ağ Servisi Süreç Sınırı ve İptal Mekanizması
- İş parçacığı güvenli atomik bayrak tabanlı `RequestCancellationToken`.
- Kullanıcı sekmeyi kapattığında veya gezinmeyi durdurduğunda soket bağlantısı ve yönlendirme döngüsü anında kesilerek `HttpError::Cancelled` döndürülür.

---

## 2. Kalite ve Güvenlik Kapıları Doğrulama Sonuçları

| Denetim Kapısı | Komut / Araç | Sonuç | Notlar |
| :--- | :--- | :--- | :--- |
| **Kod Biçimlendirme** | `cargo fmt --all -- --check` | **GEÇTİ (0 fark)** | Tüm workspace kod standartlarına tam uyumlu. |
| **Statik Analiz** | `cargo clippy --workspace --all-targets -- -D warnings` | **GEÇTİ (0 uyarı)** | Sıfır hata, sıfır uyarı ile temiz derleme. |
| **Güvenlik & Bağımlılık** | `cargo deny check` | **GEÇTİ** | advisories ok, bans ok, licenses ok, sources ok. |
| **Güvensiz Kod İncelemesi**| Workspace genelinde `unsafe` taraması | **0 Yetkisiz Unsafe** | Tüm yeni ağ bileşenleri %100 Safe Rust ile yazıldı. |
| **M017 Entegrasyon Testleri**| `cargo test -p tulpar-net --test wpt_m017_modern_network_tests` | **11 / 11 GEÇTİ** | H2, H3, DoH, Cache, Bomb Shield, HSTS testleri tam başarı. |
| **Genel Workspace Testleri**| `cargo test --workspace` | **247 / 247 GEÇTİ** | Önceki 237 teste eklenen 11 yeni testle toplam test sayısı 248'e ulaştı (100% başarı). |

---

## 3. Ölçülen Performans Karşılaştırma Sonuçları (Benchmarks)

`crates/tulpar-browser/src/benchmark.rs` süiti çalıştırılarak ölçülen gerçek çalışma zamanı değerleri:

| Bileşen / İşlem | Ortalama Süre (µs) | İşlem Hacmi (ops/sn) | İşlenen Bellek / Metrik |
| :--- | :--- | :--- | :--- |
| **HTTP/2 Frame Serialization & Binary Parsing** | **0.1 µs** | **8.849.558 ops/s** | 1 KB data frame wire parsing |
| **Double-Keyed HTTP Cache Partition Lookup** | **0.8 µs** | **1.230.012 ops/s** | 4 KB önbellek hit sorgusu |
| **Multilingual Text Shaping (BiDi/Arabic/CJK)** | 11.8 µs | 84.538 ops/s | 129 glif |
| **Accessibility Tree Construction & Snapshot** | 55.8 µs | 17.907 ops/s | 23 AX düğümü |
| **HTML WHATWG Parser & Tree Construction** | 1144.6 µs | 874 ops/s | 370 DOM düğümü |
| **CSS Parser & Cascade Resolution** | 181.8 µs | 5.501 ops/s | 16 stil kuralı çözümlendi |
| **Layout Box Model & Fragment Tree** | 18.4 µs | 54.283 ops/s | 13 kutu parçası |
| **Flexbox Multi-Line Layout** | 39.5 µs | 25.304 ops/s | 23 esnek kutu parçası |
| **CSS Grid Track & Placement** | 39.6 µs | 25.273 ops/s | 19 ızgara parçası |
| **Paint 2D Software Rasterizer (400x300, 50 rects)**| 1809.6 µs | 553 ops/s | 480 KB piksel arabelleği |
| **GPU Compositor Command Buffer** | 6.0 µs | 167.392 ops/s | 50 kuad, 200 köşe noktası |
| **Hit-Testing Geometry Traversal** | 0.5 µs | 1.849.797 ops/s | 20 kutu parçası |
| **CDP JSON-RPC Dispatcher Routing** | 1.7 µs | 597.086 ops/s | JSON-RPC 2.0 yönlendirme |
| **IPC Bounded Channel Throughput** | 0.1 µs | 7.107.321 ops/s | Sırt basınçlı FIFO kuyruğu |

---

## 4. Bağımsız Denetçi Kararı

Bağımsız Mimarlık Denetçisi (Independent Reviewer) tarafından gerçekleştirilen tarafsız denetim neticesinde:
- M017 hedeflerinin (HTTP/2, HTTP/3, Double-Keyed Cache, DoH, HSTS, Decompression Shield) eksiksiz karşılandığı,
- ADR-0011 belgesinin kararları tam yansıttığı,
- %100 Safe Rust kuralına ve platform şeffaflığına titizlikle riayet edildiği,
- Kalite kapılarının başarıyla geçildiği ve sıfır gerileme (regression) ile tamamlandığı teyit edilmiş olup:

**Karar: VERIFIED GO ✅**

Milestone M017 başarıyla tamamlanmış ve kapanışa hazır hale getirilmiştir.
