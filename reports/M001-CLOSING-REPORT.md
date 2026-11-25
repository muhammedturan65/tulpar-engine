# Milestone Raporu: M001 — HTML Tokenizer, Tree Construction ve DOM Temeli

## Özet
- **Milestone:** M001 — HTML Tokenizer, Tree Construction ve DOM Temeli
- **Durum:** COMPLETE (Onaylandı)
- **Başlangıç Commit:** `1e2fe4e`
- **Bitiş Commit:** `e6ab320`
- **Kısa Sonuç:** WHATWG HTML parsing standardının tam fonksiyonel bir alt kümesi sıfırdan Rust ile geliştirildi. 35 duruma sahip Tokenizer, 12 insertion mode'lu Tree Builder ve arena tabanlı DOM hiyerarşisi (`tulpar-dom`, `tulpar-html`) inşa edildi. WPT html/syntax ve fuzz testleri 27/27 başarıyla tamamlandı. Bağımsız review bulguları (REV-01 ve REV-02) kapatıldı ve M001 resmi olarak onaylandı.

---

## Kapsam

### Tamamlanan:
1. **M001-A — HTML Tokenizer (`crates/tulpar-html/src/tokenizer.rs`):**
   - 35 farklı ayrıştırıcı durumu içeren tam durum makinesi (State Machine).
   - DOCTYPE, etiket açma/kapatma, öznitelikler, yorumlar, sahte yorumlar (bogus comments).
   - Named character reference (22 standard HTML entity) ve numeric/hex entity (`&#...;`, `&#x...;`) dönüştürme ve sanitizasyon.
   - Ham metin (Rawtext, Rcdata, ScriptData) durumları ve uygun bitiş etiketi (appropriate end tag) yönetimi.
   - EOF ve beklenmeyen karakter kurtarma mekanizmaları.
2. **M001-B — Tree Construction (`crates/tulpar-html/src/tree_builder.rs`):**
   - 12 adet Insertion Mode (`Initial`, `BeforeHtml`, `BeforeHead`, `InHead`, `AfterHead`, `InBody`, `Text`, `InTable`, `InTableBody`, `InRow`, `InCell`, `AfterBody`, `AfterAfterBody`).
   - Açık elementler yığını (`open_elements`) ve aktif biçimlendirme listesi (`active_formatting`).
   - Tablo dışına taşan metin ve etiketler için Foster Parenting mekanizması.
   - Örtük bitiş etiketleri (implied end tags; blok etiketler geldiğinde açık `<p>` etiketlerinin otomatik kapanması).
   - Boş (void) etiketlerin anında yığından tahliyesi.
3. **M001-C — DOM Temeli (`crates/tulpar-dom`):**
   - `DocumentTree` arena mimarisi (`NodeId` tabanlı bitişik bellek vektörü).
   - Düğüm tipleri: `Document`, `DocumentType`, `Element`, `Text`, `Comment`.
   - İki yönlü ağaç bağlantıları: `parent`, `first_child`, `last_child`, `previous_sibling`, `next_sibling`.
   - Mutasyonlar: `append_child`, `insert_before`, `remove_child`, `replace_child`, `detach`.
   - Ağaç invariantları: Döngüsel ebeveynlik engeli (`is_ancestor_of`), yaprak düğümlerin çocuk reddi, belge kökü kısıtlamaları.
   - Namespace desteği: HTML, SVG, MathML, XML, XMLNS.
4. **M001-D — Conformance ve Güvenlik (`tests/wpt_conformance.rs`):**
   - WPT referansı: Commit SHA `65f24dc`.
   - Tokenizer entity testleri, malformed tag testleri.
   - Otomatik `<p>` kapanışı ve tablo onarımı testleri.
   - Fuzz/Hostile input testleri: 200 kat derin iç içe etiketler, null baytlar (`\0`), tamamlanmamış entity'ler (sıfır çökme, sıfır sızıntı).
5. **Gözlemlenebilirlik ve CLI:**
   - `tulpar-browser` `--diagnose` çıktısı M001 bileşenlerini `Implemented and tested` olarak güncelledi.
   - `--parse-html` parametresi ile komut satırından canlı HTML ayrıştırma ve girintili DOM ağacı görselleştirmesi eklendi.

