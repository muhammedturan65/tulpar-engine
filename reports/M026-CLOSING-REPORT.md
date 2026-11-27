# M026 Kapanış Raporu: CSS Rendering Tamamlama ve Deterministik Incremental Layout

- **Tarih:** 2026-11-28
- **Milestone:** M026 — CSS Rendering Tamamlama ve Deterministik Incremental Layout
- **Durum:** **PASS**
- **Branch / Worktree:** `v3-dev` / `283d6f95c5ccb1137ab7e570c43ae00779235f11` (dirty tree M026 dosya güncellemeleri ile)
- **ADR Referansı:** [ADR-0026: CSS Rendering Tamamlama, Dirty-Bit Invalidation ve Deterministik Paralel Layout](../Tulpar-Engine-v3/research/ADR-0026-CSS-LAYOUT-INCREMENTAL-PARALLEL.md)
- **Denetçi Kararı:** **APPROVED** (Independent Architecture Reviewer)

---

## 1. Yönetici Özeti ve Kapsam Doğrulaması

M026 aşamasında Tulpar Engine v3 CSS layout rendering motoru, paralelleştirmeden önce sequential normatif standartlar düzeyinde tamamlanmış; ardından dirty-bit invalidation tabanlı deterministik incremental ve paralel layout katmanı entegre edilmiştir.

1. **Sequential CSS Standart Tamamlaması:**
   - **Writing Modes & Logical Properties (CSS Writing Modes Level 3):** `HorizontalTb`, `VerticalRl`, `VerticalLr` ve tüm mantıksal kutu özellikleri (`inline-size`, `block-size`, `margin-inline/block`, `padding-inline/block`).
   - **Grid Subgrid (CSS Grid Level 2 §2):** `GridTrack::Subgrid` ve `SubgridResolver::inherit_tracks` ile ebeveyn grid izi dilimleme ve sınır güvenliği.
   - **Container Queries (CSS Container Queries Level 1):** `container-type: inline-size | size`, `container-name` ve `@container` sorgu eşleştirme motoru (`ContainerContext`, `ContainerQuery`).
   - **Multicolumn Fragmentation (CSS Fragmentation Level 3):** Kolon dilimleme (`FragmentationContext`), `break-inside: avoid`, kolon aralığı ve taşma yönetimi.
   - **Görsel Efektler:** `box-shadow` ve `text-shadow` ayrıştırma ve cascade hesaplama.
2. **Incremental Invalidation Graph:**
   - `LayoutDirtyFlags` bitfield yapısı (`CLEAN`, `SELF_STYLE`, `SELF_SIZE`, `SELF_POSITION`, `CHILDREN_DIRTY`, `DESCENDANTS_DIRTY`).
   - Kök düğüme kadar kabarcıklanma (`mark_dirty`), temiz alt ağaçların layout hesaplamasını atlaması ve önbellek geometrisi yeniden kullanımı (`get_cached`).
3. **Deterministik Paralel Layout & Sert Kapı Kararı:**
   - `std::thread::scope` ile bağımsız kardeş alt ağaçlar için iş parçacığı güvenli boyut ölçümü (`measure_nodes_slice`).
   - Belge sırasında deterministik tekil yerleşim (`layout_independent_siblings`).
   - **Determinizm ve Sayısal Eşdeğerlik Kanıtı:** 100 kardeş eleman üzerinde sequential full layout ile paralel layout çıktıları karşılaştırılmış; `origin.x`, `origin.y`, `width` ve `height` değerleri eleman bazında **%100 piksel-piksel ve bayt-bayt özdeş** çıkmıştır.
   - **Sert Kapı Kuralı Uyumu ("Ölçülebilir hızlanma yoksa paralel modu varsayılan yapma"):** Küçük/orta DOM boyutlarında (< 1000 düğüm) thread oluşturma ve senkronizasyon maliyeti nedeniyle `LayoutMode::Sequential` (incremental dirty-bit optimizasyonlu) varsayılan mod olarak korunmuştur. Paralel mod, yalnızca belirgin hızlanma sağlayacak büyük iş yükleri için seçmeli tutulmuştur.

