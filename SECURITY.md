# Tulpar Engine Güvenlik Politikası ve Güvenlik Açığı Müdahale Programı (SECURITY.md)

**The Tulpar Engine Project** kullanıcılarının, geliştiricilerinin ve entegratörlerinin güvenliğini ve gizliliğini en yüksek öncelikle ele alır. Bu belge; güvenlik açığı bildirim sürecini, koordineli açıklama (Coordinated Vulnerability Disclosure - CVD) kurallarını, SLA sürelerini, CVE/CNA hazırlık standartlarını ve Sürüm Engelleyici (Release Blocker) politikasını düzenler.

---

## 1. Güvenlik Açığı Bildirimi (Reporting a Vulnerability)

Tulpar Engine'de (kum havuzu kaçışı, siteler arası veri sızıntısı, bellek bozulması, uzaktan kod yürütme, DoS vb.) bir güvenlik açığı tespit ettiğinizde, **kesinlikle herkese açık GitHub issue veya tartışma açmayınız.**

Lütfen bulgunuzu gizli olarak şu e-posta adresine iletiniz:
📧 **`security@tulpar.org`** (PGP anahtarı talep üzerine temin edilir)

### Bildirimde Bulunması Gerekenler:
1. **Açık Türü:** (Örn. OS Sandbox kaçışı, CORB bypass, memory leak, DoS, heap use-after-free).
2. **Etkilenen Bileşen:** İlgili kütüphane (`tulpar-security`, `tulpar-process`, `tulpar-js`, `tulpar-paint` vb.).
3. **Sürüm / Commit:** Kesin Git commit hash'i veya sürüm numarası.
4. **Tekrarlanabilir PoC:** Asgari (minimal) HTML/CSS/JS veya ağ yükü içeren kanıt kodu (Proof-of-Concept).
5. **Etki Analizi:** Varsa önerilen yama veya geçici azaltma (mitigation) önerisi.

---

## 2. Müdahale ve Çözüm SLA Süreleri (Response & Remediation SLA)

Tulpar Güvenlik Müdahale Ekibi şu azami sürelere uymayı taahhüt eder:

| Şiddet Derecesi | CVSS v3.1 Puanı | İlk Yanıt SLA | Yama / Hotfix Yayınlama SLA |
| :--- | :--- | :--- | :--- |
| **Critical** | 9.0 – 10.0 | $\le$ **12 saat** | $\le$ **24–48 saat** (Acil Güvenlik Yaması) |
| **High** | 7.0 – 8.9 | $\le$ **24 saat** | $\le$ **7 takvim günü** |
| **Medium** | 4.0 – 6.9 | $\le$ **48 saat** | $\le$ **30 takvim günü** |
| **Low / Info** | 0.1 – 3.9 | $\le$ **5 iş günü** | Bir sonraki planlı kararlı sürüm treni |

---

## 3. CVE / CNA ve Koordineli İfşa Politikası (Coordinated Disclosure)

* **CVE / CNA Hazırlığı:** Tulpar Engine, raporlanan her Critical ve High dereceli güvenlik açığı için bağımsız CVE tanımlayıcısı (CVE ID) talep eder veya yetkili CNA (CVE Numbering Authority) işbirliğiyle ortak bülten yayınlar.
* **Gizlilik ve Ambargo:** Güvenlik açıkları, yama hazır olup tüm desteklenen kararlı sürümlere uygulanana kadar (veya azami 90 günlük karşılıklı mutabakat süresince) gizli tutulur.
* **Kamuoyu Güvenlik Bülteni:** Düzeltme yayınlandığında, araştırmacının katkısı açıkça belirtilerek (araştırmacı anonimlik talep etmedikçe) resmi sürüm notlarında ve `SECURITY.md` danışma arşivinde yayınlanır.

---

## 4. Sürüm Engelleyici Politikası (Release Blocker Policy)

Tulpar Engine V3 yönetişim kuralları gereği:
> **Zorunlu Kural:** Çözümlenmemiş, doğrulanmış veya aktif olarak istismar edilebilir **Critical** ya da **High** dereceli herhangi bir güvenlik açığı var olduğu sürece hiçbir genel sürüm (General Availability - GA) **yayınlanamaz**. Sürüm durumu anında `BLOCKED` ilan edilir.

---

## 5. Mühendislik Gerçekçiliği ve Dürüstlük İlkesi

* **"Sıfır Zafiyet" İddiası Kesinlikle Yasaktır:** Karmaşık bir web tarayıcı motorunda mutlak kusursuzluk veya "sıfır zafiyet" iddia edilemez. Güvenlik, statik bir durum değil; sürekli ve dinamik bir süreçtir.
* **"7 Gün Çökmedi" Güvenlik Kanıtı Değildir:** Bir fuzzer veya soak testinin 7 gün boyunca çökmemiş olması, yazılımın güvenli olduğunun kanıtı sayılamaz. Tulpar projesi; continuous fuzzing (ASan/UBSan/libFuzzer), Miri ile aliasing denetimi, statik analiz ve sürekli kırmızı takım (adversarial) denetimleriyle savunmasını katmanlı olarak sürdürür.

---

## 6. Desteklenen Sürümler

| Sürüm Treni | Destek Durumu | Açıklama |
| :--- | :--- | :--- |
| **v3.x (Geliştirme / Kararlı Adayı)** | **Aktif Destekleniyor** | V3 master geliştirme dalı ve aktif kilometre taşları |
| **v2.x (Önceki Sürüm)** | **Kritik Güvenlik Yamaları** | Yalnızca Critical/High yamalar backport edilir |
| **v1.x (Eski)** | Desteklenmiyor | Kullanımdan kaldırıldı |