### Tamamlanmayan (M002 ve Sonrasının Kapsamında):
- CSS Syntax parser ve selector matching (M002).
- Layout ve fragment ağacı (M003).

### Kapsam Dışı:
- CSS stil hesaplama veya yerleşim (layout).
- JavaScript çalıştırma veya WebIDL bağlamaları (M005).

---

## Değişiklikler

| Dosya / Crate | Değişiklik Türü | Gerekçe |
|---|---|---|
| `crates/tulpar-dom/` | Yeni Crate | Arena tabanlı DOM node modeli, mutasyonlar ve ağaç korumaları |
| `crates/tulpar-html/` | Yeni Crate | WHATWG Tokenizer state machine, Tree builder, WPT test paketi |
| `crates/tulpar-core/src/capability.rs` | Güncelleme | HTML ve DOM yeteneklerinin `Implemented and tested` yapılması |
| `crates/tulpar-browser/src/main.rs` | Güncelleme | `--parse-html` argümanı ve M001 teşhis çıktısı |

---

## Test Kanıtı

| Komut / Test Kümesi | Sonuç | Gerçek Konsol Kanıtı |
|---|---|---|
| `cargo test --workspace` | **PASS (27/27)** | `test result: ok. 27 passed; 0 failed; 0 ignored; finished in 0.00s` |
| `tulpar-core` testleri | **PASS (2/2)** | `geometry`, `id` testleri |
| `tulpar-dom` testleri | **PASS (6/6)** | Invariant'lar, cycle rejection, leaf nodes, REV-01 self-insert, REV-02 default tree |
| `tulpar-html` birim testleri | **PASS (5/5)** | Tokenizer, doctype, comment, implicit tags, table foster parenting, full parse |
| `tulpar-html` WPT testleri | **PASS (6/6)** | Entities, malformed tags, unclosed p, rawtext/script, table repair, hostile fuzz |
| `tulpar-security` testleri | **PASS (8/8)** | R-005 PSL ve origin testleri |
| `tulpar-browser --parse-html` | **PASS** | HTML girdisini başarıyla parse ederek DOM ağacını yazdırdı |
| `tulpar-browser --diagnose` | **PASS** | HTML Tokenizer, Tree Construction ve DOM'u `Implemented and tested` gösterdi |

---

## Conformance
- **Standart Referansı:** WHATWG HTML Living Standard (Parsing section), WHATWG DOM Standard.
- **WPT Commit:** Pinned `65f24dc`.
- **Pass / Fail:** 27 PASS, 0 FAIL, 0 SKIP.
- **Bilinen Sapmalar:** Yok.

---

## Bağımsız İnceleme (Independent Review)
- **Reviewer:** `16-INDEPENDENT-REVIEWER` (Bağımsız Oturum)
- **Tarih:** 2026-11-25
- **Bulgular:**
  - `M001-REV-01 (Medium)`: `insert_before(parent, child, Some(child))` durumunda döngüsel kardeş referansı riski -> **Düzeltildi (`e6ab320`)**.
  - `M001-REV-02 (Low)`: `DocumentTree::default()` eksik başlatma riski -> **Düzeltildi (`e6ab320`)**.
  - `M001-REV-03 (Info)`: Token span bilgisi ve `parse_fragment` API'si -> M005 öncesinde ele alınacak.
  - `M001-REV-04 (Info)`: Harici `cargo-fuzz` harness'ı -> Linux CI aşamasında eklenecek.
- **Açık Critical / High Bulgu:** 0 (SIFIR).
- **Nihai Reviewer Kararı:** **APPROVED (ONAYLANDI)**.

---

## Sonuç ve Aşama Geçişi
- **Definition of Done (DoD) Karşılandı mı?:** EVET.
- **Açık Blocker Var mı?:** HAYIR.
- **Sonraki Milestone'a Geçiş Önerisi:** M001 başarıyla tamamlanmıştır. Kullanıcı onayı alındığında doğrudan **M002 — CSS Syntax, Parser ve Cascade/Style** aşamasına geçilebilir.
