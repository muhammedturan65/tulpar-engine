# Kalite Kapıları ve Definition of Done

Bir milestone ancak aşağıdaki maddeler sağlanırsa tamamlandı sayılır.

## Kod
- Kod ilgili crate sınırlarına uygun.
- Public API değişiklikleri belgeli ve gerekçeli.
- `unsafe` blokları açıklanmış ve mümkünse minimize edilmiş.
- Hata yönetimi panic yerine kontrollü sonuç döndürüyor.
- Kaynak tüketimi ve limitler düşünülmüş.
- Platforma özgü kod uygun modülde tutulmuş.

## Test
- Yeni davranış için pozitif, negatif, sınır ve hata kurtarma testleri var.
- Regression testleri eklenmiş.
- Testler deterministik; zaman/ağ bağımlılıkları kontrol altında.
- Test fixture'ları gerçek destek olarak sunulmuyor.
- İlgili WPT/Test262/başka conformance testleri sürüm/commit ile kaydedilmiş.
- Fuzz hedefleri kritik parser ve veri sınırlarını kapsıyor.

## Review
- Uygulayıcıdan farklı agent/session review yapmış.
- Security review gerekli risklerde ayrıca yapılmış.
- Bulgular severity, dosya/satır, etki, yeniden üretim ve önerilen düzeltmeyle yazılmış.
- Kritik/yüksek bulgular kapanmadan milestone kapanmaz.

## Rapor
- Değişen dosyalar ve mimari etkiler.
- Çalıştırılan komutlar ve gerçek sonuçları.
- Çalıştırılamayan testler ve nedenleri.
- Bilinen eksikler ve desteklenmeyen özellikler.
- Performans ölçümü varsa makine/OS/build/profile bilgisi.
- Sonraki aşamaya geçiş önerisi.

## Severity
- Critical: uzaktan kod çalıştırma, sandbox escape, ciddi cross-origin veri sızıntısı, veri kaybı.
- High: güvenlik sınırı ihlali, yaygın crash, ciddi standard sapması.
- Medium: sınırlı davranış hatası, önemli uyumluluk/perf sorunu.
- Low: küçük uyumsuzluk, dokümantasyon veya düşük etkili kusur.
- Info: öneri veya teknik borç.