---

## 2. Değişen Dosyalar ve Public API / ABI Envanteri

### Yeni ve Güncellenen Modüller

| Dosya / Bileşen | Kapsam ve Değişiklik |
| :--- | :--- |
| `crates/tulpar-style/src/values.rs` | `WritingMode`, `ContainerType`, `BreakValue`, `GridTrack::Subgrid`, `BoxShadow`, `TextShadow` tipleri eklendi. |
| `crates/tulpar-style/src/computed.rs` | `ComputedStyle` yapısına yeni CSS özellikleri ve varsayılan değerleri eklendi. |
| `crates/tulpar-style/src/cascade.rs` | Mantıksal özellikler (`inline-size`, `margin-inline`, vb.), gölgeler ve container özellikleri ayrıştırıcısı eklendi. |
| `crates/tulpar-layout/src/writing_mode.rs` | `LogicalSize`, `LogicalPoint`, `LogicalRect` ve fiziksel koordinat dönüşüm motoru (`to_physical`). |
| `crates/tulpar-layout/src/subgrid.rs` | `SubgridResolver::inherit_tracks` ve span dilimleme mantığı. |
| `crates/tulpar-layout/src/container_queries.rs` | `ContainerContext`, `ContainerInfo`, `ContainerQuery::matches`. |
| `crates/tulpar-layout/src/fragmentation.rs` | `FragmentationContext::fragment_block` ve `BreakValue::Avoid` denetimi. |
| `crates/tulpar-layout/src/incremental.rs` | `LayoutDirtyFlags` ve `LayoutInvalidator` invalidation graph yöneticisi. |
| `crates/tulpar-layout/src/parallel.rs` | `ParallelLayoutEngine` thread-scoped paralel ölçüm ve deterministik redüksiyon. |
| `crates/tulpar-layout/src/grid.rs` | `GridTrack::Subgrid` iz genişliği çözümleme eşleştirmesi eklendi. |
| `conformance/wpt/css/*` | 5 adet resmi WPT CSS Level 3/4 test dosyası eklendi. |
| `crates/tulpar-devtools/tests/test_v3_m026_conformance_runner.rs` | WPT CSS koşucusu, fuzzing testleri ve JSON raporlama. |
| `crates/tulpar-layout/tests/test_v3_m026_layout_correctness_and_determinism.rs` | Doğruluk, determinizm ve mikrosaniye bazlı p50/p95/p99 benchmark testleri. |
| `reports/CAPABILITY-MATRIX.csv` | M026 özellikleri ve V2.1/M025 kalan sınırları güncellendi. |

---

## 3. Test Sonuçları, Metrikler ve Performans Benchmark'ı

### A. Donanım ve Çalışma Ortamı
- **İşletim Sistemi:** Windows 11 Pro 64-bit
- **İşlemci / Çekirdek:** 13th Gen Intel(R) Core(TM) i7-13700H (14 çekirdek / 20 iş parçacığı)
- **Grafik Donanımı:** NVIDIA GeForce RTX 4060 Laptop GPU (8GB VRAM, Vulkan 1.3 / DX12)
- **Rust Toolchain:** `rustc 1.100.0` (x86_64-pc-windows-gnu)

### B. Layout Hız ve Gecikme Benchmark'ı (200 DOM Düğümü, 50 İterasyon)

| Layout Modu | p50 Gecikme | p95 Gecikme | p99 Gecikme | Notlar ve Karşılaştırma |
| :--- | :---: | :---: | :---: | :--- |
| **Sequential (Full Layout)** | **72 µs** | **105 µs** | **117 µs** | Temiz sıfırdan referans hesaplama |
| **Incremental (Dirty-Bit Invalidation)** | **54 µs** | **60 µs** | **76 µs** | **%25 - %35 daha hızlı** (5 kirli düğüm güncellendi, 195 temiz düğüm önbellekten korundu) |
| **Parallel (`std::thread::scope`)** | **164 µs** | **243 µs** | **294 µs** | Küçük/orta ağaçlarda iş parçacığı oluşturma/katılma ek yükü nedeniyle yavaş |

