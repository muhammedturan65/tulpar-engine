# ADR-0003: GPU Donanım Hızlandırma ve Kompozisyon İçin wgpu Tercihi

## Durum
Onaylandı

## Bağlam
Modern web sayfaları akıcı kaydırma (scrolling), animasyonlar ve katman kompozisyonu için GPU donanım hızlandırmasına ihtiyaç duyar. Seçenekler arasında doğrudan platform API'leri (DirectX 12, Vulkan, Metal), Skia/Skulpin, Vello ve wgpu bulunmaktadır.

## Karar
1. Grafik kompozitör ve rasterizasyon arka ucu olarak **`wgpu`** kullanılacaktır.
2. `wgpu`, WebGPU standardını temel alan ve arka planda Vulkan, Metal, Direct3D 12 ve WebGL'e derlenebilen taşınabilir bir Rust GPU soyutlamasıdır.
3. CPU fallback (yazılımsal rasterizasyon), donanımsız test ve CI ortamları için açıkça desteklenecek bir alternatif olarak tasarlanacaktır.
4. Başka bir grafik kütüphanesi (Skia vb.) yeni bir ADR onaylanmadan zorunlu bağımlılık haline getirilemez.

## Sonuçlar
- **Artılar:** Saf Rust API, Windows/Linux/macOS çapraz platform desteği, modern grafik pipeline (compute ve render pipelines).
- **Ödünleşimler:** Donanım uyumsuzluklarında fallback yönetimi gerektirir; aygıt kaybı (device loss) senaryoları dikkatle yönetilmelidir.
