# Milestone M003 Kapanış Raporu — Layout ve Fragment Tree

## Özet
- **Milestone:** M003 — Layout ve Fragment Tree (BFC/IFC, Box Model, Sizing ve Formatting Contexts)
- **Durum:** COMPLETE
- **Başlangıç ve Bitiş Commit'i:** `66a1af8c7fcb82dc6f075a04430e22ec24bde55a` .. `2475536417742b588339b1a0e1b6f0019dae7943`
- **Kısa Sonuç:** DOM ve ComputedStyle girdilerini immutable post-layout geometric ağaca dönüştüren `tulpar-layout` crate'i sıfır güvensiz kod (`unsafe`) ve sıfır harici C-kütüphanesi bağımlılığıyla geliştirildi. Box model (`content-box` ve `border-box`), Block Formatting Context (BFC) ve dikey normal akış, marjin çökmesi (`margin collapse`), Inline Formatting Context (IFC) ve deterministik satır sarma (line breaking), `static`, `relative` (akışı bozmayan offset) ve `absolute` konumlandırma ile `display: none` kuralları WPT testleriyle doğrulanarak Bağımsız Reviewer subagent'ı tarafından **APPROVED** onayı verildi.

---

## Kapsam
- **Tamamlanan:**
  1. **Box Model (`crates/tulpar-layout/src/box_model.rs`):** Content, padding, border ve margin kutu geometrileri; `EdgeDimensions` ve `Dimensions`; `box-sizing: content-box` ve `border-box` ayrımı.
  2. **Fragment Tree Modeli (`crates/tulpar-layout/src/fragment.rs`):** DOM düğümlerine doğrudan geometri yazmama prensibine uygun arena tabanlı `FragmentTree` ve `FragmentNode`; `FragmentKind` (`Block`, `Inline`, `Line`, `Text`, `Anonymous`); `NodeId` back-reference; `bounds`, `content_bounds`, `tag_name`, `id_attr` ve insan tarafından okunabilir görsel ağaç dökümü (`to_debug_string`).
  3. **Deterministik Text Metrikleri & Line Breaking (`crates/tulpar-layout/src/text.rs`):** `FontMetrics` ve `TextLine`; CSS `font-size` bazlı line height ve ortalama glif genişliği hesabı; sözcük bazlı ve sınır aşımında deterministik satır sarma.
  4. **Formatting Contexts & Sizing (`crates/tulpar-layout/src/engine.rs`, `context.rs`):**
     - BFC dikey blok akışı (`cursor_y`).
     - Komşu bloklar arası dikey marjin çökmesi (`prev_margin_bottom.max(child_margin_top)`).
     - Otomatik genişlik (kapsayıcı genişliğinden marjin, padding, border düşülerek hesaplama) ve shrink-to-fit inline genişlikleri.
     - `min-width`, `max-width`, `min-height`, `max-height` sınırlamaları.
     - Kesin piksel/yüzde yüksekliğe sahip ebeveynlerde çocuk yüzde yüksekliklerinin (`height: 50%`) doğru yayılımı (`REV-M003-01`).
     - CSS 2.1 §8.3/§8.4 gereğince dikey yüzde marjin/padding değerlerinin kapsayıcı genişliğine göre çözümlenmesi (`REV-M003-02`).
  5. **Konumlandırma (Positioning):**
     - `position: static`: Normal akış.
     - `position: relative`: Normal akış alanını koruyarak `top`/`left`/`bottom`/`right` ile görsel kaydırma.
     - `position: absolute`: Normal akıştan çıkarak kapsayıcı bloğa göre bağımsız yerleşim.
  6. **Display None:** Kutu ve fragment üretilmeyerek sıfır boyutlu akış dışılık garantisi.
  7. **CLI Entegrasyonu (`crates/tulpar-browser`):**
     - `tulpar-browser --layout "<html...>" [--css "<css...>"]` komutu ile canlı fragment ağacı çıktısı.
     - Güncel `tulpar-browser --diagnose` capability matrisi.
- **Tamamlanmayan:** Yok.
- **Kapsam Dışı:** Display list generation ve 2D GPU compositing (M004 kapsamındadır). Flexbox ve Grid tam motoru (M003 yol haritasında açıkça bağımsız alt kapsam olarak sınırlandırılmıştır).

---

## Değişiklikler
| Dosya/crate | Değişiklik | Gerekçe |
|---|---|---|
| `crates/tulpar-layout` | Yeni crate (`box_model.rs`, `fragment.rs`, `text.rs`, `context.rs`, `engine.rs`, `lib.rs`) | Kutu modeli, BFC/IFC akışı, text shaping ve FragmentTree motoru |
| `crates/tulpar-layout/tests/wpt_layout_tests.rs` | 8 adet WPT box model, BFC/IFC ve fuzz testi | CSS 2.1 standart doğrulaması, margin collapse, percentage height, 100-derinlik fuzzing |
| `crates/tulpar-style` | `border`, `top`, `bottom`, `left`, `right`, `min/max-width/height`, `box-sizing`, `overflow` | Layout için gerekli CSS özelliklerinin ComputedStyle'a eklenmesi |
| `crates/tulpar-core` | `SubsystemCapability` durum güncellemesi | Layout subsystem'inin `ImplementedAndTested` olarak güncellenmesi |
| `crates/tulpar-browser` | `--layout` komutu ve M003 teşhis çıktısı | CLI üzerinden layout fragment ağacı inceleme kabiliyeti |

