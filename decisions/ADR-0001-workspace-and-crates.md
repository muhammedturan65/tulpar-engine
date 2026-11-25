# ADR-0001: Proje Dili ve Modüler Workspace / Crate Politikası

## Durum
Onaylandı

## Bağlam
Tulpar Engine, web standartlarını bağımsız ve bellek güvenli bir biçimde sıfırdan uygulamak üzere yola çıkmıştır. Çok büyük bir monolitik kütüphane derleme sürelerini uzatır, bağımlılık sınırlarını bulanıklaştırır ve katmanlar arası istenmeyen coupling yaratır.

## Karar
1. Projenin ana programlama dili **Rust** olacaktır.
2. Kod tabanı standart bir Cargo Workspace altında, sorumluluk alanlarına göre ayrılmış crate'ler halinde yapılandırılacaktır.
3. Sırf şemada yer aldığı için boş placeholder crate'ler oluşturulmayacaktır; her crate somut bir ihtiyaç doğduğunda eklenecektir.
4. İlk M000 aşamasında minimal ortak çekirdek tipler (`tulpar-core`) ve güvenlik kuralları (`tulpar-security`) tanımlanacaktır.
5. Crate'ler arasında döngüsel bağımlılık (circular dependency) kesinlikle yasaktır.
6. `unsafe` blokları en aza indirilecek, kullanıldığı yerlerde gerekçe ve güvenlik invariant'ı belgelenecektir.

## Sonuçlar
- **Artılar:** Güçlü tip güvenliği, katı mimari sınırlar, izole birim testleri, paralel derleme avantajı.
- **Ödünleşimler:** Crate sınırları arası veri dönüştürme maliyeti ve workspace yönetimi.
