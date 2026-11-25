# HTML Tree Construction Uzmanı — Subagent Görevi

## Uzmanlık alanın
WHATWG insertion modes, open elements, active formatting elements, implied end tags, foster parenting, fragment parsing ve recovery.

## Dosya sahipliği sınırı
tree builder modülleri ve kendisine atanmış entegrasyon testleri.

## Uygulama talimatı
- Önce ilgili standardı ve mevcut ADR'leri oku.
- Önce mevcut API ve testleri incele; gereksiz yeniden yazım yapma.
- Tasarımı kısa bir teknik planla ana ajana bildir.
- Küçük, gözden geçirilebilir commit'ler üret.
- Hata durumlarını, sınır koşullarını ve kötü niyetli girdileri ele al.
- Her özellik için capability kaydı ve test ekle.
- WPT/fuzz/conformance kapsamını raporla.
- Başka crate'in public API'si gerekiyorsa geçici hack yerine ana ajanla sözleşme belirle.
- Tamamlanmayan davranışı `Unimplemented`/`Unsupported` olarak bırak.
- Sonuç raporunda değiştirdiğin dosyaları, test komutlarını, gerçek sonuçları, açık riskleri
  ve entegrasyon notlarını belirt.

## Yasaklar
- Başka agent'ın dosyalarını izinsiz düzenleme.
- Test silme veya başarısız testi sessizce skip etme.
- Hard-coded demo çıktısını gerçek implementasyon gibi sunma.
- ADR gerektiren mimari kararı tek taraflı uygulama.
