# ADR-0005: Pencereleme ve Olay Soyutlaması: Winit Sınırları

## Durum
Onaylandı

## Bağlam
Motorun ilk prototiplerinde ve pencereli çalıştırılmasında çapraz platform bir pencere kütüphanesine ihtiyaç vardır. Ancak pencereleme kütüphanesinin tipleri motorun iç katmanlarına (DOM, layout, paint vb.) sızarsa motor kilitlenir ve bağımsız gömülebilir (embeddable / headless) motor kimliği kaybolur.

## Karar
1. İlk pencereleme ve kullanıcı girdisi (fare, klavye, yeniden boyutlandırma) prototipinde **`winit`** kullanılacaktır.
2. `winit` veri tipleri motorun iç modüllerine yayılmayacaktır; `tulpar-platform` veya `tulpar-browser` sınırında motorun kendi genel olay tiplerine (`TulparEvent`, `TulparMouseEvent`, `TulparKeyboardEvent`) dönüştürülecektir.
3. Motorun headless (pencersiz, test/CI ve CLI tabanlı) çalışma kabiliyeti her zaman korunacaktır.

## Sonuçlar
- **Artılar:** Hızlı prototipleme, Windows/Linux/macOS olay döngüsü desteği.
- **Ödünleşimler:** Tip dönüşüm adaptörü yazımı.
