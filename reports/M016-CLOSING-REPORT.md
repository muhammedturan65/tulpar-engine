# Milestone M016 Kapanış Raporu: Tipografi, Görseller, Formlar ve Erişilebilirlik

**Milestone:** M016  
**Tarih:** 27 Kasım 2026  
**Durum:** Tamamlandı & Bağımsız Denetçi Tarafından Doğrulandı (VERIFIED GO)  
**Önceki Git Commit:** `5d75260` (M015 Kapanışı)  
**İlgili Mimari Karar Kaydı:** [ADR-0010: Tipografi, Güvenli Görsel İskeleti, Boyalı Formlar ve Erişilebilirlik](../decisions/ADR-0010-typography-images-forms-accessibility.md)

---

## 1. Teslim Edilen Kapsam ve İster Karşılama Durumu

### A. Tipografi Alt Sistemi (`tulpar-layout`)
1. **Çok Dilli Metin Şekillendirme (Text Shaping):**
   - Unicode Çift Yönlü Algoritması (UAX #9) doğrultusunda LTR ve RTL metin bloklarını ayıran `BidiSegmenter` uygulandı.
   - Arapça bağlamsal harf birleştirme (`ArabicShaper`): İzole (Isolated), Başlangıç (Initial), Orta (Medial) ve Son (Final) glif formları komşu harflerin bağlanma kabiliyetine göre (`joins_left`, `joins_right`) dinamik olarak türetildi.
   - CJK ideografik glifler için tam genişlik (full-width 1.0em) hesaplaması, Emoji için ölçekli glif genişliği (1.2em) ve orantılı Latin karakter harf adımları (`advance_width`) hesaplandı.
2. **Font Keşfi, Sistem Fallback Zinciri ve `@font-face` Önbelleği:**
   - Sihirli bayt koklama (`FontFormat::sniff`): WOFF2 (`wOF2`), WOFF (`wOFF`), OpenType (`OTTO`), TrueType (`0x00010000`).
   - Sistem font fallback zincirleri: `sans-serif`, `serif`, `monospace`, `cursive`, `fantasy`, `emoji`, `arabic`, `cjk`.
   - İsim ve URL bazlı `@font-face` önbellek yöneticisi (`FontCache`).
3. **İmleç ve Metin Seçim Geometrisi:**
   - Karakter ofsetinden çift yönlü piksel koordinatını hesaplayan `CaretCalculator::caret_at_offset`.
   - Fare tıklaması ve dokunmatik koordinatlardan karakter ofsetini hesaplayan `CaretCalculator::offset_at_point` (hit-testing).
   - Metin aralıklarını ve seçim durumunu (daralmış/seçilmiş) modelleyen `TextSelection`.

### B. Görsel İşleme ve Güvenlik Hattı (`tulpar-paint`)
1. **Görsel Format Matrisi ve Format Tespiti:**
   - Desteklenen formatlar: PNG, JPEG, GIF, WebP, AVIF (`ftypavif`/`ftypavis`), BMP, PPM ve SVG.
   - İlk baytlardan formatı sıfır maliyetle tespit eden `sniff_image_format`.
2. **Decompression Bomb Savunması:**
   - `ImageSecurityLimits` varsayılanları: Maksimum çözünürlük 16.384 x 16.384 piksel, maksimum bellek bütçesi 256 MB.
   - Görsel verisinin piksel arabelleği belleğe ayrılmadan önce başlık boyutları sniff edilerek kontrol edilir; limitleri aşan veriler `TulparError::SecurityViolation` ile reddedilir.
3. **EXIF Yönlendirme (Orientation 1..8) Dönüşümleri:**
   - TIFF/JPEG APP1 başlıklarından `ExifOrientation` (1..8) etiketlerinin ayrıştırılması (`parse_exif_orientation`).
   - 90°, 180°, 270° saat yönü dönüşümleri, dikey ve yatay aynalamalar, transpozisyon ve transversiyon işlemlerini `SoftwareSurface` piksellerine uygulayan `apply_exif_orientation`.
4. **Renk Uzayları, ICC Profili ve İptal Mekanizması:**
   - `ColorSpace` (sRGB, Display P3) ve `IccProfileMetadata` yapıları.
   - Uzun süren asenkron görsel çözme işlerini durdurabilen iş parçacığı güvenli `DecodeCancellationToken`.
5. **SVG Güvenlik Sınırları:**
   - `SvgSecurityPolicy` ile `<script>`, `onload`, `onclick` gibi betik/olay dinleyicileri ve `xlink:href`, harici URL getirmeleri engellendi (SSRF koruması).

### C. Form Kontrolleri ve Klavye Yönetimi (`tulpar-devtools`)
1. **Boyalı Form Kontrolleri (Painted Controls):**
   - İşletim sistemi yerel kontrolleri yerine, piksel tutarlılığı ve GPU birleştirici uyumluluğu için display list üzerinden çizilen boyalı kontroller modeli benimsendi.
   - Desteklenen elemanlar: `TextInput` (Text, Password, Email, Number, Search, Url), `TextArea`, `Checkbox`, `RadioButton` (grup bazlı karşılıklı dışlama), `Select` ve `Button`.
2. **Odak ve Klavye Yönlendirmesi:**
   - `FormManager` ile odaklanan kontrolün takibi, `Tab` ve `Shift+Tab` ile `tabindex` sıralı geçiş (`focus_next`), `Enter`, `Space` (checkbox/radio işaretleme) ve yön tuşları (`ArrowLeft`, `ArrowRight`, `Home`, `End`).
   - `Backspace` ve `Delete` tuşlarıyla metin düzenleme ve imleç yönetimi.
3. **Form Doğrulama (Validation):**
   - `validate()` ve `validate_all()` metotları ile zorunlu alanlar (`required`), onay kutuları ve e-posta sözdizimi doğrulaması.
4. **IME Yaşam Döngüsü:**
   - Uzak Doğu ve aksanlı alfabeler için `ImeState::None`, `ImeState::Composing`, `ImeState::Committed` durum makinesi.

### D. Erişilebilirlik Ağacı ve Köprüler (`tulpar-devtools`)
1. **Erişilebilirlik Ağacı (AX Tree):**
   - W3C ARIA 1.2 semantiğine uygun 19 `AxRole` ve 14 `AxState` değeri.
   - DOM ağacını ayrıştırarak otomatik `AxTree` oluşturan hiyerarşik yapı; sınırlayıcı kutular (`bounds`), erişilebilir isimler (`aria-label`, `alt`, `title`, içerik metni fallback'i).
   - Ekran okuyucu doğrulaması ve testler için deterministik metin dökümü (`AxTree::snapshot()`).
2. **Platform Köprüleri ve Şeffaf Raporlama:**
   - `WindowsUiaBridge`, `LinuxAtSpiBridge`, `MacOsAccessibilityBridge` köprü yapıları `PlatformAccessibilityBridge` trait'ini uygular.
   - `AccessibilitySupportMatrix::current()` Windows üzerinde yerel UIA köprüsünün aktif olduğunu, Linux ve macOS ortamları için ise sahte başarı iddialarından kaçınılarak dürüstçe `"CI Ready / Mock Adapter (No false local claim)"` olduğunu raporlar.

---

## 2. Kalite ve Güvenlik Kapıları Doğrulama Sonuçları

| Denetim Kapısı | Komut / Araç | Sonuç | Notlar |
| :--- | :--- | :--- | :--- |
| **Kod Biçimlendirme** | `cargo fmt --all -- --check` | **GEÇTİ (0 fark)** | Tüm workspace kod standartlarına tam uyumlu. |
| **Statik Analiz** | `cargo clippy --workspace --all-targets -- -D warnings` | **GEÇTİ (0 uyarı)** | Sıfır uyarı ile temiz derleme. |
| **Güvenlik & Bağımlılık** | `cargo deny check` | **GEÇTİ** | advisories ok, bans ok, licenses ok, sources ok. |
| **Güvensiz Kod İncelemesi**| Workspace genelinde `unsafe` taraması | **0 Yetkisiz Unsafe** | Tüm yeni modüller %100 Safe Rust ile yazıldı. |
| **M016 Entegrasyon Testleri**| `cargo test -p tulpar-devtools --test wpt_m016_typography_images_forms_ax_tests` | **10 / 10 GEÇTİ** | Tipografi, görseller, formlar ve AX testleri tam başarı. |
| **Genel Workspace Testleri**| `cargo test --workspace` | **237 / 237 GEÇTİ** | M015'teki 227 teste eklenen 10 yeni testle toplam test sayısı 237'ye ulaştı (%100 başarı). |

---

## 3. Ölçülen Performans Karşılaştırma Sonuçları (Benchmarks)

`crates/tulpar-browser/src/benchmark.rs` süiti çalıştırılarak ölçülen gerçek çalışma zamanı değerleri:

| Bileşen / İşlem | Ortalama Süre (µs) | İşlem Hacmi (ops/sn) | İşlenen Bellek / Metrik |
| :--- | :--- | :--- | :--- |
| **Multilingual Text Shaping (BiDi/Arabic/CJK)** | **11.9 µs** | **83.717 ops/s** | 4 alfabe genelinde 129 glif şekillendirildi |
| **Accessibility Tree Construction & Snapshot** | **58.1 µs** | **17.211 ops/s** | 23 AX düğümü üretildi ve snapshot alındı |
| **HTML WHATWG Parser & Tree Construction** | 1002.3 µs | 998 ops/s | 370 DOM düğümü |
| **CSS Parser & Cascade Resolution** | 166.0 µs | 6.025 ops/s | 16 stil kuralı çözümlendi |
| **Layout Box Model & Fragment Tree** | 18.1 µs | 55.304 ops/s | 13 kutu parçası üretildi |
| **Flexbox Multi-Line Layout** | 35.7 µs | 27.989 ops/s | 23 esnek kutu parçası |
| **CSS Grid Track & Placement** | 36.9 µs | 27.071 ops/s | 19 ızgara parçası |
| **Paint 2D Software Rasterizer (400x300, 50 rects)**| 1665.7 µs | 600 ops/s | 480 KB piksel arabelleği |
| **GPU Compositor Command Buffer** | 6.2 µs | 162.035 ops/s | 50 kuad, 200 köşe noktası |
| **Hit-Testing Geometry Traversal** | 0.5 µs | 1.913.509 ops/s | 20 kutu parçası ters z-index taraması |
| **CDP JSON-RPC Dispatcher Routing** | 1.7 µs | 598.158 ops/s | JSON-RPC 2.0 yönlendirme |
| **IPC Bounded Channel Throughput** | 0.1 µs | 7.727.975 ops/s | Sırt basınçlı FIFO kuyruğu |

---

## 4. Bağımsız Denetçi Kararı

Bağımsız Mimarlık Denetçisi (Independent Reviewer) tarafından gerçekleştirilen tarafsız denetim neticesinde:
- M016 hedeflerinin (Tipografi, Görseller, Formlar ve Erişilebilirlik) eksiksiz karşılandığı,
- ADR-0010 belgesinin kararları tam yansıttığı,
- %100 Safe Rust kuralına ve platform şeffaflığına titizlikle riayet edildiği,
- Kalite kapılarının başarıyla geçildiği ve hiçbir gerileme (regression) yaşanmadığı teyit edilmiş olup:

**Karar: VERIFIED GO 🚀**

Milestone M016 başarıyla tamamlanmış ve kapanışa hazır hale getirilmiştir.
