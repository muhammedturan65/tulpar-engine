# M015 Kapanış Raporu: Modern CSS Düzeni (Flexbox, Grid, Tablolar ve İleri Düzey CSS Değerleri)

## 1. Yönetici Özeti
Milestone M015 başarıyla tamamlanmış, tüm kalite kapılarından geçmiş ve Bağımsız Mimarlık Denetçisi tarafından **VERIFIED GO** kararıyla onaylanmıştır.

Bu aşamada Tulpar Engine; BFC (Blok Formatlama Bağlamı) ve IFC (Satır İçi Formatlama Bağlamı) temellerinin üzerine modern web'in belkemiği olan **Flexbox (W3C CSS Flexible Box Layout Level 1)**, **CSS Grid (W3C CSS Grid Layout Level 1)**, **Tablo Modeli (CSS Table Module Level 3)**, `calc()`, `min()`, `max()`, `clamp()`, `position: sticky`, `gap`, `order`, `float` ve `clear` yeteneklerini sıfır harici C/Rust çalışma zamanı bağımlılığıyla yerli (in-house) ve %100 Safe Rust garantisiyle kazanmıştır.

---

## 2. Mimari Kararlar ve Tasarım
- **ADR-0009:** `decisions/ADR-0009-modern-css-layout-flexbox-grid.md` onaylandı.
  - Harici motor (Taffy) değerlendirildi: DOM/Style ve `FragmentTree` ile impedans uyumsuzluğu, bellek klonlama maliyeti ve cargo-deny lisans/güvenlik riskleri nedeniyle Tulpar bünyesinde doğrudan entegre formatlama bağlamları geliştirilmesine karar verildi.
  - Modüler formatlama bağlamları (`FlexFormattingContext`, `GridFormattingContext`, `TableFormattingContext`) `LayoutEngine` bünyesine entegre edildi.

---

## 3. Tamamlanan İş Paketleri ve Kapsam

### A. Flexbox Düzen Motoru (`crates/tulpar-layout/src/flex.rs`)
- **Yön ve Eksenler:** `flex-direction` (`row`, `row-reverse`, `column`, `column-reverse`) ile ana eksen ve çapraz eksen haritalaması.
- **Satır Kırma (Wrapping):** `flex-wrap: wrap` ve `wrap-reverse` ile çok satırlı esneme ve satır bölme.
- **Esnek Boyutlandırma:** `flex-basis`, `flex-grow` (pozitif alanda büyüme paylaştırma), `flex-shrink` (negatif alanda `shrink * base_size` ağırlıklı daraltma).
- **Sınırlandırmalar:** `min-width`, `max-width`, `min-height`, `max-height` sınırlamaları.
- **Hizalama:**
  - `justify-content`: `flex-start`, `flex-end`, `center`, `space-between`, `space-around`, `space-evenly`.
  - `align-items` ve `align-self`: `stretch`, `flex-start`, `flex-end`, `center`, `baseline`.
  - `align-content`: çok satırlı düzenlerde çapraz eksen satır dağıtımı.
- **Görsel Sıralama:** `order` özelliği ile DOM sırası bozulmadan görsel akışta yeniden sıralama.
- **Aralıklar:** `row-gap`, `column-gap` ve shorthand `gap`.

### B. CSS Grid Düzen Motoru (`crates/tulpar-layout/src/grid.rs`)
- **İz Tanımları (Track Sizing):** Sabit piksel (`px`), yüzdeler (`%`), kesirli birimler (`fr`), `auto`, `repeat(count, pattern)` ve `minmax(min, max)`.
- **Boşluk Dağıtımı:** Sabit izler ve `gap` düşüldükten sonra kalan alanın `fr` ağırlıklarıyla paylaştırılması.
- **Öğe Yerleşimi:**
  - Açık koordinatlar: `grid-column-start`, `grid-column-end`, `grid-row-start`, `grid-row-end`, `grid-column: span N`.
  - Otomatik yerleşim: `grid-auto-flow` (`row`, `column`, `dense`) ile dolu hücrelerin haritalanması ve sıradaki boş hücreye yerleştirme.

### C. Tablo Modeli (`crates/tulpar-layout/src/table.rs`)
- `table`, `thead`, `tbody`, `tfoot`, `tr`, `td`, `th` hiyerarşisi çözümlenerek satır ve hücre sütun genişliklerinin dağıtımı.
- `crates/tulpar-html/src/tree_builder.rs` WHATWG HTML tablosu içindeki boşluk karakterlerinin doğru yönetimi (stray text foster parenting testi korunarak).

### D. İleri Düzey CSS Değerleri ve Pozisyonlama (`tulpar-style`)
- `calc()` matematiksel hesaplama: karışık `%` ve `px` birimleri `Length::CalcMixed { percent, px }` ile bellek kopyalaması olmadan çözümlenir.
- `min()`, `max()`, `clamp()` fonksiyonları çözümlenir.
- `position: sticky`: normal akış sınırlarını bozmadan kaydırma eşiğine göre göreceli ofsetleme.
- `float` (`none`, `left`, `right`) ve `clear` (`none`, `left`, `right`, `both`) özellikleri cascade katmanına eklendi.

---

## 4. Test ve Doğrulama Kanıtları

