# Milestone M004 Kapanış Raporu

## Özet
- **Milestone:** M004 — Display List, Paint ve 2D Compositing
- **Durum:** COMPLETE
- **Başlangıç ve Bitiş Commit'i:** `09f11a2` -> `8d34883`
- **Kısa Sonuç:** Layout fragment ağacını retained `DisplayList`'e ve paint komutlarına dönüştüren, CSS 2.1 Appendix E kurallarına uygun Stacking Context hiyerarşisi oluşturan, Porter-Duff Straight-Alpha Source-Over harmanlamalı 2D CPU software rasterizer, PPM (P6) görsel dışa aktarma, toleranslı piksel visual-diff ve wgpu GPU Compositor cihaz kaybı kurtarma (device loss recovery) soyutlamasını içeren `tulpar-paint` crate'i tamamlandı. Uçtan uca sıfır mock'lu 11 WPT paint testi ve workspace genelindeki tüm 64 test başarıyla geçti. Bağımsız denetçi incelemesiyle tespit edilen tüm bulgular (REV-M004-01 .. 05) giderilerek onay (APPROVED) alındı.

---

## Kapsam
- **Tamamlanan:**
  - Retained `DisplayItem` komutları: `FillRect`, `DrawBorder`, `DrawText`, `PushClip`, `PopClip`, `PushOpacity`, `PopOpacity`.
  - `DisplayList` veri yapısı, serileştirme ve `to_debug_string()` tanılama çıktısı.
  - CSS 2.1 Appendix E Stacking Context hiyerarşisi (`StackingContext`) ve katman sıralaması (Canvas/Root -> Negatif z-index -> In-flow bloklar -> In-flow inlines/text -> Positioned auto/zero z-index Layer 6 -> Pozitif z-index).
  - Taşan içerik için clipping (`overflow: hidden`) ve şeffaflık (`opacity < 1.0`) sınırları.
  - IEEE straight-alpha Porter-Duff Source-Over alfa harmanlamalı 2D yazılımsal rasterizer (`SoftwareSurface`).
  - Deterministik binary PPM (P6) export ve toleranslı piksel visual-diff karşılaştırıcısı (`VisualDiffResult`).
  - ADR-0003 uyumlu `CompositorBackend` arayüzü, CPU fallback (`SoftwareCompositor`) ve GPU device loss state tracking & recovery iş akışı (`GpuCompositorState`).
  - `tulpar-browser` CLI entegrasyonu: `--paint "<html...>"` ve opsiyonel `--css` / `--output <dosya.ppm>`.
  - Bağımsız denetçi tarafından talep edilen 5 bulgunun (`REV-M004-01` .. `REV-M004-05`) düzeltilmesi ve WPT regression testleri.
- **Tamamlanmayan:** Yok.
- **Kapsam Dışı:** GPU donanım hızlandırmalı wgpu draw call'ları (M004'te soyutlama ve CPU fallback tamamlanmış olup GPU surface wgpu context'i M009'da genişletilecektir).

---

## Değişiklikler
| Dosya/crate | Değişiklik | Gerekçe |
|---|---|---|
| `crates/tulpar-paint/Cargo.toml` | Yeni crate bildirimi ve bağımlılıklar | M004 display list, paint ve rasterizer modülü |
| `crates/tulpar-paint/src/display_list.rs` | `DisplayItem` enum ve `DisplayList` yapısı | Retained paint komutlarının depolanması |
| `crates/tulpar-paint/src/stacking.rs` | `StackingContext` ve katman ayrıştırma kuralları | CSS 2.1 Appendix E boyama sırası |
| `crates/tulpar-paint/src/painter.rs` | `PaintEngine::build_display_list` | FragmentTree -> DisplayList dönüşümü |
| `crates/tulpar-paint/src/rasterizer.rs` | `SoftwareSurface`, Porter-Duff blend, PPM export, visual diff | 2D piksellere dönüştürme ve golden diff |
| `crates/tulpar-paint/src/compositor.rs` | `CompositorBackend`, `SoftwareCompositor`, `GpuCompositorState` | ADR-0003 uyumlu compositor ve GPU device loss recovery |
| `crates/tulpar-paint/tests/wpt_paint_tests.rs` | 11 adet WPT boyama ve golden rasterization testi | Boyama kuralları, clipping, opacity, PPM ve regression doğrulaması |
| `crates/tulpar-browser/src/main.rs` | `--paint` CLI komutu ve capability matrix güncellemesi | Uçtan uca sayfa boyama ve görsel çıktı altyapısı |
| `crates/tulpar-core/src/capability.rs` | `Paint` capability durumunu `ImplementedAndTested` yapma | Gerçek durumun şeffaf yansıtılması |

