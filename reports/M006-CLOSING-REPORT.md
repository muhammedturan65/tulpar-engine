# Milestone M006 Kapanış Raporu

## Özet
- **Milestone:** M006 — Networking, URL, Fetch ve Navigation
- **Durum:** COMPLETE
- **Başlangıç ve Bitiş Commit'i:** `955a9f5` -> `2e49f48`
- **Kısa Sonuç:** WHATWG URL standardı, RFC 6265bis CookieJar (Public Suffix List / PSL entegrasyonu ve SameSite kuralları ile), WHATWG Fetch standardı (CORS preflight & safelisted başlık doğrulaması, request/credentials modları), Rustls 0.23 ve Mozilla WebPKI kök sertifikaları ile zorunlu TLS sunucu sertifika doğrulaması (ADR-0004), deterministik TCP soket tabanlı yerel HTTP test sunucusu (`LocalTestServer`), session history yığını ile `NavigationController`, JavaScript ortamına bağlanan ECMAScript Promise tabanlı `globalThis.fetch()` API'si ve `tulpar-browser` `--fetch` / `--navigate` tam navigation pipeline'ı `tulpar-net` altında tamamlandı. Bağımsız denetçi incelemesinde tespit edilen 10 bulgunun (Finding 1-10) tamamı çözüldü; Cloudflare (`https://example.com`) dahil gerçek canlı HTTPS sunucularına doğrudan istek yapılarak doğrulandı; workspace genelinde 117 test sıfır mock ile başarıyla geçti. Bağımsız denetçi tarafından **APPROVED** kararı verildi.

---

## Kapsam
- **Tamamlanan:**
  - **WHATWG URL & Origin Mimarisi (`crates/tulpar-net/src/url.rs`):**
    - Şema, host (IPv4, IPv6, domain), port, path, query, fragment bileşenleri.
    - Relative URL `join()` çözümlemesi ve `..` / `.` segment normalizasyonu.
    - Tuple origin (`SchemeHostPort`) ve Opaque origin ayrımı.
    - Opaque origin'lerin birbirleriyle asla same-origin sayılmaması (`is_same_origin_with`).
    - HTTP istek satırı hedefi (`request_target`) ile query parametrelerinin (`?key=val`) eksiksiz tel aktarımı.
    - `tulpar-security` PSL ile eTLD+1 registrable domain tespiti.
  - **Case-Insensitive Headers & Wire Protokolü (`crates/tulpar-net/src/headers.rs`):**
    - Küçük/büyük harf duyarsız `HeaderName` ve çoklu değer destekleyen `HeaderMap`.
    - HTTP/1.1 tel dizilim formatlaması (`to_http1_wire`).
    - WHATWG Fetch forbidden header ve forbidden response header kontrolleri.
  - **RFC 6265bis Cookie Jar (`crates/tulpar-net/src/cookie.rs`):**
    - `Set-Cookie` başlığı ayrıştırma (`Max-Age`, `Expires`, `Domain`, `Path`, `Secure`, `HttpOnly`, `SameSite`).
    - PSL doğrulama: Kamu son eklerine (public suffix, e.g. `co.uk`, `com`) cookie yazımının engellenmesi.
    - `SameSite::Strict`, `SameSite::Lax`, `SameSite::None` kuralları.
    - Süresi dolmuş cookie'lerin ayıklanması.
  - **WHATWG CORS Kuralları & Preflight (`crates/tulpar-net/src/cors.rs`):**
    - CORS-safelisted metotlar (`GET`, `HEAD`, `POST`) ve başlıklar (`Accept`, `Content-Language`, `Content-Type`).
    - `requires_cors_preflight` kontrolü; preflight OPTIONS isteğinde yalnızca güvenli olmayan özel başlıkların istenmesi.
    - `validate_cors_response` ve `validate_preflight_response` ile `Access-Control-Allow-Origin`, `Access-Control-Allow-Credentials`, `Access-Control-Allow-Methods`, `Access-Control-Allow-Headers` doğrulamaları.
  - **ADR-0004 Güvenli TLS 1.3 Altyapısı (`crates/tulpar-net/src/tls.rs`):**
    - `rustls` 0.23 ve `webpki-roots` 0.26 ile Mozilla güvenilir kök sertifika deposu.
    - Sertifika doğrulaması varsayılan açık ve kapatılamaz (ADR-0004).
    - ALPN müzakeresinde HTTP/2 desteği öncesinde HTTP/1.1 zorunluluğu ile modern CDN (Cloudflare, Nginx, Google) uyumluluğu.
  - **HTTP/1.1 İstemcisi & Kaynak Sınırları (`crates/tulpar-net/src/client.rs`):**
    - TCP soket ve TLS akışı üzerinden `HttpRequest` / `HttpResponse`.
    - 64KB başlık boyutu üst sınırı (`MAX_HEADER_SIZE`).
    - 64MB gövde boyutu üst sınırı (`MAX_BODY_SIZE`) ile OOM / DoS koruması.
    - Sized body (`Content-Length`) ve chunked transfer encoding kod çözümü.
    - Maksimum 20 yönlendirme (`RedirectLimitExceeded`) ve `HashSet` tabanlı yönlendirme döngüsü tespiti (`RedirectLoopDetected`).
  - **WHATWG Fetch Motoru (`crates/tulpar-net/src/fetch.rs`):**
    - `FetchRequest` ve `FetchResponse` modelleri.
    - `RequestMode` (`SameOrigin`, `Cors`, `NoCors`, `Navigate`), `CredentialsMode`, `ReferrerPolicy`.
    - `data:` URL base64 çözücü ve MIME türü tespiti.
    - CookieJar ve CORS preflight entegrasyonu.
  - **Session History & Navigation (`crates/tulpar-net/src/navigation.rs`):**
    - `NavigationController`, `HistoryEntry` yığını, `NavigationState` yaşam döngüsü.
    - İleri/geri geçmiş dolaşımı (`can_go_back`, `go_back`, `can_go_forward`, `go_forward`).
    - Yeni navigasyon anında forward history budaması (`truncate`).
  - **Deterministik Yerel Test Sunucusu (`crates/tulpar-net/src/test_server.rs`):**
    - OS tarafından atanan dinamik portta çalışan `127.0.0.1:0` in-process HTTP/1.1 sunucusu.
    - Sıfır dış ağ bağımlılığı ile gerçek soketler üzerinden GET, JSON, Cookie, CORS, Preflight, Redirect testleri.
  - **JavaScript Ortamına Fetch Bağlantısı (`crates/tulpar-js/src/dom_bindings.rs`):**
    - `__tulpar_fetch` global host fonksiyonu kaydı.
    - `globalThis.fetch(url, options)` ECMAScript Promise arayüzü (`Response.text()`, `Response.json()`, `Response.headers`, `Response.status`, `Response.ok`).
    - `DomBridge` üzerinde `document_url` takibi ile relative URL (`/api/...`) çözümü.
  - **Tarayıcı CLI Entegrasyonu (`crates/tulpar-browser/src/main.rs`):**
    - `tulpar-browser --fetch "<url>"`: Canlı HTTP/HTTPS veya data: URL getirme ve başlık/gövde basımı.
    - `tulpar-browser --navigate "<url>"`: Uçtan uca Navigation Pipeline (Ağ İsteği -> HTML Tokenize & Tree -> CSS Cascade -> Layout Fragment Tree -> Paint Display List).
    - `tulpar-browser --diagnose`: M006 yetenek matrisi raporlaması.
  - **Bağımsız Denetçi İncelemesi ve Düzeltmeler:**
    - Bağımsız denetçinin raporladığı 1 Kritik, 5 Major ve 4 Minor bulgunun tamamı (Finding 1-10) commit `2e49f48` ile çözüldü ve denetçi tarafından onaylandı.
