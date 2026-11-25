# Milestone Raporu: M000 — Araştırma, Mimari ve Proje Temeli

## Özet
- **Milestone:** M000 — Araştırma, Mimari ve Proje Temeli
- **Durum:** COMPLETE (Onaylandı)
- **Başlangıç Commit:** `root` (Boş depo)
- **Bitiş Commit:** `908ab86f59c02de08119ee37ee116b73c6d4bc86`
- **Kısa Sonuç:** Proje temeli sıfırdan kurulmuş; Git deposu başlatılmış; Apache-2.0 ve NOTICE dosyaları eklenmiş; asgari mimari dokümantasyonu, tehdit modeli, risk kütüğü ve ADR seti (ADR-0001..0007) hazırlanmış; Özel Blocker R-005 (Public Suffix List & Site İzolasyonu) ICANN ve Private suffix ayrımıyla kodlanıp test edilmiş; bağımsız reviewer onayı alınmıştır.

---

## Kapsam

### Tamamlanan:
1. **Sürüm Kontrolü ve Depo Temeli:** Git deposu (`.git`), standart Rust `.gitignore`, Apache-2.0 `LICENSE` ve `NOTICE` dosyaları oluşturuldu.
2. **Derleme ve Araç Zinciri Çözümü:** GNU/MinGW yerleşik kütüphanelerini içeren `rust-gnu` (Rust 1.100.0) geliştirme ortamına başarıyla kuruldu.
3. **M000 Asgari Dokümantasyon Seti:**
   - `architecture/overview.md` (19 katmanlı modüler mimari ve crate sınırları)
   - `architecture/process-model.md` (Browser/Renderer/GPU/Network/Storage çok süreçli ayrımı ve IPC modeli)
   - `architecture/rendering-pipeline.md` (Tokenize -> TreeBuilder -> DOM -> Style -> Layout -> Paint -> Composite)
   - `architecture/threat-model.md` (Parser, JS runtime, PSL, Network, Sandbox saldırı yüzeyleri)
   - `architecture/risk-register.md` (R-001..R-009 aktif risk tablosu)
   - `architecture/public-suffix-list-spec.md` (R-005 PSL kural motoru ve güvenlik spesifikasyonu)
4. **Mimari Karar Kayıtları (ADR):**
   - `ADR-0001`: Proje Dili ve Modüler Workspace / Crate Politikası (Rust)
   - `ADR-0002`: JavaScript Motoru Olarak Boa ve `JsRuntime` Adapter Katmanı
   - `ADR-0003`: GPU Donanım Hızlandırma ve Kompozisyon İçin `wgpu` Tercihi
   - `ADR-0004`: Ağ ve Protokol Yığını: Hyper, Rustls ve Quinn
   - `ADR-0005`: Pencereleme ve Olay Soyutlaması: Winit Sınırları
   - `ADR-0006`: Origin/Site Ayrıştırmalı Kalıcı Depolama: SQLite
   - `ADR-0007`: Yaşayan Standartlar ve WPT Commit Sabitleme Stratejisi
5. **Araştırma ve Yönetişim Dokümanları:**
   - `research/engine-architecture-comparison.md` (Blink/RenderNG, Gecko/WebRender ve WebKit mimari dersleri)
   - `roadmap/README.md` (M000–M013 aşamaları ve geçiş kapıları)
   - `agents/README.md` (17 uzman rolün dosya/crate sahipliği ve reviewer eşleştirmesi)
6. **M000 Minimal Kod Tabanı ve R-005 Çözümü:**
   - `crates/tulpar-core`: Typed IDs (`NodeId`, `FrameId`, `PageId`, `TabId`, `ProcessId`), geometri (`Point`, `Size`, `Rect`), yetenek teşhis tanımları.
   - `crates/tulpar-security`: `Origin` modeli, Public Suffix List (ICANN ve Private suffix ayrımı, wildcard ve exception kuralları, fail-closed fallback), Schemeful Site hesaplayıcı.
   - `crates/tulpar-browser`: CLI ve `--diagnose` bayrağı ile dürüst yetenek durumu raporlayıcı.
7. **Bağımsız Denetim:** `16-INDEPENDENT-REVIEWER` tarafından kod, test ve doküman denetimi yapılarak `APPROVED` kararı verildi.

### Tamamlanmayan (Doğal Olarak Sonraki Aşamaların Kapsamında):
- HTML Tokenizer ve Tree Builder (M001)
- Core DOM mutasyonları ve WPT entegrasyonu (M001)
- CSS Syntax parser ve cascade (M002)

### Kapsam Dışı:
- M000 araştırma ve temel aşaması olduğu için HTML parsing veya CSS layout algoritmaları bu aşamada kasıtlı olarak başlatılmamıştır; sahte destek iddiasında bulunulmamıştır.

---

## Değişiklikler

