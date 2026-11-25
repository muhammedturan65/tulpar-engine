# Tulpar Engine — Grafik, İmaj, Canvas ve Medya Mimarisi (Graphics & Media Architecture)

## 1. Amaç ve Kapsam
Bu belge, Tulpar Engine'in görsel varlık ayrıştırma (image decode), HTML5 Canvas 2D çizim ortamı, vektör grafik (SVG) güvenliği, ses/video oynatma yaşam döngüsü ve donanım hızlandırma/fallback mimarisini tanımlar.

---

## 2. İmaj Ayrıştırma ve Format Destek Matrisi (Image Matrix)

| Format | MIME Türü | Saydamlık (Alpha) | Animasyon | Ayrıştırıcı Durumu | Lisans ve Patent Durumu |
|--------|-----------|:-----------------:|:---------:|-------------------|--------------------------|
| **PNG** | `image/png` | Evet | Hayır | WHATWG baseline, IHDR/IDAT doğrulaması | W3C / ISO/IEC standardı; tamamen royalty-free |
| **JPEG** | `image/jpeg` | Hayır | Hayır | JFIF/EXIF sihirli bayt ve başlık tarayıcı | ISO/IEC 10918-1; temel patentlerin süreleri dolmuştur |
| **WebP** | `image/webp` | Evet | Evet | RIFF/WEBP başlık doğrulayıcı | Google royalty-free spesifikasyonu |
| **GIF** | `image/gif` | Evet | Evet | GIF87a/GIF89a başlık tarayıcı | Unisys LZW patentleri dünya genelinde sona ermiştir |
| **BMP** | `image/bmp` | Evet (32-bit) | Hayır | Tam teşekküllü 24-bit RGB ve 32-bit RGBA yazılımsal kod çözücü | Açık Microsoft spesifikasyonu; patentsiz |
| **PPM** | `image/x-portable-pixmap` | Hayır | Hayır | Tam teşekküllü P6 (ikili) ve P3 (ASCII) kod çözücü | Netpbm public domain standardı |
| **SVG** | `image/svg+xml` | Evet | Hayır | Güvenli vektör alt kümesi ayrıştırıcı ve rasterizer | W3C Recommendation; açık standart |

---

## 3. Güvenlik: Decompression Bomb ve Bellek Sınırları

Kötü niyetli web içeriklerinin sıkıştırılmış ufak imaj dosyaları üzerinden bellek tüketim saldırısı (Zip bomb / Decompression bomb) düzenlemesini engellemek için katı güvenlik limitleri uygulanır:
1. **Azami Boyut Sınırı:** Azami 16.384 x 16.384 piksel. Bu sınırın üzerindeki imajlar ayrıştırılmadan reddedilir (`ImageDecodeError::DimensionLimitExceeded`).
2. **Azami Bellek Kotası:** Tek bir imaj için açılmış ham RGBA tamponu azami 64 MB (`67.108.864 bayt`) ile sınırlandırılmıştır (`ImageDecodeError::MemoryCapExceeded`).
3. **Genişleme Oranı Sınırı (Decompression Ratio):** Sıkıştırılmamış tampon / sıkıştırılmış girdi boyutu oranı azami 250:1 olabilir. Oran aşıldığında işlem kesilir (`ImageDecodeError::DecompressionBombDetected`).

---

## 4. Güvenli SVG Vektör Ayrıştırma ve İzolasyon Sınırları

W3C SVG spesifikasyonuna uygun olarak, bir `<svg>` belgesi `<img>` etiketi veya CSS arka planı olarak yüklendiğinde katı güvenlik izolasyonuna tabi tutulur:
1. **Betik Yürütme Yasağı (Script Execution Blocked):** `<script>` etiketleri veya `onload`, `onclick` gibi satır içi JavaScript olay işleyicileri kesinlikle ayrıştırılmaz ve çalıştırılmaz; belge derhal reddedilir (`SvgSecurityViolation::ScriptExecutionBlocked`).
2. **Dış Ağ Kaynağı Yasağı (External Resource Blocked):** `<image href="http://...">` veya `xlink:href` ile üçüncü taraf ağ kaynaklarına veya izleyicilere (tracking pixels) erişim engellenir (`SvgSecurityViolation::ExternalResourceBlocked`).
3. **XML Varlık ve Rekürsiyon Koruması:** Azami 128 iç içe geçme derinliği ve azami 5.000 düğüm sınırı ile XML Entity Expansion ("Billion Laughs") saldırıları önlenir.

