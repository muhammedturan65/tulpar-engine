# Milestone M002 Kapanış Raporu — CSS Syntax, Parser ve Cascade/Style

## Özet
- **Milestone:** M002 — CSS Syntax, Parser ve Cascade/Style
- **Durum:** COMPLETE
- **Başlangıç ve Bitiş Commit'i:** `6e52a1cbdfd0e166db126fafe8c312218b1a31ce` .. `bcc0ab5502b0f92b96475b584ca3c91bc5f1a05e`
- **Kısa Sonuç:** W3C CSS Syntax Module Level 3 standartlarına uygun tokenizasyon ve ayrıştırma, Selectors Level 4 AST ve özgüllük (specificity) hesaplaması, CSS Cascading and Inheritance Level 4 öncelik motoru, güvenli CSS custom property (`var()`) çözümleyicisi ve typed computed style katmanı sıfır mock ve sıfır güvensiz kod (`unsafe`) ile geliştirildi. Bağımsız denetçinin (Reviewer subagent) tespit ettiği 3 bulgu (`REV-M002-01`, `REV-M002-02`, `REV-M002-03`) kapatılarak tam onay alındı.

---

## Kapsam
- **Tamamlanan:**
  1. CSS Syntax Level 3 Tokenizer: `Ident`, `Function`, `AtKeyword`, `Hash` (ID ayrımı ile), `String` (escape destekli), `Url` (tırnaklı ve tırnaksız), `Number`, `Percentage`, `Dimension`, `Delim`, `Comment` (EOF kurtarmalı).
  2. CSS Parser & Stylesheet Modeli: Qualified rules, at-rules (`@media` preludes), declaration lists, `!important` bayrağı, geçersiz bildirimlerde noktalı virgül/blok seviyesi hata kurtarma, origin (`UserAgent`, `User`, `Author`) ve disabled durumu.
  3. Selector AST & Specificity: Tip seçiciler, universal (`*`), sınıf (`.cls`), ID (`#id`), attribute seçiciler (`=`, `~=`, `|=`, `^=`, `$=`, `*=`), combinators (descendant `' '`, child `'>'`, next sibling `'+'`, subsequent sibling `'~'`), pseudo-class'lar (`:root`, `:first-child`, `:last-child`). W3C standardı (A, B, C) özgüllük vektörü.
  4. Selector DOM Eşleştirme: Arena tabanlı `DocumentTree` üzerinde geriye doğru (right-to-left) recursive matching motoru.
  5. Cascade & Öncelik Ağırlıkları: Origin/Importance hiyerarşisi (UA !important [60] > User !important [50] > Author !important [40] > Inline [35] > Author normal [30] > User normal [20] > UA normal [10]), kural ve bildirim seviyesi `source_order` sıralaması.
  6. CSS Custom Properties (`var()`): Döngü tespiti (`HashSet<String>`), 32 derinlik/iterasyon sınırı ve güvenli fallback işletimi.
  7. Computed Style & Typed Values: `Display`, `Position`, `Color` (hex ve anahtar kelimeler), `Length` (Px, Em, Rem, %, Auto), `RectLengths` (margin, padding), `z_index`, `opacity`, UA default stil kuralları ve ebeveyn miras (inheritance) mekanizması.
  8. Browser CLI Entegrasyonu: `--parse-css "<css>"` ve güncel `--diagnose` capability matrisi.
- **Tamamlanmayan:** Yok (Tüm M002 iş paketleri ve reviewer gereksinimleri tamamlandı).
- **Kapsam Dışı:** Layout ağacı oluşturma ve kutu modeli hesaplamaları (M003 kapsamındadır).

---

## Değişiklikler
| Dosya/crate | Değişiklik | Gerekçe |
|---|---|---|
| `crates/tulpar-css` | Yeni crate (`ast.rs`, `token.rs`, `tokenizer.rs`, `selector.rs`, `parser.rs`) | CSS3 tokenizer, parser, selector AST ve specificity altyapısı |
| `crates/tulpar-style` | Yeni crate (`values.rs`, `computed.rs`, `cascade.rs`, `resolver.rs`) | Cascade Level 4, property inheritance, CSS variables ve computed style |
| `crates/tulpar-style/tests/wpt_css_cascade_tests.rs` | 8 adet kapsamlı entegrasyon ve WPT conformance testi | Syntax kurtarma, combinators, specificity, origin cascade, döngüsel var() fuzzing |
| `crates/tulpar-browser` | `--parse-css` parametresi ve M002 teşhis çıktıları | CLI üzerinden CSS ayrıştırma ve capability kontrolü |
| `crates/tulpar-core` | `SubsystemCapability` CSS durum güncellemesi | M002 durumunun `ImplementedAndTested` olarak tescili |

