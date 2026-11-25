# Tulpar Engine — İşleme Hattı Mimarisi (Rendering Pipeline)

## 1. Pipeline Aşamaları

Tulpar Engine'in render hattı, ham baytlardan ekrandaki piksellere kadar olan süreci kesin aşamalara ayırır:

```mermaid
flowchart LR
    Bytes[Byte Stream] --> Tokenize[HTML Tokenizer]
    Tokenize --> TreeBuild[Tree Builder]
    TreeBuild --> DOM[DOM Tree]
    DOM --> Style[Style & Cascade]
    CSS[CSS Rules] --> Style
    Style --> Layout[Layout & Box Model]
    Layout --> Fragment[Fragment Tree]
    Fragment --> Paint[Display List Generation]
    Paint --> Composite[Compositor / wgpu]
    Composite --> Screen[Pixel Presentation]
```

## 2. Aşamaların Ayrımı ve İnvariant'lar

1. **HTML Tokenizer (`tulpar-html`):**
   - Girdi: UTF-8 bayt akışı veya Unicode kod noktaları.
   - Çıktı: HTML Token akışı (Doctype, StartTag, EndTag, Character, Comment, EOF).
   - Durum makinesi (State Machine) standart WHATWG spesifikasyonuna uygundur.

2. **HTML Tree Construction (`tulpar-html`):**
   - Girdi: HTML Token akışı.
   - Çıktı: DOM Ağacı mutasyonları.
   - Insertion mode yönetimi, foster parenting ve adoption agency algoritmalarını işletir.

3. **DOM Ağacı (`tulpar-dom`):**
   - Node hiyerarşisi arena tahsisi (arena allocation) veya güvenli indeksleme ile tutulur.
   - Döngüsel referanslar (cycle) engellenir.
   - Doğrudan stil veya düzen verisi içermez.

4. **Stil ve Kaskad (`tulpar-css` & `tulpar-style`):**
   - CSS kuralları parse edilerek Selector AST oluşturulur.
   - Özgüllük (Specificity) ve origin (User Agent, User, Author) hesabı yapılır.
   - Her DOM elementi için `ComputedStyle` hesaplanır.

5. **Yerleşim ve Parça Ağacı (`tulpar-layout`):**
   - Girdi: DOM ve ComputedStyle.
   - Çıktı: Fragment Tree (koordinatlar, kutu boyutları, satır kırılımları).
   - Layout state DOM düğümlerine doğrudan yazılmaz; bağımsız fragment nesneleri üretilir.

6. **Çizim ve Ekran Listesi (`tulpar-paint`):**
   - Fragment ağacı gezilerek z-index ve istifleme bağlamlarına (stacking contexts) göre sıralanmış `DisplayList` oluşturulur.
   - Komutlar: DrawRect, DrawText, DrawImage, ClipRect, PushTransform, PopTransform vb.

7. **Kompozitör ve Rasterizasyon (`tulpar-compositor`):**
   - `DisplayList` komutları GPU katmanlarına bölünür.
   - `wgpu` donanım hızlandırma arayüzü ile GPU dokuları üzerinde çizilir ve ekrana basılır.