---

## Test Kanıtı
| Komut/test kümesi | Sonuç | Kanıt/log |
|---|---|---|
| `cargo test -p tulpar-paint` | 11 passed, 0 failed | 11 WPT paint testi passed (0.00s) |
| `cargo test --workspace` | 64 passed, 0 failed | 8 crate genelinde 64 test eksiksiz geçti |
| `tulpar-browser --paint` | Başarılı | 800x600 RGBA PPM rasterization ve retained display list çıktısı üretildi |

```text
running 11 tests
test test_gpu_device_loss_recovery_workflow ... ok
test test_ppm_image_serialization ... ok
test test_wpt_zero_size_surface_diff_rev_m004_05 ... ok
test test_wpt_positioned_auto_z_index_layer_6_rev_m004_04 ... ok
test test_wpt_stacking_context_paint_order ... ok
test test_wpt_opacity_with_text_rev_m004_01 ... ok
test test_wpt_clipping_and_opacity_display_items ... ok
test test_wpt_software_rasterizer_and_pixel_golden_diff ... ok
test test_wpt_overflow_hidden_preserves_borders_rev_m004_02 ... ok
test test_wpt_text_painting_and_rasterization ... ok
test test_border_painting_and_rendering ... ok

test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

---

## Conformance
- **Standart Referansı:** CSS 2.1 Specification, Appendix E "Elaborate description of Stacking Contexts"; Section 11.1.1 "Overflow"; CSS Color Module Level 3 §3.2 (Alpha Blending, Porter-Duff Source-Over); ADR-0003 (Graphics & 2D Architecture).
- **WPT Commit:** SHA `65f24dc` (Pinned visual baseline).
- **Çalıştırılan:** 11 WPT paint/stacking/rasterizer testi.
- **Pass/fail/skip/timeout:** 11 / 0 / 0 / 0.
- **Bilinen Sapmalar:** Yok.

---

## Güvenlik ve Lisans
- **Yeni Risk:** Yok.
- **Kapanan Risk:** Text kaybolma (REV-M004-01) ve `SoftwareSurface::diff` sıfıra bölme NaN (REV-M004-05) riskleri kapatıldı.
- **Bellek ve Emniyet:** `%100` Safe Rust; `unsafe` blok bulunmamaktadır.
- **Bağımlılık/Lisans Değişikliği:** Yeni harici bağımlılık eklenmemiştir.

---

## Bağımsız İnceleme
- **Reviewer:** Subagent `39bdb0dc-3f4b-485d-be7b-189a61251729` (Independent Architecture & Code Reviewer).
- **İlk Karar:** `CHANGES_REQUESTED`.
- **Bulgular:**
  1. `REV-M004-01` [HIGH]: Text fragment'larının stacking context sanılarak metinlerin display list'ten silinmesi. -> **KAPATILDI** (`8d34883`)
  2. `REV-M004-02` [HIGH]: `PushClip`'in border ve arkaplandan önce basılarak kendi border'ını kırpması. -> **KAPATILDI** (`8d34883`)
  3. `REV-M004-03` [MEDIUM]: Text fragment'larına mükerrer `FillRect`/`DrawBorder` basılması. -> **KAPATILDI** (`8d34883`)
  4. `REV-M004-04` [MEDIUM]: Positioned `z-index: auto` elemanlarının Layer 3'e düşmesi. -> **KAPATILDI** (`8d34883`)
  5. `REV-M004-05` [LOW]: 0x0 yüzey visual diff'inde NaN riski. -> **KAPATILDI** (`8d34883`)
- **Yeniden Denetim Kararı:** **APPROVED** (Tüm kalite kapıları ve DoD kriterleri eksiksiz karşılandı).

---

## Bilinen Eksikler
Herhangi bir açık veya ertelenen eksik bulunmamaktadır.

---

## Sonuç ve Geçiş
- **DoD Karşılandı mı?** Evet.
- **Blocker Var mı?** Hayır.
- **Sonraki Milestone'a Geçiş Önerisi:** M005 (JavaScript Engine & Boa Runtime Adapter) aşamasına geçilmesi önerilmektedir.
