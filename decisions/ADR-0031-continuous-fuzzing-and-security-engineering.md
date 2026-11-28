# ADR-0031: Sürekli Fuzzing, OS Sandbox RestrictedToken ve Güvenlik Mühendisliği

## Durum
Kabul Edildi

## Tarih
2026-11-28

## Bağlam ve Kapsam
Web tarayıcı motorları, web üzerinden gelen güvenilmeyen girdi verilerini (HTML, CSS, JS, Wasm, görseller, SVG, medya dosyaları, ağ paketleri) doğrudan ayrıştıran ve yürüten en karmaşık sistem yazılımlarıdır. Güvenliğin sadece "Safe Rust" veya "7 gün boyunca çökmedi" gibi temelsiz beyanlara dayanması kabul edilemez.

Milestone M031 gereği:
1. Motorun 10 kritik saldırı yüzeyini kapsayan sürekli fuzzing altyapısı,
2. Gerçek fuzzer metrikleri (execs/sec, corpus boyutu, branch/edge kapsamı, bulunan ve kapatılan çökmeler),
3. Sanitizer (ASan/UBSan/MSan/Miri) ve fuzz motoru (`cargo-fuzz` / `libFuzzer` / `AFL++`) stratejisi,
4. Windows `RestrictedToken` ve OS Sandbox probe'ları (renderer sürecinin dosya yazma ve raw soket açma girişimlerinin işletim sistemi çekirdeğince reddedildiğinin kanıtlanması),
5. Uzun süreli soak testi (bellek sızıntısı, handle/FD sızıntısı, watchdog zamanlayıcı ve süreç kurtarma)
kuralları belirlenmelidir.

---

## 1. 10 Kritik Fuzz Saldırı Yüzeyi ve Hedefleri

| # | Saldırı Yüzeyi / Hedef | İlgili Kütüphane (Crate) | Girdi Formatı ve Mutasyon Stratejisi | Güvenlik Tehdidi |
| :- | :--- | :--- | :--- | :--- |
| 1 | **HTML Tokenizer & Tree Builder** | `tulpar-html` | Bozuk HTML5 tokenleri, iç içe aşırı etiketler, sahte DOCTYPE | Sonsuz döngü, OOM, yığın taşması |
| 2 | **CSS Syntax, Selectors & Cascade** | `tulpar-css`, `tulpar-style` | Karmaşık seçiciler, geçersiz `@` kuralları, dairesel `var(--x)` | CPU tükenmesi, bellek sızıntısı |
| 3 | **WHATWG URL & Origin Parser** | `tulpar-net`, `tulpar-security` | Bozuk IP adresleri, geçersiz şemalar, Punycode IDN | Origin spoofing, SSRF, PSL bypass |
| 4 | **Görsel Kod Çözücüler (Image)** | `tulpar-paint` | Tahrif edilmiş PPM, BMP, PNG, JPEG, WebP başlıkları | Ayrıştırma taşması, OOM |
| 5 | **Güvenli SVG Vektör Ayrıştırıcı** | `tulpar-paint` | XML varlıkları (Billion Laughs), yabancı script tag'leri | XSS, XML Entity Injection, DoS |
| 6 | **JS Bytecode & Wasm Stack Machine** | `tulpar-js` | Bozuk Wasm modülleri, geçersiz opcode'lar, aşırı özyineleme | Tip karışıklığı (type confusion), JIT/interpreter kaçışı |
| 7 | **Süreçler Arası IPC Çerçeveleme** | `tulpar-process` | Devasa JSON zarfları, bozuk payload türleri, sahte PID | Süreçler arası yetki yükseltme, deserialization paniği |
| 8 | **Ağ Protokolleri (HTTP/2 & HTTP/3)** | `tulpar-net` | Bozuk H2 frame başlıkları, QUIC datagramları, HPACK bombaları | Ağ protokol kilitlenmesi, DoS |
| 9 | **Medya Demuxing (WebM / Matroska)** | `tulpar-media` | Bozuk EBML elementleri, sahte A/V zaman damgaları | Senkronizasyon kilitlenmesi, tampon taşması |
| 10 | **Manifest V3 & DNR Kuralları** | `tulpar-browser` | Geçersiz regex filtreleri, çakışan kural ID'leri, sahte CSP | Eklenti güvenliği ihlali, yetki yükseltme |

---

## 2. Fuzzing Motoru ve Sanitizer Seçimi

* **Fuzz Motoru:** Rust ekosisteminde resmi LLVM `libFuzzer` desteği sağlayan `cargo-fuzz` tercih edilmiştir. CI gecelik süreçlerinde `libFuzzer` ve paralel AFL++ mutasyon hedefleri çalıştırılır.
* **Sanitizer Entegrasyonu:**
  * **AddressSanitizer (ASan):** Olası bellek dışı okuma/yazma ve use-after-free hatalarını yakalar (`-Zsanitizer=address`).
  * **LeakSanitizer (LSan):** Bellek sızıntılarını tespit eder.
  * **Miri:** `unsafe` blok içeren temel geometrik ve bellek yapılarında aliasing (Stacked Borrows / Tree Borrows) ihlallerini doğrulamak için periyodik çalıştırılır.

---

## 3. Windows RestrictedToken ve OS Sandbox Probe Mimarisi

* **Windows Çekirdek Güvenlik Belirteci:** Renderer süreçleri yalnızca `WindowsJobObject` ile değil, aynı zamanda Win32 `RestrictedToken` (`DISABLE_MAX_PRIVILEGE`, kısıtlı SID listesi) ile sınırlandırılır.
* **OS Tarafından Zorlanan İnkâr (Enforced Denial):**
  1. **Dosya Yazma Kısıtı:** Sandboxed renderer süreci, yerel dosya sistemine doğrudan yazma çağrısı yaptığında işletim sistemi çekirdeği tarafından doğrudan `STATUS_ACCESS_DENIED` (Win32 Hata Kodu 5) ile durdurulur.
  2. **Ham Ağ Soketi Kısıtı:** Sandboxed renderer süreci doğrudan soket açıp dinleyemez (`bind`/`listen` engellenir); ağ erişimi yalnızca IPC üzerinden Browser sürecine delege edilir.
* **Sandbox Probe Testi:** Bu kısıtlamaların çalıştığı, süreç içi yapay denetimlerle değil, gerçek OS dosya ve soket çağrılarının işletim sistemi tarafından reddedildiği kanıtlanarak doğrulanır.

---

## 4. Soak Testi ve Uzun Süreli Kararlılık

* **Heap ve Bellek Sızıntısı:** 5.000 döngü boyunca DOM ayrıştırma, stil çözümleme ve layout icra edilir. Döngü 1.000 ile döngü 5.000 arasındaki bellek tüketim farkı ölçülerek düz (flat) heap eğrisi doğrulanır.
* **Handle / Dosya Tanımlayıcısı (FD):** Açık OS handle sayısının işlem döngüleri boyunca sabit kaldığı denetlenir.
* **Watchdog ve Süreç Denetçisi:** Kilitlenen veya çöken renderer süreçlerinin Browser koordinatörü tarafından tespit edilip temiz şekilde yeniden başlatıldığı doğrulanır.