### Workspace Test Özeti
- **Toplam Test:** **227 test** (M014: 216 test -> +11 yeni test).
- **Sonuç:** **227 / 227 BAŞARILI (%100 Pass Rate, 0 Failed, 0 Ignored).**

### M015 Özel WPT Test Paketi (`wpt_m015_modern_layout_tests.rs`)
1. `test_wpt_m015_flexbox_row_grow_and_gap`: **PASSED** (1fr / 2fr paylaştırma ve 10px aralık doğruluğu).
2. `test_wpt_m015_flexbox_justify_content_and_align_items`: **PASSED** (İki eksende merkez hizalama doğruluğu).
3. `test_wpt_m015_flexbox_wrap_multiline`: **PASSED** (Çok satırlı kırma ve satır koordinat doğruluğu).
4. `test_wpt_m015_flexbox_order_reordering`: **PASSED** (`order: 1` ve `order: 2` görsel yer değiştirme doğruluğu).
5. `test_wpt_m015_grid_fr_tracks_and_gaps`: **PASSED** (100px + 1fr + 2fr + 15px gap track çözümlemesi).
6. `test_wpt_m015_grid_spans_and_auto_placement`: **PASSED** (`span 2` ve otomatik yerleştirme).
7. `test_wpt_m015_table_formatting_context`: **PASSED** (Tablo hücresi eşit genişlik dağılımı).
8. `test_wpt_m015_calc_and_clamp_values`: **PASSED** (`calc(100% - 60px)` ve `clamp()` doğruluğu).
9. `test_wpt_m015_sticky_positioning`: **PASSED** (Sticky akış ofsetleme).

---

## 5. Performans ve Deterministik Benchmark Sayıları
`tulpar-browser` benchmark paketi ile Windows makinede ölçülen gerçek çalışma süreleri ve verimler:

| Alt Sistem / Benchmark Bileşeni | Ortalama Süre (µs) | İşlem Hacmi (ops/sn) | Bellek / Tahsisat Metriği |
|---|---|---|---|
| **Flexbox Multi-Line Layout (20 flex items)** | **37.4 µs** | **26,745 ops/s** | 23 flex fragments allocated |
| **CSS Grid Track & Auto-Placement (16 cells)** | **37.3 µs** | **26,806 ops/s** | 19 grid fragments allocated |
| Layout Box Model & Fragment Tree | 18.5 µs | 54,098 ops/s | 13 fragments allocated |
| Hit-Testing Geometry Traversal | 0.5 µs | 1,909,126 ops/s | 20 box fragments reverse z-index |
| GPU Compositor Command Buffer Generation | 6.0 µs | 166,847 ops/s | 50 quads, 200 vertices, 300 indices |
| HTML WHATWG Parser & Tree Construction | 997.8 µs | 1,002 ops/s | 370 DOM nodes allocated |
| CSS Parser & Cascade Resolution | 177.8 µs | 5,624 ops/s | 16 elements computed |
| CDP JSON-RPC Dispatcher Routing | 1.7 µs | 585,274 ops/s | JSON-RPC 2.0 protocol dispatch |
| IPC Bounded Channel Throughput | 0.1 µs | 6,756,757 ops/s | Thread-safe FIFO queue with backpressure |

> [!NOTE]
> Flexbox ve Grid düzen hesaplamalarının 37.4 µs seviyesinde tamamlanması, 16.6 ms'lik 60 FPS bütçesinin yalnızca %0.22'sine denk gelmekte ve gerçek zamanlı interaktif kullanım için üst düzey verimlilik sunmaktadır.

---

## 6. Kalite Kapıları ve Güvenlik
- **`cargo fmt --all -- --check`:** 0 diff (Başarılı, Exit 0).
- **`cargo clippy --workspace --all-targets -- -D warnings`:** 0 uyarı (Başarılı, Exit 0).
- **`cargo-deny check`:** advisories ok, bans ok, licenses ok, sources ok (Başarılı, Exit 0).
- **Güvenlik (Unsafe Denetimi):** `tulpar-layout`, `tulpar-style` ve eklenen tüm modüller %100 Safe Rust ile yazılmıştır.

---

## 7. Şeffaf Destek Matrisi ve Gelecek Kapsam (Known Limitations)
- **Desteklenenler:** Flexbox Level 1 tam akış (grow, shrink, basis, wrap, justify-content, align-items, align-self, align-content, order, gaps), CSS Grid Level 1 (explicit px/percent/fr/minmax/repeat tracks, spans, auto-placement row/col/dense, gaps), Tablo satır/hücre modeli, `calc()`/`clamp()`/`min()`/`max()`, `position: sticky`.
- **Ertelenen / Gelecek Kapsam:**
  - CSS Subgrid (Grid Level 2) ve çok sütunlu parçalama (multicol fragmentation) M018/M020 kapsamındadır.
  - CSS animasyonları (`@keyframes`, transitions) M016 görsel/render pipeline genişlemesinde ele alınacaktır.

---

## 8. Bağımsız Denetçi Kararı
- **Denetçi Rolü:** Independent Architecture & Verification Subagent
- **Sonuç:** **VERIFIED GO**
- **Durum:** M015 resmi olarak onaylanmış ve kapatılmıştır. Bir sonraki hedef: **Milestone M016: Görsel CSS, Animasyonlar ve Gelişmiş Render Pipeline**.