| Dosya / Crate | Değişiklik Türü | Gerekçe |
|---|---|---|
| `.gitignore`, `LICENSE`, `NOTICE` | Yeni Dosya | Git kontrolü, Apache-2.0 telif hakkı ve 3. taraf bildirimleri |
| `Cargo.toml`, `Cargo.lock` | Yeni Dosya | Modüler workspace tanımı (`tulpar-core`, `tulpar-security`, `tulpar-browser`) |
| `architecture/*.md` (6 dosya) | Yeni Dosya | M000 asgari mimari, süreç, tehdit ve PSL belgeleri |
| `decisions/ADR-0001..0007.md` | Yeni Dosya | Onaylanmış 7 temel mimari kararın resmi kaydı |
| `research/`, `roadmap/`, `agents/` | Yeni Dosya | Karşılaştırmalı araştırma, M000-M013 planı ve subagent sahiplik matrisi |
| `crates/tulpar-core` | Yeni Crate | Temel tipler, geometri, typed IDs ve yetenek teşhis modeli |
| `crates/tulpar-security` | Yeni Crate | R-005 PSL entegrasyonu, Origin modeli, Schemeful Site hesaplama |
| `crates/tulpar-browser` | Yeni Crate | CLI ve `--diagnose` durum çıktısı |

---

## Test Kanıtı

| Komut / Test Kümesi | Sonuç | Gerçek Konsol Kanıtı |
|---|---|---|
| `cargo test --workspace` | **PASS (10/10)** | `test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s` |
| `origin::tests::test_same_origin` | **PASS** | Şema, host ve port doğrulaması |
| `origin::tests::test_opaque_origin_isolation` | **PASS** | Opaque origin izolasyonu |
| `psl::tests::test_icann_domains` | **PASS** | `example.com`, `com.tr`, `bel.tr`, `police.uk` eTLD+1 testleri |
| `psl::tests::test_private_domains_isolation` | **PASS** | `tulpar.github.io` != `malicious.github.io` izolasyon doğrulaması |
| `psl::tests::test_wildcard_and_exceptions` | **PASS** | `*.kawasaki.jp` wildcard ve `!city.kawasaki.jp` exception kuralları |
| `psl::tests::test_idn_punycode_domains` | **PASS** | Çin `.中国` (`site.xn--fiqs8s`) IDN doğrulaması |
| `psl::tests::test_ip_literals_and_localhost` | **PASS** | IPv4, IPv6 ve localhost ayrıştırma bypass doğrulaması |
| `psl::tests::test_fail_closed_safe_fallback` | **PASS** | Bilinmeyen TLD için güvenli fallback ayrıştırması |
| `geometry::tests::test_rect_contains` | **PASS** | Geometri sınırlayıcı kutu testi |
| `id::tests::test_id_equality_and_display` | **PASS** | Typed IDs eşitlik ve format testi |
| `cargo run -p tulpar-browser -- --diagnose` | **PASS** | Kod: 0, tüm alt sistem kabiliyet matrisi eksiksiz ve dürüstçe listelendi |

---

## Conformance
- **Standart Referansı:** WHATWG HTML (Origin, Same-Site), RFC 6454 (The Web Origin Concept), Mozilla Public Suffix List Specification.
- **WPT Commit:** WPT entegrasyonu M001'de `html/syntax/` ve `dom/` test kümeleriyle pinlenecektir.
- **Çalıştırılan:** 10 birim testi (tamamı başarılı).
- **Bilinen Sapmalar:** Yok.

---

## Güvenlik ve Lisans
- **Yeni Risk:** Yok.
- **Kapanan Riskler:** 
  - **R-005 (Özel Blocker):** Public Suffix List public/private ayrımı, wildcard/exception kuralları ve fail-closed fallback ile başarıyla kapatıldı.
  - **ENV-BLOCKER:** Rust araç zinciri eksikliği `rust-gnu` ile çözüldü.
- **Bağımlılık / Lisans:** Apache-2.0 lisansı uygulandı; üçüncü taraf standart ve kütüphane atıfları `NOTICE` dosyasına işlendi. `crates/` sıfır dış bağımlılıkla (saf standart kütüphane) geliştirildi.

---

## Bağımsız İnceleme (Independent Review)
- **Reviewer:** `16-INDEPENDENT-REVIEWER`
- **Tarih:** 2026-11-25
- **İncelenen Commit:** `908ab86f59c02de08119ee37ee116b73c6d4bc86`
- **Bulgular:**
  - `REV-M000-001 (Info)`: LICENSE dosyasında Apache-2.0 tam metninin bulunması önerisi (Teknik engel yok).
  - `REV-M000-002 (Info)`: `is_ip_literal` fonksiyonunun ileride `std::net::IpAddr` ile güçlendirilmesi önerisi (M006).
- **Açık Critical/High Bulgu:** 0 (SIFIR).
- **Nihai Reviewer Kararı:** **APPROVED (ONAYLANDI)**.

---

## Sonuç ve Aşama Geçişi
- **Definition of Done (DoD) Karşılandı mı?:** EVET.
- **Açık Blocker Var mı?:** HAYIR (R-005 ve ortam blokerları kapandı).
- **Sonraki Milestone'a Geçiş Önerisi:** M000 başarıyla tamamlanmıştır. Kullanıcı onayı alındığında doğrudan **M001 — HTML Tokenizer, Tree Construction ve DOM Temeli** aşamasına geçilebilir.
