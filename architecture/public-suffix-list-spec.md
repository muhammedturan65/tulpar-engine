# Tulpar Engine — Public Suffix List (PSL) & Site İzolasyon Spesifikasyonu (R-005)

## 1. Amaç ve Kapsam
Bu belge, **R-005** numaralı güvenlik blocker'ını çözmek ve motorun tüm katmanlarında (çerezler, Web Storage, Cache, IPC ve süreç ataması) Same-Site ve Site Isolation kurallarını hatasız işletmek üzere hazırlanmıştır.

## 2. Kavramsal Tanımlar
- **Host:** Bir makinenin veya servisin ağ üzerindeki adı veya IP adresi (örn: `sub.example.co.uk`, `user.github.io`).
- **Public Suffix (eTLD):** İnternet kullanıcılarının doğrudan altında kayıt (domain registration) açabileceği üst seviye alan adı uzantısıdır (örn: `com`, `co.uk`, `com.tr`, `org.tr`).
- **Private Suffix:** Büyük platformların kendi kullanıcılarına alt alan adı tahsis ettiği, ancak genel eTLD olmayan özel ayrıştırma alanlarıdır (örn: `github.io`, `pages.dev`, `s3.amazonaws.com`).
- **Effective TLD plus One (eTLD+1 / Registrable Domain / Site):** eTLD'nin hemen bir solundaki etiketle birleşimidir (örn: `example.co.uk`, `user.github.io`).
- **Schemeful Site:** Şema (http / https) + eTLD+1 kombinasyonudur (örn: `https://example.co.uk`).

## 3. PSL Ayrıştırma Kuralları ve Algoritması

1. **Bölüm Ayrımı:**
   - Kural veri tabanında Mozilla PSL standartlarındaki `===BEGIN ICANN DOMAINS===` (Public Suffix) ve `===BEGIN PRIVATE DOMAINS===` (Private Suffix) bölümleri ayrı ayrı ayrıştırılır ve etiketlenir.
   - Her iki bölüm de eTLD sınırını belirlemede etkindir.
2. **Kural Eşleştirme Önceliği:**
   - **İstisna Kuralları (`!`):** En yüksek önceliğe sahiptir. (Örn: `!city.kobe.jp` -> `city.kobe.jp` registrable domain olur).
   - **Tam Eşleşme (Exact Match):** `co.uk`, `com.tr`, `github.io`.
   - **Joker Karakter (`*`):** `*.kawasaki.jp`.
   - **En Uzun Eşleşme (Longest Match):** Birden fazla eşleşme durumunda en çok etiket içeren kural geçerlidir.
3. **Uluslararası Alan Adları (IDN / Punycode):**
   - Karşılaştırmalar hem ASCII Punycode (`xn--...`) hem de normalize edilmiş Unicode kod noktaları düzeyinde deterministik olarak desteklenir.
4. **Fail-Closed Güvenli Fallback Politikası:**
   - PSL verisi eksikse veya host tanımlanamıyorsa, **asla belirsiz hostlar aynı site sayılmaz**.
   - Tanınmayan TLD durumunda güvenlik açığını önlemek için her etiket bağımsız bir site kabul edilir (fail-closed / isolated).

## 4. Test Vektörleri Matrisi

Aşağıdaki test senaryoları `tulpar-security` / `tulpar-core` birim testlerinde doğrulanacaktır:

| Host Girdisi | PSL Bölümü / Kural | Beklenen eTLD / Public Suffix | Beklenen Registrable Domain (Site) |
|---|---|---|---|
| `a.b.example.com` | ICANN (`com`) | `com` | `example.com` |
| `portal.ankara.bel.tr` | ICANN (`bel.tr`) | `bel.tr` | `ankara.bel.tr` |
| `api.finans.com.tr` | ICANN (`com.tr`) | `com.tr` | `finans.com.tr` |
| `service.police.uk` | ICANN (`police.uk`) | `police.uk` | `service.police.uk` |
| `tulpar.github.io` | PRIVATE (`github.io`) | `github.io` | `tulpar.github.io` |
| `malicious.github.io` | PRIVATE (`github.io`) | `github.io` | `malicious.github.io` |
| `sub.tulpar.github.io` | PRIVATE (`github.io`) | `github.io` | `tulpar.github.io` |
| `site.xn--fiqs8s` | ICANN (Çin IDN `.中国`) | `xn--fiqs8s` | `site.xn--fiqs8s` |
| `localhost` | Özel / Yerel | `localhost` | `localhost` |
| `192.168.1.1` | IPv4 Literal | Yok (IP) | `192.168.1.1` |
| `[::1]` | IPv6 Literal | Yok (IP) | `[::1]` |

## 5. Veri Kaynağı Güncelleme ve Sürümleme Politikası
- PSL verisi Mozilla PSL deposundan (`publicsuffix.org/list/public_suffix_list.dat`) periyodik olarak çekilir.
- Çekilen veri dosyasının Git commit SHA'sı, indirme tarihi ve SHA-256 özeti proje kaynak koduna sabitlenir (embedded compile-time or bundled resource).
- Runtime sırasında ağdan dinamik ve doğrulanmamış PSL çekilmez (MITM ve zehirleme saldırılarını engellemek amacıyla).