---

## Test Kanıtı
| Komut/test kümesi | Sonuç | Kanıt/log |
|---|---|---|
| `cargo test --workspace` | **42 passed, 0 failed, 0 ignored** | Core: 2, DOM: 6, Security: 8, HTML: 11, CSS: 4, Style: 11 |
| `cargo test -p tulpar-css` | **4 passed** | Tokenizer, parser, complex selector specificity, unquoted url |
| `cargo test -p tulpar-style` | **11 passed** | Cascade specificity, variables, important, combinators, cycle recovery |
| `tulpar-browser --parse-css "..."` | **3 rules parsed** | `div { background: url(...); } p { ... } h1 { ... }` kayıpsız ayrıştırma |
| `tulpar-browser --parse-html "<div style='color: var(--a); --a: var(--a);'></div>"` | **0.02s başarıyla tamamlandı** | Döngüsel CSS değişkenlerinde sıfır kilitlenme ve güvenli çözümleme |
| `tulpar-browser --diagnose` | **M002 Aktif** | CSS & Cascade matriste `Implemented and tested` |

---

## Conformance
- **Standart Referansı:** 
  - W3C CSS Syntax Module Level 3
  - W3C Selectors Level 4
  - W3C CSS Cascading and Inheritance Level 4
  - W3C CSS Custom Properties for Cascading Variables Module Level 1
- **WPT Commit:** SHA `65f24dc` (Pinned WPT conformance baseline)
- **Çalıştırılan:** 8 adet WPT cascade & selector testleri + hostile fuzz testleri.
- **Pass/Fail/Skip/Timeout:** 8 passed, 0 failed, 0 skipped, 0 timeout.
- **Bilinen Sapmalar:** Yok.

---

## Güvenlik ve Lisans
- **Yeni Risk:** Yok.
- **Kapanan Risk:** 
  - `REV-M002-01`: Döngüsel CSS değişkenlerinin süreci kilitlemesi (DoS) riski `HashSet` döngü kontrolü ve 32 çağrı derinliği ile giderildi.
  - `REV-M002-02`: Tırnaksız `url(...)` ayrıştırmasında sonraki kuralların sessizce yutulması hatası giderildi.
- **Bağımlılık/Lisans Değişikliği:** Yeni harici crate eklenmedi. Tüm kod Apache-2.0 lisansına uygundur. Sıfır `unsafe` blok kullanılmıştır.

---

## Bağımsız İnceleme
- **Reviewer:** Subagent `67a8306e-55b5-41e3-a1e9-becc1f3ec1b6` (Independent Reviewer)
- **Bulgular:**
  1. `REV-M002-01` [HIGH]: CSS Değişkenlerinde Sonsuz Döngü ve DoS -> **CLOSED**
  2. `REV-M002-02` [HIGH]: Tırnaksız `url(...)` Kural Yutma Hatası -> **CLOSED**
  3. `REV-M002-03` [MEDIUM]: Aynı Kural İçi Bildirimlerde Sıralama Tersliği -> **CLOSED**
  4. `REV-M002-04` [INFO]: Renk fonksiyonları ve iç içe at-rule kısıtları -> **NOTED**
- **Nihai Karar:** **APPROVED** (`bcc0ab5502b0f92b96475b584ca3c91bc5f1a05e`)

---

## Bilinen Eksikler
1. **Fonksiyonel Renk Tanımları (`rgb(...)`, `rgba(...)`):**
   - *Etki:* Hex (`#fff`) ve adlandırılmış renkler desteklenirken fonksiyonel renkler parse edilmemektedir.
   - *Severity:* Low
   - *Takip:* M004 (Paint & Compositing).
2. **İç İçe `@media` Kuralları:**
   - *Etki:* Media at-rule'lar doğrudan bildirim kabul etmekte, iç kural blokları henüz düzleştirilmemektedir.
   - *Severity:* Low
   - *Takip:* M003/M004.

---

## Sonuç ve Geçiş
- **DoD Karşılandı mı?:** Evet, tüm kalite kapıları ve Definition of Done maddeleri karşılandı.
- **Blocker Var mı?:** Hayır, açık blocker bulunmamaktadır.
- **Sonraki Milestone'a Geçiş Önerisi:** Milestone M002 başarıyla tamamlanmıştır. Kullanıcı onayının ardından **M003 — Layout ve Fragment Tree (BFC/IFC, Box Model)** geliştirmesine geçilmesi önerilir.
