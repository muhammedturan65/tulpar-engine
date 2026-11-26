# ADR-0011: Modern Ağ Yığını, HTTP/2 & HTTP/3, Disk Önbelleği ve DNS Mimarisi

- **Tarih:** 27 Kasım 2026
- **Durum:** Kabul Edildi (Accepted)
- **Kapsam:** Milestone M017 — Modern Network Stack, Cache ve DNS
- **İlgili Modüller:** `tulpar-net`, `tulpar-storage`, `tulpar-process`, `tulpar-security`

---

## 1. Bağlam ve Problem Tanımı

Tulpar Engine v1 (M004–M013), temel HTTP/1.1 ve TCP/TLS aktarımını sağlamış; ancak modern web performansı ve güvenliği için gereken çoklama (multiplexing), HTTP/2 akış kontrolü, HTTP/3 (QUIC) 0-RTT/hızlı bağlantı göçü, üçüncü taraf izlemeyi engelleyen çift anahtarlı (double-keyed) önbellek bölümlemesi, sıkıştırma bombası savunması ve DoH (DNS-over-HTTPS) politikaları henüz tam olarak v2 mimarisinde yer almamıştı.

M017 ile Tulpar Engine'in ağ yığını aşağıdaki gereksinimleri karşılayacak şekilde modernleştirilmektedir:
1. **HTTP/2 ve HTTP/3/QUIC Çoklama ve Geçiş (Negotiation):** ALPN ve `Alt-Svc` başlıkları üzerinden HTTP/1.1 -> HTTP/2 -> HTTP/3 geçişi, bağlantı tekrar kullanımı (connection pooling/reuse), akış kontrolü (flow control), akış önceliklendirme ve QUIC başarısızlık durumunda şeffaf HTTP/2 / HTTP/1.1 fallback'i.
2. **TLS 1.2/1.3 ve HSTS İlkeleri:** Güçlü şifreleme süitleri, ALPN (`h3`, `h2`, `http/1.1`), sertifika iptali/doğrulama ve HSTS (HTTP Strict Transport Security) preload listesi + kalıcı depolama.
3. **Sıkıştırma ve Güvenlik:** Brotli, Zstandard (zstd) ve gzip içerik kodlaması müzakeresi; bellek taşmasını ve DoS saldırılarını engelleyen `DecompressionLimits` (maksimum 64MB sıkıştırılmış açılım ve 100:1 genişleme oranı limiti).
4. **Çift Anahtarlı (Double-Keyed) HTTP Disk Önbelleği:** `(Top-Level Site, Resource Origin, URL)` üçlüsü ile çapraz site izlemeyi (cross-site tracking) önleyen bölümleme; `Cache-Control`, `Vary`, `ETag`/`If-None-Match`, `Last-Modified`/`If-Modified-Since` tazelik ve doğrulama mekanizması; `Range` (206 Partial Content) desteği.
5. **DNS, DoH ve Gizlilik Politikası:** Sistem çözümleyici, TTL tabanlı DNS önbelleği, isteğe bağlı DoH (RFC 8484) desteği, captive portal otomatik algılama ve bypass mekanizması, proxy (HTTP/SOCKS5) ve PAC (Proxy Auto-Config) altyapısı.
6. **Ağ Servisi Süreç Sınırı ve İptal:** `tulpar-process` IPC üzerinden render motoru ile ağ servisinin izolasyonu, `RequestCancellationToken` ile kullanıcı gezinmeyi durdurduğunda soketin anında serbest bırakılması.

---

## 2. Mimari Kararlar

### 2.1 HTTP/2 ve HTTP/3/QUIC Çerçeveleme ve Akış Yönetimi
- **HTTP/2 Çerçeveleme (`Http2Connection` / `Http2StreamManager`):**
  - TCP + TLS üzerinden `h2` ALPN ile müzakere edilir.
  - İstemci bağlantı başlangıcında `PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n` (magic preface) ve `SETTINGS` çerçevesi gönderir.
  - Akış (Stream) çoklama: Tek bir TLS bağlantısı üzerinden birden fazla eşzamanlı istek (`StreamId`: 1, 3, 5...).
  - Akış kontrolü (Flow Control): Pencere boyutu (`WINDOW_UPDATE`) ve önceliklendirme (`PRIORITY`) ağırlıkları izlenir.