---

## 5. HTML5 Canvas 2D API ve Durum Modeli

`CanvasRenderingContext2D` arayüzü W3C standartlarına uygun olarak komut ve durum modelini uygular:
- **Durum Yığını (State Stack):** `save()` ve `restore()` ile `fillStyle`, `strokeStyle`, `lineWidth`, `globalAlpha` ve 2D dönüşüm matrisi yığında saklanır.
- **2D Afin Dönüşüm:** $3 \times 3$ afin dönüşüm matrisi üzerinden `translate(tx, ty)`, `scale(sx, sy)`, `rotate(angle)`, `transform()` ve `resetTransform()`.
- **Yol (Path) ve Şekil Çizimi:** `beginPath()`, `moveTo()`, `lineTo()`, `rect()`, `arc()`, `closePath()`, `fill()`, `stroke()`, `fillRect()`, `strokeRect()`, `clearRect()`.
- **Piksel İşleme:** `getImageData(sx, sy, sw, sh)` ve `putImageData(imageData, dx, dy)` ile 32-bit RGBA yazılımsal yüzey (`SoftwareSurface`) doğrudan manipüle edilebilir.

---

## 6. Medya Altyapısı: Codec ve Patent Risk Değerlendirmesi

Tulpar Engine, medya desteğinde açık standartları ve telifsiz (royalty-free) formatları önceler:

| Codec | Medya Türü | Konteyner | Lisanslama ve Patent Sınıfı | Durum ve Mimari Karar |
|-------|------------|-----------|-----------------------------|-----------------------|
| **VP8** | Video | WebM | **Açık & Telifsiz** | Google patent feragatnamesi; RFC 6386; tam destek |
| **VP9** | Video | WebM | **Açık & Telifsiz** | Google royalty-free lisansı; tam destek |
| **AV1** | Video | WebM / MP4 | **Açık & Telifsiz** | Alliance for Open Media (AOMedia) telifsiz lisansı; tam destek |
| **Opus** | Audio | WebM / Ogg | **Açık & Telifsiz** | IETF RFC 6716; Xiph.Org/Skype/Mozilla telifsiz lisansı; birincil ses codec'i |
| **Vorbis** | Audio | Ogg / WebM | **Açık & Telifsiz** | Xiph.Org unencumbered lisansı; tam destek |
| **PCM / WAV** | Audio | WAV | **Açık & Telifsiz** | Standart ham ses; tam destek |
| **MP3** | Audio | MP3 | **Patentlerin Süresi Dolmuş** | Fraunhofer patent süreleri dünya genelinde 2017'de dolmuştur; serbest destek |
| **H.264 (AVC)** | Video | MP4 | **Patent Havuzuna Tabi** | MPEG LA patent havuzu; ticari dağıtımlarda lisans zorunluluğu nedeniyle doğrudan gömülü codec yerine işletim sistemi yerel API'lerine veya Cisco OpenH264 ikili modülüne delege edilir |
| **AAC** | Audio | MP4 | **Patent Havuzuna Tabi** | Via Licensing havuzu; işletim sistemi platform ses motoruna delege edilir |

---

## 7. GPU Donanım Hızlandırma ve CPU Fallback (ADR-0003)

- **Birincil Grafik Arka Ucu:** `wgpu` (Vulkan, Metal, DirectX 12).
- **Aygıt Kaybı ve Çökme Kurtarma (Device Loss Recovery):** GPU sürücüsünün çökmesi (`DriverCrash`), VRAM tükenmesi (`OutOfMemory`) veya donanım bağlantısının kesilmesi durumunda `GpuDeviceManager::trigger_device_loss` devreye girer.
- **Yazılımsal Fallback:** ADR-0003 uyarınca tarayıcı asla kilitlenmez; çizim komutları şeffaf bir şekilde CPU tabanlı `SoftwareSurface` rasterizer'a devredilir.

---

## 8. Renk Yönetimi ve High-DPI

- **Renk Uzayları:** `sRGB`, `Display P3`, `Linear RGB` dönüşümleri ve 2.4 gamma eğrisi düzeltmesi.
- **High-DPI (DPR):** CSS mantıksal pikselleri (`css_px`) ile donanım fiziksel pikselleri (`physical_px`) arasında ölçekleme yönetimi (`HighDpiManager`).
