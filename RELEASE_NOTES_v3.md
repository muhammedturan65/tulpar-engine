# Tulpar Engine V3 Release Notes (v0.1.0-RC1)

**Tulpar Engine: Bağımsız, Güvenli ve Standartlara Uyumlu Rust Web Tarayıcısı Motoru**  
*The Independent, Memory-Safe Web Browser Engine Built from Scratch in 100% Safe Rust*

---

## 🌟 V3 Genel Bakış (Overview)

Tulpar Engine V3, sıfırdan ve temiz oda (clean-room) mühendisliği prensipleriyle geliştirilmiş, bellek güvenliği garantisi sunan, modern web standartlarına (WHATWG, W3C, TC39, IETF) tam uyumlu bağımsız bir web motorudur. V3 aşaması; temel ayrıştırıcılardan çoklu süreç mimarisine, donanım hızlandırmalı grafik kompozitöründen WebCrypto ve güvenlik kum havuzuna kadar tüm alt sistemlerin kalifikasyonunu ve dağıtım hazırlığını tamamlar.

---

## 🛠️ Temel Mimari ve Alt Sistemler (Architectural Highlights)

### 1. Ayrıştırma ve Biçimlendirme (HTML, CSS, DOM)
- **WHATWG HTML Living Standard:** Tokenizer ve Tree Builder durum makineleri, açık etiket yığını, foster parenting ve DOM Arena ağacı.
- **CSS3 Syntax & Cascade:** CSS Syntax Level 3, Selectors Level 4, Cascade Level 4 özgüllük (specificity) hesaplaması, CSS değişkenleri (`var(--*)`) ve Miras (Inheritance) motoru.
- **Layout & Kutu Modeli:** Blok ve satır içi biçimlendirme bağlamları (BFC / IFC), kenar boşluğu çökmesi (margin collapse), kutu boyutlandırma ve Fragment Tree türetimi.

### 2. Grafik, Kompozisyon ve Donanım Hızlandırma (`tulpar-paint`)
- **Retained Display List:** CSS 2.1 Ek E istifleme bağlamı (stacking contexts) kurallarına göre sıralanmış çizim komutları.
- **GPU Hızlandırma & Donanım Geri Çekilme (Fallback):** `wgpu` tabanlı GPU kompozitörü, aygıt kaybında (`ContextLost`) kesintisiz ve sıfır panik ile CPU `SoftwareSurface` 2D rasterizer'a geçiş (ADR-0003 & ADR-0030).
- **GPU Sürücü Engelleme Listesi (Blocklist):** Sürümlü donanım/sürücü veri tabanı ile kararsız GPU'ları otomatik yazılım rasterizer moduna alma.

### 3. JavaScript, WebAssembly ve Olay Döngüsü (`tulpar-js`)
- **Boa Runtime Adapter:** TC39 ECMAScript uyumlu Boa motor adaptörü (ADR-0002).
- **HTML Event Loop:** Makrogörev ve mikrogörev kuyrukları, `Promise` çözümleme, zamanlayıcılar (`setTimeout`/`setInterval`).
- **WebIDL DOM Köprüsü:** JS çalışma ortamı ile Rust DOM ağacı arasında tip güvenli çift yönlü bağlama.

### 4. Ağ ve Protokol Yığını (`tulpar-net`)
- **WHATWG URL:** Standart URL ayrıştırma, normalizasyon ve köken (Origin) çıkarma.
- **TLS 1.3 & HTTP/1.1:** `rustls` v0.23 ile bellek güvenli sertifika doğrulama, HSTS, CookieJar ve CORS güvenlik kuralları.
- **Modern Protokoller:** HTTP/2 çoklama ve QUIC/HTTP/3 soket doğrulama altyapısı (ADR-0004 & ADR-0028).

### 5. Süreç İzolasyonu ve OS Kum Havuzu (`tulpar-process`)
- **Site İzolasyonu (OOPIF):** Şema bazlı köken (schemeful site) ayrımı ile çapraz köken sayfalarının ayrı süreçlerde çalıştırılması.
- **Windows RestrictedToken:** `DISABLE_MAX_PRIVILEGE` ve SID kısıtlamaları ile işletim sistemi seviyesinde dosya yazımı ve ağ bağlama inkârı (OS Kernel Denied Error 5 / WSAEACCES).
- **Hareketsiz / Donmuş Süreç Kurtarma:** `HungRendererWatchdog` ve `CrashSupervisor` ile çöken sekmeleri otomatik geri yükleme.

