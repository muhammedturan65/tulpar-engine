# ADR-0010: Tipografi, Görseller, Form Kontrolleri ve Çok Platformlu Erişilebilirlik (Accessibility) Mimarisi

## Durum
Onaylandı (Milestone M016)

## Bağlam
Tulpar Engine M015 ile modern CSS Flexbox, Grid ve Kutu Modeli düzen yeteneklerini kazanmıştır. Ancak gerçek dünyadaki web sayfaları; çok dilli karmaşık tipografi (RTL, Arapça bağlamlı glif şekillendirme, CJK, Emoji), modern görsel formatları (PNG, JPEG, WebP, AVIF, SVG) ve bunların güvenlik sınırları, interaktif form kontrolleri (metin alanları, seçim kutuları, caret, odaklanma, klavye gezintisi, IME desteği) ve ekran okuyucu/erişilebilirlik köprüleri (Accessibility Tree - AX Tree) olmaksızın tam bir tarayıcı motoru deneyimi sunamaz.

## Kararlar

### 1. Tipografi ve Metin Şekillendirme (HarfBuzz Alternatifi Yerli Mimari)
- **HarfBuzz Bağımlılık Değerlendirmesi:**
  - HarfBuzz endüstri standardı bir C++ metin şekillendiricidir; ancak C/C++ FFI bağımlılığı, çapraz derleme zorlukları ve bellek güvenliği audit yükü getirir.
  - **Karar:** Tulpar Engine içinde 100% Safe Rust prensibini korumak üzere modüler bir `FontShaper` mimarisi kurulur. Gelecekte HarfBuzz FFI eklenebilecek şekilde bir soyutlama katmanı (`ShapingEngine` trait) sağlanır.
- **Çok Dilli Metin ve Bidi Desteği:**
  - Unicode Çift Yönlü Algoritması (UAX #9 - Unicode Bidirectional Algorithm) tabanlı yön analizi (LTR/RTL run segmentation).
  - Arapça bağlamlı şekillendirme (Arabic contextual shaping: Isolated, Initial, Medial, Final glif durumları).
  - CJK ideografik genişlik ve Emoji sekansları (ZWJ ve varyasyon seçicileri) için özel run ayrıştırma.
- **Yazı Tipi Yönetimi (@font-face & Font Cache):**
  - Sistem yazı tipi keşfi ve yedekleme zinciri (`sans-serif`, `serif`, `monospace`, `emoji`).
  - `@font-face` tanımları için güvenli bellek içi yazı tipi önbelleği (`FontCache`).
- **İmleç ve Seçim Geometrisi:**
  - Karakter ofsetlerinden piksel koordinatlarına (`x, y, height`) çift yönlü eşleme (hit-testing).

### 2. Görsel Çözümleme ve Güvenlik Sınırları (Image Pipeline)
- **Format Matrisi:** PNG, JPEG, WebP, AVIF, BMP ve SVG destek matrisi açıkça belgelenir.
- **Sıkıştırma Bombası Koruması (Decompression Bomb Defense):**
  - Maksimum çözünürlük sınırı: `16,384 x 16,384` piksel.
  - Maksimum açılmış ham RGBA bellek sınırı: `256 MB`.
  - Başlık analizi (sniffing) aşamasında bu sınırları aşan görseller anında bellek tahsisatı yapılmadan reddedilir.
- **EXIF Yönlendirme:** 1-8 arasındaki EXIF oryantasyon bayrakları çözümlenerek doğru dönüş matrisi uygulanır.
- **SVG Güvenlik Politikası:** Harici ağ istekleri (SSRF ve gizlilik ihlallerini önlemek için) engellenir; yalnızca satır içi (inline) ve data-URI kaynakları işlenir.
- **Renk Yönetimi (Color Management):** sRGB varsayılan olmak üzere Display P3 ve ICC profil meta verisi ayrıştırma altyapısı kurulur.

### 3. Form Kontrolleri (Painted vs Native Controls)
- **Değerlendirme:** OS yerel bileşenleri (Win32, Cocoa, GTK) her platformda farklı görsel çıktılar üretir, CSS ile tam biçimlendirilemez ve headless/GPU compositor hattına doğrudan entegre olamaz.
- **Karar:** Tüm form kontrolleri (`input`, `textarea`, `select`, `button`, `checkbox`, `radio`) Tulpar tarafından display list üzerinden çizilen (**painted controls**) mimariyle uygulanır.
- **Klavye, Odak ve IME:**
  - Odak halkası (`focus ring`), sekme sırası (`tabindex`), tuş olayları (Backspace, Delete, Ok tuşları, Home/End).
  - Çok dilli giriş için IME kompozisyon durum makinesi (`ImeState`: None, Composing, Committed).
  - Form doğrulama (validation): `required`, uzunluk kısıtlamaları ve temel desen denetimleri.

### 4. Erişilebilirlik Ağacı (AX Tree) ve Platform Köprüleri
- **AX Tree Modeli:**
  - DOM ve Düzen Parça Ağacından türetilen anlamsal erişilebilirlik düğümleri (`AxNode`).
  - W3C ARIA 1.2 uyumlu roller (`AxRole`: Document, WebArea, Button, Checkbox, Radio, TextInput, TextArea, Heading, Link, Image, Table, Row, Cell vb.).
  - Durumlar (`AxState`: Focused, Checked, Disabled, ReadOnly, Required, Invalid vb.).
  - Canlı bölgeler (`live regions: polite | assertive`).
- **Platform Köprüleri (Platform Accessibility Bridges):**
  - `PlatformAccessibilityBridge` trait'i tanımlanır.
  - **Windows:** Yerel UI Automation (UIA) köprü bağlayıcısı (`WindowsUiaBridge`).
  - **Linux / macOS:** CI ve çapraz platform uyumluluğu için mock/headless köprü bağlayıcıları (`LinuxAtSpiBridge`, `MacOsAccessibilityBridge`).
  - Destek matrisinde dürüst bildirim: "Windows yerel doğrulanmış; Linux ve macOS CI mock köprüsü hazır".

## Sonuçlar
- **Artılar:** Harici C++ bağımlılığı olmaksızın 100% Safe Rust garantisi, çok dilli metin ve RTL desteği, endüstri standardı form etkileşimi, ekran okuyucu uyumluluğu.
- **Ödünleşimler:** İleri seviye HarfBuzz ligatürlerinin tamamı ve tam HarfBuzz FFI entegrasyonu ilerleyen büyük sürümlere modüler bir eklenti olarak bırakılmıştır.
