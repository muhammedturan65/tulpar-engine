# ADR-0026: CSS Rendering Doğruluğu, Deterministik Incremental ve Paralel Layout Mimarisi

- Status: Accepted
- Owner: CSS/Layout Platform Lead & Chief Architect
- Milestone: M026
- Date: 2026-11-28
- Related specs and issue IDs: CSS Writing Modes Level 3, CSS Grid Layout Module Level 2 (Subgrid), CSS Container Queries Level 1, CSS Fragmentation Level 3, CSS Box Alignment Level 3, CSS Transforms Level 2, CSS Animations & Transitions

## Context
Tulpar Engine'in mevcut layout motoru (`tulpar-layout`), Block, Inline, Flexbox ve temel CSS Grid Level 1 düzenlerini sequential olarak hesaplamaktadır. Ancak web uyumluluğu ve modern CSS standartları açısından şu eksiklikler mevcuttur:
1. Writing modes ve mantıksal özellikler (`margin-inline`, `padding-block`, `inline-size`) doğrudan fiziksel koordinatlara dönüştürülmemekte; dikey metin (`vertical-rl`, `vertical-lr`) desteklenmemektedir.
2. CSS Grid Level 2 Subgrid (`grid-template-columns: subgrid`) eksiktir; iç içe grid öğeleri üst grid izlerine (parent tracks) kilitlenememektedir.
3. Modern Container Queries (`@container (min-width: ...)`) bulunmamaktadır.
4. Çok sütunlu düzen ve fragmentasyon (`multicol`, `break-inside: avoid`) desteklenmemektedir.
5. DOM veya stil mutasyonlarında her seferinde sıfırdan tüm ağaç (full reflow) hesaplanmaktadır; dirty-bit tabanlı incremental invalidation ve bağımsız alt ağaçlarda deterministik paralel layout katmanı eksiktir.

## Options
1. **Seçenek A (Doğrudan Paralelleştirme):** Sıralı doğruluk eksiklerini tamamlamadan layout motorunu doğrudan iş parçacıklarına bölmek.
   - *Değerlendirme:* M026 kuralı ("CSS layout correctness'i paralelleştirmeden önce tamamla") gereği kesin olarak reddedildi. Doğruluğu kanıtlanmamış bir motoru paralelleştirmek yarışı (race conditions) ve belirsizliği (non-determinism) artırır.
2. **Seçenek B (Sequential Doğruluk + Dirty-Bit Incremental + Deterministik Paralel Katman - Seçilen):**
   - *Aşama 1:* Writing modes, logical properties, subgrid, container queries, multicol fragmentation, gradients, shadows, transitions/animations sıralı referans motorunda tamamlanır ve WPT ile doğrulanır.
   - *Aşama 2:* `LayoutDirtyFlags` ile dirty-bit invalidation dependency graph kurulur. Yalnızca değişen düğümler güncellenir.
   - *Aşama 3:* Bağımsız formatlama bağlamları (`display: flow-root`, izole flex/grid alt ağaçları) deterministik paralel yürütmeye açılır. Paralel modun geometrik ve piksel çıktısı sequential referans motoru ile %100 birebir eşleşmek zorundadır. Hızlanma olmayan durumlarda sequential/incremental mod varsayılan bırakılır.

## Decision
**Seçenek B kabul edilmiştir.**
1. **Yazma Modları ve Mantıksal Özellikler:** `WritingMode` (`HorizontalTb`, `VerticalRl`, `VerticalLr`) ve mantıksal boyutlar (`inline-size`, `block-size`) layout başlangıcında fiziksel genişlik/yükseklik eksenlerine eşlenir.
2. **Grid Level 2 Subgrid:** Subgrid olarak işaretlenen grid container, kendi bağımsız izlerini üretmek yerine üst grid'in ilgili satır ve sütun izlerini miras alır; hizalamayı parent grid çizgileri üzerinden yürütür.
3. **Container Queries:** Öğeler `container-type: inline-size` ile container context oluşturur. `@container` kuralları, en yakın ata container'ın anlık hesaplanmış genişliği üzerinden değerlendirilir.
4. **Fragmentasyon:** `FragmentationContext` (kullanılabilir blok boyutu, sütun sayısı, sütun boşluğu) üzerinden içerik birden fazla `FragmentBox`'a bölünür.
5. **Gradients, Shadows, Transitions:** `tulpar-paint` ve `tulpar-style` içinde lineer/radyal gradyanlar, `box-shadow`, `text-shadow` ve anahtar kare interpolasyonu modellenir.
6. **Deterministik Incremental & Paralel Layout:**
   - Düğümler `LayoutDirtyFlags` (`NONE`, `SELF_STYLE`, `SELF_SIZE`, `CHILDREN_DIRTY`, `DESCENDANTS_DIRTY`) taşır.
   - Kirli olmayan alt ağaçlar doğrudan yeniden kullanılır (`reuse_cached_layout`).
   - İzole alt ağaçlar `rayon` / threadpool ile paralel çözülür. Paralel çıktının sequential referans çıktısı ile deterministik olarak piksel ve koordinat bazında birebir aynı olduğu kanıtlanır.

## Consequences
- Layout motoru modern web sayfalarında kullanılan container queries, subgrid ve dikey yazma modlarını hatasız hesaplayacaktır.
- DOM mutasyonlarında full layout yerine incremental layout çalışarak render süresi p50/p95'te ciddi oranda düşecektir.
- Determinizm garantisi sayesinde farklı çekirdek sayılarında dahi en ufak bir görsel sapma veya yarış koşulu oluşmayacaktır.

## Evidence
- `crates/tulpar-layout/tests/test_v3_m026_layout_correctness_and_determinism.rs`
- Pinned WPT CSS Conformance Suite: `conformance/wpt/css/*`
- Ham sonuç: `reports/conformance/wpt-css-run-results.json`
