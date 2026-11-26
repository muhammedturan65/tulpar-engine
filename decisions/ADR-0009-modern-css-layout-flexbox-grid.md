# ADR-0009: Modern CSS Düzeni (Flexbox, Grid, Pozisyonlama ve İleri Düzey CSS Değerleri) Mimarisi

## Durum
Onaylandı (Milestone M015)

## Bağlam
M000–M014 aşamalarında Tulpar Engine; Blok Formatlama Bağlamı (BFC) ve Satır İçi Formatlama Bağlamı (IFC) ile temel CSS kutu modeli ve göreceli/mutlak pozisyonlama yeteneklerini kazanmıştır. Ancak modern web sitelerinin ve web uygulamalarının büyük çoğunluğu CSS Esnek Kutu Düzeni (CSS Flexible Box Layout - Flexbox) ve CSS Izgara Düzeni (CSS Grid Layout) mekanizmalarına dayanmaktadır. Ayrıca `calc()`, `min()`, `max()`, `clamp()`, `sticky` pozisyonlama, `gap`, mantıksal özellikler ve medya sorguları çağdaş web motorları için temel gereksinimlerdir.

## Değerlendirilen Seçenekler

### Seçenek 1: Harici Kütüphane (`taffy`) Bağımlılığı Eklemek
- **Artılar:** Taffy olgun bir Flexbox ve Grid algoritması çözücüsüdür.
- **Eksiler:** 
  1. Tulpar Engine'in DOM ve Style ağacı ile doğrudan entegrasyonu yoktur; her düzen döngüsünde ek bir Taffy Tree klonlaması ve senkronizasyon katmanı gerektirir.
  2. Tulpar'ın `FragmentTree`, `ContainingBlock`, `FontMetrics`, `BoxSizing` ve devtools/denetçi mimarisiyle impedans uyumsuzluğu üretir.
  3. Lisans, harici crates denetimi (`cargo-deny`) ve bağımlılık riski getirir.
  4. Gelecekte subgrid, multi-column ve parçalama (fragmentation) eklendiğinde dış motorun sınırlamalarına bağımlı kalınır.

### Seçenek 2: Tulpar Bünyesinde Yerli (In-House) Modern Layout Motoru Geliştirmek (Seçilen)
- **Artılar:**
  1. %100 Safe Rust garantisi korunur; sıfır harici C/Rust çalışma zamanı bağımlılığı.
  2. `tulpar-style` ve `tulpar-layout` `FragmentTree` veri yapıları ile doğrudan, sıfır kopyalı (zero-copy) bellek optimizasyonu.
  3. Tam W3C Flexbox Level 1 ve Grid Level 1 standartlarına uygun doğrudan parça üretimi.
  4. Performans ve profil çıkarımı (profiling) tam kontrol altında tutulur.
  5. İleride Taffy veya başka bir algoritma gerekirse arkasında bir adapter arayüzü kurulabilmesini sağlayacak şekilde formatlama bağlamları modüler tasarlanır.

## Karar
1. **Modüler Formatlama Bağlamları Mimarisi:**
   - `tulpar-layout` içinde `FormattingContext` yapısı genişletilir:
     - `BlockFormattingContext` (BFC)
     - `InlineFormattingContext` (IFC)
     - `FlexFormattingContext` (FFC - `flex.rs`)
     - `GridFormattingContext` (GFC - `grid.rs`)
   - Elemanın `display` stiline göre (`Display::Flex`, `Display::Grid`, `Display::Block`, `Display::Inline`) ilgili formatlama bağlamı çalıştırılır.

2. **Flexbox Algoritması (W3C CSS Flexible Box Layout Module Level 1):**
   - **Ana/Çapraz Eksen Çözümlemesi:** `flex-direction` (`row`, `row-reverse`, `column`, `column-reverse`) doğrultusunda ana ve çapraz eksen boyutları belirlenir.
   - **Esnek Boyutlandırma:** `flex-basis`, `flex-grow`, `flex-shrink` kuralları pozitif/negatif boşluklara göre hesaplanır; `min-width`/`max-width` ve `min-height`/`max-height` sınırlamaları uygulanır.
   - **Hizalama ve Aralık:** `justify-content` (flex-start, flex-end, center, space-between, space-around, space-evenly), `align-items`, `align-self`, `align-content` ve `gap` (`row-gap`, `column-gap`) hesaplanır.
   - **Sıralama:** `order` özelliği ile flex öğeleri görsel akışta yeniden sıralanır.
   - **Çok Satırlı Esneme:** `flex-wrap: wrap` / `wrap-reverse` ile satır kırma desteklenir.

3. **CSS Grid Algoritması (W3C CSS Grid Layout Module Level 1):**
   - **İz Tanımları (Track Sizing):** Sabit piksel (`px`), yüzdeler (`%`), kesirli birimler (`fr`), `auto` ve `minmax(min, max)` desteklenir.
   - **Kalan Alan Dağıtımı:** Kullanılabilir alandan sabit izler ve `gap` düşülerek kalan alan `fr` birimleri arasında ağırlıklı paylaştırılır.
   - **Öğe Yerleşimi:** `grid-column-start`, `grid-column-end`, `grid-row-start`, `grid-row-end` ile açık (explicit) koordinatlar ve otomatik yerleşim (`auto-placement`, `grid-auto-flow`).

4. **İleri Düzey CSS Değerleri ve Fonksiyonları:**
   - `calc()`, `min()`, `max()`, `clamp()` matematiksel fonksiyonları çözümlenir.
   - `position: sticky` akış içinde kaydırma eşiklerine göre kırpılarak hesaplanır.
   - Medya sorguları (`@media (min-width: ...)` ve `@media (max-width: ...)`) değerlendirilerek duyarlı (responsive) tasarımlar desteklenir.

## Sonuçlar
- **Artılar:** Harici bağımlılık olmadan modern web sitelerinin %90+'ı için gerekli olan Flexbox ve Grid desteği, 100% güvenli kod ve deterministik test edilebilirlik.
- **Ödünleşimler:** CSS Subgrid (Level 2) gibi çok karmaşık ileri seviye özellikler gelecekteki M018/M020 kapsamına bırakılmıştır; desteklenmeyen özellikler standart dışı yanlış çizimler yerine temiz fallback davranışına sahip olacaktır.