---

## Test Kanıtı
| Komut/test kümesi | Sonuç | Kanıt/log |
|---|---|---|
| `cargo test --workspace` | **53 passed, 0 failed, 0 ignored** | Core: 2, DOM: 6, Security: 8, HTML: 11, CSS: 4, Style: 11, Layout: 11 |
| `cargo test -p tulpar-layout` | **11 passed** | Box model, text metrics, simple layout, WPT box/bfc/ifc/pos/fuzz, pct-height, pct-margin |
| `tulpar-browser --diagnose` | **M003 Aktif** | Layout Engine: Active BFC + IFC Box Model & Fragment Tree Engine |
| `tulpar-browser --layout "..."` | **Başarılı (0.02s)** | 7 fragment doğru geometrik koordinatlarla (`div#container` 320x83, `h1` 300x28.8, `p` 300x19.2) üretildi |

---

## Conformance
- **Standart Referansı:**
  - W3C CSS 2.1 Specification (Chapter 8 Box model, Chapter 9 Visual formatting model, Chapter 10 Visual details)
  - W3C CSS Box Model Module Level 3
  - W3C CSS Inline Layout Module Level 3
- **WPT Commit:** SHA `65f24dc` (Pinned WPT conformance baseline)
- **Çalıştırılan:** 8 WPT layout ve 3 birim testi (toplam 11 test).
- **Pass/Fail/Skip/Timeout:** 11 passed, 0 failed, 0 skipped, 0 timeout.
- **Bilinen Sapmalar:** Yok.

---

## Güvenlik ve Lisans
- **Yeni Risk:** Yok.
- **Kapanan Risk:**
  - `REV-M003-01`: Ebeveyn kesin piksel yüksekliğe sahipken çocuk yüzde yüksekliklerinin sıfırlanması düzeltildi.
  - `REV-M003-02`: Kenar yüzde hesaplamaları CSS 2.1 uyarınca kapsayıcı genişliğine endekslendi.
  - Sınır değer ve 100-seviyeli derin ağaç fuzz testleri ile stack overflow / NaN taşma riskleri elendi.
- **Bağımlılık/Lisans Değişikliği:** Yeni harici bağımlılık eklenmemiştir. %100 Safe Rust, sıfır `unsafe` blok. Apache-2.0 lisansı korunmuştur.

---

## Bağımsız İnceleme
- **Reviewer:** Subagent `35ec9e9a-2b90-4ab6-8e9b-87e42acca788` (Independent Reviewer)
- **Bulgular:**
  1. `REV-M003-01` [Medium]: Belirli yükseklikteki ebeveynlerde çocuk yüzde yükseklikleri -> **CLOSED**
  2. `REV-M003-02` [Low]: Dikey yüzde marjin/padding referansı -> **CLOSED**
  3. `REV-M003-03` [Info]: Negatif marjin ve ebeveyn-çocuk marjin çökmesi sınırları -> **NOTED**
  4. `REV-M003-04` [Info]: Karışık blok/inline içeriklerde anonim blok sentezi -> **NOTED**
- **Nihai Karar:** **APPROVED** (`66a1af8c7fcb82dc6f075a04430e22ec24bde55a` & `2475536417742b588339b1a0e1b6f0019dae7943`)

---

## Bilinen Eksikler
1. **Negatif Marjin Çökmesi:**
   - *Etki:* Pozitif marjinlerde CSS 2.1 `max(m1, m2)` tam uyumlu; negatif marjinlerde mutlak değer farkı ilerleyen sürümlere bırakılmıştır.
   - *Severity:* Low
   - *Takip:* M012 (Layout Edge-Cases & Hardening).
2. **Karışık Blok/Inline İçerikte Anonim Blok Sentezi:**
   - *Etki:* `<div>Metin <p>Blok</p></div>` yapısında metin için anonim blok kutusu sentezlenmesi sınırlıdır.
   - *Severity:* Low
   - *Takip:* M012.

---

## Sonuç ve Geçiş
- **DoD Karşılandı mı?:** Evet, Definition of Done ve kalite kapısı şartlarının tümü karşılanmıştır.
- **Blocker Var mı?:** Hayır.
- **Sonraki Milestone'a Geçiş Önerisi:** Milestone M003 başarıyla tamamlanmıştır. Kullanıcı onayının ardından **M004 — Paint ve Compositing (Display List, Stacking Contexts & 2D Rasterization)** geliştirmesine geçilmesi önerilir.