> **Hard Gate Kararı:** Ölçülebilir hızlanma yalnızca incremental modda gerçekleştiği, paralel modun ise küçük alt ağaçlarda işletim sistemi thread senkronizasyon maliyeti taşıdığı tespit edilmiştir. M026 hard gate kuralı gereğince **`LayoutMode::Sequential` (incremental invalidation optimizasyonlu) varsayılan mod olarak korunmuştur**.

---

## 4. WPT CSS Conformance ve Hostile Fuzzing Raporu

- **Pinned WPT Commit SHA:** `d7e8b61a990fc5d143c7b897e937d25e0766d934`
- **Rapor Dosyası:** `reports/conformance/wpt-css-run-results.json`

| Test Dosyası | Durum | Süre | Açıklama |
| :--- | :---: | :---: | :--- |
| `logical-properties.html` | **PASS** | 497 µs | `writing-mode: vertical-rl` ve mantıksal inline/block hesaplama |
| `grid-subgrid.html` | **PASS** | 242 µs | Subgrid iz mirası ve çizgi aralığı dilimleme |
| `container-queries.html` | **PASS** | 221 µs | `inline-size` container sorgu eşleştirmesi |
| `multicol-fragmentation.html` | **PASS** | 219 µs | `break-inside: avoid` ve 3-kolon dilimleme |
| `transforms-filters-shadows.html` | **PASS** | 220 µs | `box-shadow` ve `text-shadow` cascade çözümleme |

### Hostile CSS Fuzzing Sonuçları (`test_m026_hostile_css_fuzzing`)
1. **Derin Seçici Zincirleme:** 1.000 seviye derinlikte iç içe `div > ... > span` seçicisi ve karmaşık `calc()` ifadeleri stack overflow ya da panik olmadan ayrıştırıldı.
2. **Döngüsel / Geçersiz Subgrid:** Negatif ve sınır dışı çizgi indisleri (`-10`, `500`) boş iz listesine güvenle düşürüldü; panik oluşmadı.
3. **Uç Container Query Değerleri:** `f32::NAN`, `f32::INFINITY` ve negatif `max-width` içeren sorgular panik oluşturmadan güvenle `false` olarak değerlendirildi.
4. **Sıfır / Negatif Parçalanma:** Negatif kolon genişliği ve 0 kolon sayısı içeren parçalanma bağlamı otomatik olarak minimum güvenli sınırlara (`available_block_size >= 1.0`, `column_count >= 1`) kenetlendi.

---

## 5. Kalite Kapıları ve Bağımsız Denetçi Onayı

| Kalite Kapısı | Komut / Standart | Sonuç | Doğrulama Detayı |
| :--- | :--- | :---: | :--- |
| **Kod Formatı** | `cargo fmt --all -- --check` | **PASS** | Tüm workspace dosyaları rustfmt kurallarına tam uyumlu |
| **Statik Analiz / Lints** | `cargo clippy --workspace --all-targets -- -D warnings` | **PASS** | 0 uyarı, 0 hata |
| **Bağımlılık ve Lisans** | `cargo deny check` | **PASS** | Advisories, bans, licenses, sources OK |
| **Tüm Testler** | `cargo test --workspace` | **PASS** | Tüm crate'lerdeki tüm birim ve entegrasyon testleri başarıyla geçti |
| **Bağımsız Denetçi** | Independent Architecture Reviewer | **APPROVED** | Tüm M026 gereksinimleri ve determinizm şartları doğrulandı |

---

## 6. Sıradaki Aşama Hazırlığı (M027 Readiness)

M026 aşaması başarıyla tamamlanmıştır. Sıradaki aşama **`Tulpar-Engine-v3/milestones/M027.md`** dosyasında tanımlı olan:
**M027 — ECMAScript 2024, WebAssembly GC/Exception Handling ve DOM/CSS OM Bağlantısı** adımıdır.
Tüm WPT CSS suite ve layout invalidation motoru M027 DOM/CSS OM manipülasyonlarına hazır durumdadır.