- **HTTP/3 / QUIC Entegrasyonu & Fallback:**
  - UDP tabanlı QUIC aktarımı ve `Alt-Svc: h3=":443"; ma=86400` başlık takibi.
  - UDP paket engeli, kurumsal güvenlik duvarı kısıtları veya QUIC bağlantı zaman aşımında anında ve kesintisiz HTTP/2 veya HTTP/1.1'e geri çekilme (fallback).

### 2.2 Çift Anahtarlı Disk Önbellek Bölümlemesi (Double-Keyed Cache Partitioning)
- **Sorun:** Geleneksel HTTP önbellekleri yalnızca URL'yi anahtar kabul eder; bu durum üçüncü taraf betiklerin kullanıcıları siteler arası takip etmesine (supercookies, cache probing attack) olanak tanır.
- **Karar:**
  - `CachePartitionKey`: `(top_level_schemeful_site: String, resource_origin: String)`
  - Bir kaynak `https://a.com` üzerinde yüklendiğindeki önbellek kopyası, `https://b.com` üzerinde yüklendiğinde kullanılamaz; her üst düzey site kendi yalıtılmış önbellek alanına sahiptir.
  - `tulpar-storage` SQLite altyapısı üzerinden kalıcı ve atomik indeksleme.

### 2.3 Sıkıştırma Savunması (Decompression Bomb Defense)
- `Content-Encoding: gzip | br | zstd` desteklenir.
- Çözme esnasında `DecompressionBombShield`:
  - Maksimum genişleme oranı: 100x (örn. 100 KB veri 10 MB'tan fazla açılamaz).
  - Mutlak sınır: 64 MB. Sınır aşıldığında işlem anında kesilir ve `HttpError::DecompressionBombDetected` fırlatılır.

### 2.4 DNS Önbellekleme, DoH ve Gizlilik
- **Varsayılan Davranış:** Sistem DNS çözümleyicisi + yerel TTL önbelleği (`DnsCache`).
- **DoH (DNS-over-HTTPS):** Opsiyonel olarak yapılandırılabilir (`DohPolicy::Disabled`, `DohPolicy::Opportunistic`, `DohPolicy::Strict`).
- **Captive Portal Koruması:** DoH Strict modda dahi olsa, otel/havaalanı captive portallarına takılma durumunda sistem DNS'i ile portal açılış sayfası doğrulanır.
- **Proxy Desteği:** Sistem proxy tespiti, manuel HTTP/HTTPS proxy ve SOCKS5 yapılandırması.

### 2.5 HSTS İlkeleri ve Önceden Yükleme (Preload)
- `Strict-Transport-Security: max-age=...; includeSubDomains; preload` başlığı ayrıştırılır.
- Yaygın güvenli etki alanları için yerleşik preload listesi (`HstsPreloadList`).
- HSTS listesine giren ana makinelere HTTP üzerinden yapılan istekler soket açılmadan doğrudan `https://` şemasına terfi ettirilir.

---

## 3. Güvenlik, Platform Şeffaflığı ve Geriye Uyumluluk

1. **%100 Safe Rust:** Tüm HTTP/2 çerçeveleme, QUIC durum makineleri, DNS ayrıştırma ve önbellek algoritmaları %100 Safe Rust garantisiyle uygulanır.
2. **Çapraz Platform Şeffaflığı:** Windows üzerinde WinSock/TCP, Linux üzerinde epoll/POSIX, macOS üzerinde kqueue uyumlu soket soyutlaması korunur. Test sunucusu ve istemci yerel makinede doğrulanır.
3. **W3C Fetch Uyumluluğu:** `Request`, `Response`, `Headers` ve `fetch()` API'si şeffaf biçimde yeni protokol ve önbellek yığını üzerinden çalışır.