### 6. Güvenlik, Gizlilik ve Kriptografi (`tulpar-security`)
- **WebCrypto (ring v0.17):** AES-256-GCM, HMAC-SHA256, SHA-2/SHA-3, CSPRNG ve Ed25519 dijital imza doğrulama (ADR-0027).
- **Güvenlik Politikaları:** CSP Level 3, Mixed Content Blocking, W3C İzinler Yaşam Döngüsü, Hassas Veri Maskeleme ve Parmak İzi Savunmaları.

### 7. Sürekli Fuzzing ve Kararlılık (`tulpar-devtools`)
- **10 Saldırı Yüzeyi:** HTML, CSS, URL, Image, SVG, JS/Wasm, IPC, HTTP/2-3, Media ve Manifest fuzzer hedefleri.
- **Soak Kararlılığı:** Düz bellek eğrisi ile 500+ iterasyonda sıfır kontrolsüz heap/handle sızıntısı.

### 8. Dağıtım, Güncelleme ve Tedarik Zinciri (M032 - ADR-0032)
- **Ed25519 Güncelleme Doğrulama:** Dijital imza kontrolü, SHA256 paket bütünlüğü.
- **Anti-Rollback Koruması:** Sürüm monotonluğu (`target > current`) denetlenerek downgrade saldırıları mutlak olarak engellenir.
- **Staged Rollout & Acil Kill-Switch:** Kanarya dağıtım yüzdesi ve acil durum sürüm iptali.
- **Çift Bölümlü (Dual-Slot A/B) Mimari:** Hatalı başlatmalarda ve çevrimdışı senaryolarda önceki kararlı sürüme sıfır veri kaybıyla dönüş.
- **Yazılım Malzeme Listesi (SBOM):** CycloneDX 1.5 ve SPDX 2.3 standartlarında tam makine okunabilir bağımlılık envanteri.

---

## 📊 Platform Destek Matrisi (Qualification Status)

| Platform | Mimari | Kalifikasyon Durumu | Dağıtım Paketi | Notlar |
| :--- | :--- | :--- | :--- | :--- |
| **Windows** | x86_64 | **Doğrulandı (Locally Verified)** | `.zip`, `.exe` | Windows 10/11 x64 yerel derleme ve testleri tam başarılı. |
| **Windows** | ARM64 | **CI Ready** | `.zip` | Çapraz derleme CI hedefi hazır; yerel ARM donanımı olmadan koşulmadı. |
| **Linux** | x86_64 | **CI Ready / Not run locally** | `.tar.gz`, `.deb` spec | GitHub Actions Ubuntu ortamında derleme ve test hazırlığı tam. |
| **macOS** | Apple Silicon (arm64)| **CI Ready / Not run locally** | `.tar.gz`, `.dmg` spec | GitHub Actions macOS-14 ortamında derleme ve test hazırlığı tam. |
| **macOS** | Intel (x86_64) | **CI Ready / Not run locally** | `.tar.gz` | GitHub Actions macOS-13 ortamında derleme ve test hazırlığı tam. |
| **Android / iOS** | - | **DEFERRED (ADR-0029)** | - | M030 fizibilite kararı gereği masaüstü çekirdeğine yarım kod eklenmedi. |

---

## 🔒 İmzalama ve Tedarik Zinciri Bildirimi (Signing Transparency)

- **Gizli Anahtarlar:** Repoda hiçbir özel anahtar (private key) bulunmaz.
- **Windows Authenticode & Apple Notarization:** Donanım HSM veya ticari EV sertifikası yerel geliştirme ortamında bulunmadığından, yerel release adayları dürüstçe **`Unsigned Local RC / Signing Policy Ready`** olarak etiketlenmiştir. Ticari imzalar yalnızca kurumsal CI yayınlama boru hattında HSM entegrasyonu ile tatbik edilir.

---

## ⚠️ Bilinen Sınırlamalar (Known Limitations)

1. **JavaScript Web Platformu Kapsamı:** Boa ECMAScript motorunun `Proxy`, `Intl` ve karmaşık WebAssembly SIMD operasyonlarındaki bazı alt testleri `PARTIAL` durumundadır.
2. **WebGL2 / WebGPU CTS:** CTS test takımının tam 10.000+ testlik genişletilmiş çalıştırması harici GPU test çiftliği (CTS farm) gerektirdiğinden yerel koşum temsili alt küme ile sınırlıdır.
3. **DRM / EME Kapsam Dışı:** EME (Encrypted Media Extensions) tescilli lisans ve üçüncü parti CDM ikilileri gerektirdiğinden kapsam dışı bırakılmıştır.
