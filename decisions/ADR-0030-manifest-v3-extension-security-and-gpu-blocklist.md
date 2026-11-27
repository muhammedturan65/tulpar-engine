# ADR-0030: Manifest V3 Eklenti Güvenliği, DeclarativeNetRequest ve GPU Sürücü Engelleme Listesi

## Durum
Kabul Edildi

## Tarih
2026-11-28

## Bağlam ve Kapsam
Modern web tarayıcı ekosisteminde kullanıcı deneyimi, gizliliği ve güvenliği büyük ölçüde tarayıcı eklentilerine (extensions) dayanır. Manifest V2'nin izin verdiği engelsiz arka plan sayfaları (`webRequestBlocking`) ve rastgele kod çalıştırma yetenekleri ciddi güvenlik açıklarına ve performans kayıplarına yol açmıştır. Tulpar Engine, modern **Manifest V3 (MV3)** mimarisini benimseyerek:
1. Katı süreç ve origin izolasyonu (`extension://<id>/`),
2. Host ve isteğe bağlı (optional) izin modeli,
3. DeclarativeNetRequest (DNR) kurallı ağ filtreleme motoru,
4. İçerik betikleri (content scripts) için izole JS çalışma uzayları (Isolated Worlds),
5. İmzalı paket doğrulama (Ed25519), sürüm düşürme (downgrade) ve iptal (revocation) koruması,
6. Kararsız ve güvenlik açığı barındıran GPU sürücülerini tespit edip yazılıma güvenli düşüş sağlayan GPU Driver Blocklist
sistemlerini hayata geçirir.

---

## 1. Extension Security & MV3 Mimarisi

### 1.1 Origin ve Süreç İzolasyonu
* **Eklenti Origin Formatı:** Her eklenti benzersiz ve kriptografik olarak türetilmiş bir kimliğe sahiptir: `extension://<extension_id>/`.
* **Süreç Sınırı:** Eklenti arka plan servis çalışanı (service worker) ve eklenti arayüz sayfaları (popup, options), web sitelerinin render süreçlerinden tamamen ayrı, kısıtlı bir eklenti sürecinde çalışır.
* **CSP Kısıtı:** Eklenti sayfaları için katı varsayılan CSP uygulanır:
  `script-src 'self' 'wasm-unsafe-eval'; object-src 'self';`
  Uzak sunucudan dinamik JS yükleme (`<script src="https://...">`) veya `eval()` çağrıları engellenir.

### 1.2 İzin Modeli (Permissions)
* **Declared Permissions:** Yalnızca manifestte açıkça bildirilen API izinleri (`storage`, `alarms`, `declarativeNetRequest`, `tabs`, vb.) kullanılabilir.
* **Host Permissions:** Belirtilen URL desenleri (`https://*.example.com/*`) haricinde eklentilerin çapraz kökenli ağ trafiğine erişimi yasaktır.
* **Privilege Escalation Kalkanı:** Eklenti kodunun izinsiz bir Chrome/WebExtension API'sine erişme girişimi motor düzeyinde yakalanır ve reddedilir.

### 1.3 Content Scripts: İzole Dünyalar (Isolated Worlds)
* **DOM Paylaşımı:** İçerik betikleri sayfa DOM ağacına okuma ve yazma erişimine sahiptir.
* **JS İzolasyonu:** İçerik betiği ve ana sayfa betiği farklı JavaScript yürütme bağlamlarında (`Boa Realm`) çalışır. Ana sayfa betiği eklentinin değişkenlerine, prototiplerine veya eklenti API'lerine erişemez; prototip zehirlemesi (prototype pollution) eklenti bağlamına sızamaz.

### 1.4 DeclarativeNetRequest (DNR) Motoru
* Bloklayıcı `webRequest` yerine, tarayıcı çekirdeğinde verimli kurallarla çalışan DNR:
  * **Kural Limitleri:** Garantili statik kural kotası ve dinamik kural kotası sınırları.
  * **Öncelik Sırası:** Kural çakışmalarında yüksek öncelikli (`priority`) kural kazanır.
  * **Aksiyon Tipleri:** `Block` (engelleme), `Allow` (istisna/izin), `Redirect` (yönlendirme), `ModifyHeaders` (başlık manipülasyonu).
  * **Koşul Eşleme:** URL filtreleri, kaynak tipleri (`main_frame`, `sub_frame`, `script`, `image`, `xmlhttprequest`), ve domain listeleri.

### 1.5 Paket Güvenliği ve İptal Listesi
* **Ed25519 Dijital İmza:** Eklenti paketleri yetkili anahtarla imzalanmalıdır.
* **Downgrade Koruması:** Kurulu sürümden daha düşük veya eşit sürüm numarasına sahip güncellemeler güvenlik gerekçesiyle reddedilir.
* **İptal (Revocation) Listesi:** Güvenlik ihlali tespit edilen eklenti kimlikleri veya imzalayan açık anahtarlar iptal listesi üzerinden anında devre dışı bırakılır.

---

## 2. GPU Sürücü Engelleme Listesi (GPU Driver Blocklist)

### 2.1 Tehdit ve Arka Plan
GPU sürücülerindeki hatalar (örneğin bellek sızıntıları, donanım kilitlenmeleri, mavi ekranlar (BSOD) ve donanım düzeyinde güvenlik açıkları), tarayıcının tüm sistem kararlılığını tehdit edebilir. Tulpar Engine, bilinen sorunlu donanım ve sürücü kombinasyonlarını tespit eden bir mekanizmaya sahip olmalıdır.

### 2.2 Veritabanı ve Eşleşme Mantığı
* **Girdi Parametreleri:**
  * İşletim Sistemi (`Windows`, `Linux`, `macOS`, vb.)
  * Üretici Kimliği (Vendor ID - örn. `0x10DE` NVIDIA, `0x8086` Intel, `0x1002` AMD)
  * Cihaz Kimliği (Device ID)
  * Sürücü Sürüm Aralığı (örn. `< 511.09`)
* **Engelleme / Kısıtlama Eylemleri:**
  * `BlockAllGpu`: Tüm donanım GPU hızlandırmasını kapatır, motoru güvenli CPU `SoftwareSurface` rasterizer moduna geçirir.
  * `DisableFeature(GpuFeature::WebGpu)`: WebGPU hattını kapatır, WebGL ve 2D kompozitörü açık tutar.
  * `DisableFeature(GpuFeature::HardwareDecode)`: Donanım video kod çözmeyi kapatır, yazılım kod çözücüye (FFmpeg/OpenH264) düşer.
  * `DisableFeature(GpuFeature::D3d11ZeroCopy)`: Sıfır-kopyalama doku paylaşımını kapatır.

### 2.3 İmzalı Güncelleme ve Güvenli Geri Düşüş (Fallback)
* Veritabanı güncellemeleri Ed25519 imzası ile doğrulanır; sürüm monoton artmak zorundadır (rollback koruması).
* **Güvenli Fallback:** Bir GPU donanımı veya özelliği engellendiğinde, tarayıcı asla çökmez (`panic` yok); pürüzsüzce CPU yazılım rasterizasyonuna geçer ve `tulpar://gpu` altında kullanıcıya net bir teşhis raporu sunar.