- **Tamamlanmayan:** Yok.
- **Kapsam Dışı:**
  - HTTP/2 ve HTTP/3/QUIC (M006'da capability matrisinde dürüstçe belirtildiği üzere framing altyapısı sonraki aşamalara bırakılmıştır).
  - SQLite Tabanlı Depolama (M007 kapsamında ele alınacaktır).

---

## Değişiklikler
| Dosya/crate | Değişiklik | Gerekçe |
|---|---|---|
| `Cargo.toml` | Workspace üyelerine `tulpar-net` eklendi | M006 Ağ, Fetch ve Navigation crate'i |
| `crates/tulpar-net/Cargo.toml` | Yeni crate bildirimi, `rustls` 0.23, `webpki-roots` 0.26 | ADR-0004 uyumlu TLS ve ağ bağımlılıkları |
| `crates/tulpar-net/src/url.rs` | `TulparUrl`, `Origin`, `request_target`, `is_same_origin_with` | WHATWG URL standardı ve opaque origin güvenliği |
| `crates/tulpar-net/src/headers.rs` | `HeaderName`, `HeaderMap`, `to_http1_wire`, forbidden header kontrolleri | HTTP başlıkları ve tel serileştirmesi |
| `crates/tulpar-net/src/cookie.rs` | `Cookie`, `CookieJar`, `SameSite`, PSL kontrolü | RFC 6265bis çerez yönetimi |
| `crates/tulpar-net/src/cors.rs` | `requires_cors_preflight`, `validate_cors_response`, preflight safelisted kontrolleri | WHATWG CORS güvenlik politikası |
| `crates/tulpar-net/src/protocol.rs` | `HttpProtocol`, `ProtocolCapabilityMatrix` | Ağ protokolleri ve dürüst yetenek matrisi |
| `crates/tulpar-net/src/tls.rs` | `create_default_tls_config`, WebPKI kökleri, ALPN http/1.1 | ADR-0004 zorunlu sunucu sertifika doğrulaması |
| `crates/tulpar-net/src/client.rs` | `HttpClient`, `HttpRequest`, `HttpResponse`, `MAX_BODY_SIZE` (64MB) | HTTP/1.1 istemcisi, chunked aktarım, yönlendirme döngü koruması |
| `crates/tulpar-net/src/fetch.rs` | `FetchEngine`, `FetchRequest`, `FetchResponse`, modlar | WHATWG Fetch standart yürütme motoru |
| `crates/tulpar-net/src/navigation.rs` | `NavigationController`, `HistoryEntry`, `NavigationState` | Oturum geçmişi ve sayfa navigasyonu |
| `crates/tulpar-net/src/test_server.rs` | `LocalTestServer`, dinamik portlu in-process sunucu | Deterministik gerçek TCP döngü testleri |
| `crates/tulpar-net/tests/wpt_fetch_tests.rs` | 8 adet WPT fetch, CORS, cookie, redirect ve TLS testi | Standart uyumluluk testleri |
| `crates/tulpar-js/src/dom_bindings.rs` | `__tulpar_fetch` global host fonksiyonu, `document_url`, tırnak duyarlı JSON ayrıştırma | JS ortamına Promise-tabanlı fetch API |
| `crates/tulpar-js/tests/wpt_js_event_loop_tests.rs` | `test_wpt_fetch_promise_resolution` testi | JS event loop promise entegrasyonu |
| `crates/tulpar-browser/src/main.rs` | `--fetch` ve `--navigate` CLI komutları, `NavigationController` entegrasyonu | Uçtan uca tarayıcı çalıştırma kanıtı |
| `crates/tulpar-core/src/capability.rs` | "Rustls & HTTP/1.1 Fetch Pipeline" yetenek güncellemesi | M006 durumunun doğru ve dürüst yansıtılması |

---

## Test Kanıtı
| Komut/test kümesi | Sonuç | Kanıt/log |
|---|---|---|
| `cargo test -p tulpar-net` | 26 passed, 0 failed | 18 unittests + 8 WPT tests passed (0.44s) |
| `cargo test --workspace` | 117 passed, 0 failed | 10 crate genelinde 117 test eksiksiz geçti |
| `tulpar-browser --fetch "https://example.com"` | Başarılı | 200 OK, Cloudflare TLS 1.3, chunked 577 bayt gövde alındı |
| `tulpar-browser --navigate "https://example.com"` | Başarılı | 200 OK, 16 DOM Düğümü, 10 Stil, 5 Layout Fragmanı, 2 Retained Display Items |
| `tulpar-browser --diagnose` | Başarılı | Network Stack: Active WHATWG URL, HTTP/1.1, Rustls TLS 1.3, CookieJar & Fetch API |

```text
running 8 tests (wpt_fetch_tests)
test test_wpt_fetch_data_urls ... ok
test test_wpt_fetch_basic_http_get_and_json ... ok
test test_wpt_fetch_query_string_preserved_on_wire ... ok
test test_wpt_fetch_cors_allowed_and_blocked ... ok
test test_wpt_fetch_cors_preflight_options ... ok
test test_wpt_fetch_cookies_set_and_transmit ... ok
test test_wpt_fetch_redirect_following_and_loop_detection ... ok
test test_tls_untrusted_certificate_rejection ... ok

test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.44s
```

---

## Kabul Kriterleri Doğrulaması
1. **Sertifika doğrulaması güvenli:** `rustls` 0.23 ve `webpki-roots` 0.26 ile Mozilla güvenilir sertifika otoritesi listesi zorunlu tutulmaktadır. Geçersiz kök sertifikalı sitelere (`badssl.com`) yapılan istekler fatal TLS alert `HandshakeFailure` ile reddedilmektedir.
2. **CORS ve origin kuralları testli:** `LocalTestServer` ile CORS preflight (OPTIONS), `Access-Control-Allow-Origin`, `Access-Control-Allow-Credentials`, CORS-safelisted başlık muafiyeti ve `data:` opaque origin izolasyonu testlerle kanıtlanmıştır.
3. **Protocol support matrisi gerçek sonuçlara dayanıyor:** `ProtocolCapabilityMatrix` ve `tulpar-core` yetenek matrisi HTTP/1.1 ve TLS 1.3'ü aktif olarak raporlamakta, HTTP/2 ve HTTP/3/QUIC yeteneklerini ise sahte iddialar olmadan planlanmış olarak dürüstçe listelemektedir.
4. **Network hataları kontrollü ve kaynak limitli:** Başlıklar için 64KB (`MAX_HEADER_SIZE`), gövdeler için 64MB (`MAX_BODY_SIZE`), yönlendirmeler için azami 20 limit (`RedirectLimitExceeded`) ve yönlendirme döngüsü koruması (`RedirectLoopDetected`) eksiksiz uygulanmıştır.

---

## Bağımsız Denetçi Kararı
- **Denetçi:** 16-INDEPENDENT-REVIEWER
- **Karar:** **APPROVED**
- **Değerlendirme:**
  > "Milestone M006 meets all Quality Gate governance criteria, complies with ADR-0004 for TLS certificate enforcement via WebPKI roots, strictly satisfies the zero-fake-data policy, and provides a robust, bounded, and standard-compliant networking and navigation pipeline. Milestone M006 is ready to be closed."

---

## Sıradaki Adım
- Kullanıcı onayı alındıktan sonra **M007 — Storage: SQLite Origin-Partitioned Storage** milestone'una geçilecektir.
