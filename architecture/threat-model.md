# Tulpar Engine — Tehdit Modeli (Threat Model)

## 1. Varlıklar ve Güvenlik Hedefleri (Assets & Objectives)
1. **Kullanıcı Gizliliği:** Çerezler, yerel depolama verileri, oturum anahtarları, gezinme geçmişi.
2. **Sistem Bütünlüğü:** Kullanıcının işletim sistemi dosyaları, yürütülebilir dosyaları ve donanım kaynakları (kamera, mikrofon, mikroişlemci, bellek).
3. **Cross-Origin İzolasyonu:** Farklı kökenlere (origin/site) ait verilerin yetkisiz okunması veya değiştirilmesinin engellenmesi (SOP).
4. **Hizmet Sürekliliği:** Bellek taşması (OOM), DoS veya CPU kilitlenmelerinin önlenmesi.

## 2. Tehdit Kaynakları ve Saldırı Yüzeyleri (Attack Surface)

### A. Web İçerik Ayrıştırıcıları (Parser Exploits)
- Kötü niyetli hazırlanmış HTML, CSS, SVG, font ve medya dosyaları.
- Risk: Parser DoS, sınırsız bellek tüketimi (allocation abuse), döngü kilitlenmesi.
- Önlem: Fuzz testing, özyineleme derinlik sınırları (recursion depth limits), kaynak zaman aşımları.

### B. JavaScript Çalışma Zamanı (JS Engine Vulnerabilities)
- JIT açıkları, tür karmaşası (type confusion) veya bellek güvensizliği.
- Boa güvenli Rust ile yazılmış olmakla birlikte, karmaşık JS kodlarının sonsuz döngü veya OOM oluşturma riski bulunur.
- Önlem: JS çalışma zamanının izole bir süreçte çalışması, adil zamanlayıcı (fuel / instruction count limitleri) ve mikro-görev kontrol noktaları.

### C. Origin / Site İzolasyon İhlalleri (R-005 Public Suffix List)
- Public Suffix List doğru uygulanmazsa (`co.uk`, `com.tr` veya `github.io` gibi eTLD'lerin tek bir origin/site gibi kabul edilmesi) saldırgan başka sitelerin çerezlerini veya depolama alanlarını çalabilir.
- Önlem: R-005 doğrulaması; Mozilla Public Suffix List'in public ve private kurallarının ayrıştırılması, fail-closed fallback stratejisi.

### D. İstemci Tarafı Sahtecilik ve Ağ Saldırıları (Network & TLS)
- Sahte veya süresi dolmuş sertifikalar, TLS düşürme (downgrade), DNS zehirleme, CORS bypass.
- Önlem: `rustls` ile katı sertifika doğrulaması (insecure mode varsayılan olarak kapalıdır ve üretimde açılamaz).

### E. IPC ve Süreç İzolasyonu (Sandbox Escape)
- Renderer sürecinin ele geçirilmesi durumunda browser process'e gönderilen yetkisiz IPC çağrıları.
- Önlem: Sıkı IPC doğrulayıcı (validator), yetenek tabanlı erişim kontrolü (capability broker).
