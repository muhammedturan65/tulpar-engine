# ADR-0008: Canlı Pencere, GPU Compositor Yaşam Döngüsü, Hasar Takibi ve Hit-Testing Mimarisi

## Durum
Onaylandı (Milestone M014)

## Bağlam
M000–M013 aşamalarında Tulpar Engine, ekran dışı (offscreen) ve yazılımsal rasterizasyon (`SoftwareSurface`) üzerinde çalıştırılmıştır. M014 ile motorun canlı bir işletim sistemi penceresinde GPU donanım hızlandırması ile interaktif render yapması, fare/klavye olaylarını DOM düğümlerine eşlemesi (hit-testing) ve gereksiz tam çizimleri önlemek için hasar takibi (damage tracking) yapması gerekmektedir.

## Karar
1. **Pencere Soyutlaması (`PlatformWindow`):**
   - Pencere yaşam döngüsü, olay döngüsü ve ölçek faktörü (DPR) `PlatformWindow` trait'i arkasında soyutlanacaktır.
   - Winit veya platform yerel pencereleri motorun iç modüllerine sızmayacak; olaylar motorun kendi `InputEvent` tiplerine dönüştürülecektir.
   - Headless (ekran dışı / CI / benchmark) çalışma modu hiçbir harici pencere bağımlılığı olmadan %100 çalışmaya devam edecektir.
2. **GPU Compositor Pipeline (`wgpu` Entegrasyonu):**
   - Retained display list (çizim komut listesi) GPU komutlarına ve quad vertex/index buffer'larına dönüştürülecektir.
   - Cihaz kaybı (`DeviceLost`) ve bellek yetersizliği (`OutOfMemory`) durumlarında `GpuDeviceManager` otomatik olarak `SoftwareSurface` (ADR-0003 CPU fallback) moduna geçecek veya yüzeyi baştan oluşturacaktır.
3. **Hasar Takibi ve Kısmi Çizim (`DamageTracker`):**
   - Sabit kalan bölgelerin tekrar çizilmesini önlemek amacıyla dikdörtgen hasar takibi (`dirty_rects`) uygulanacaktır.
   - Tam doğrulamak için visual equivalence (tam çizim ile kısmi çizimin piksel eşdeğerliği) korunacaktır.
4. **Hit-Testing Mimarisi:**
   - Ekran koordinatları `(x, y)` -> Transform matrisi, kaydırma ofseti (scroll offset) ve kırpma kutusu (clip rect) süzgecinden geçirilerek doğru Fragment ve DOM `NodeId` değerine eşlenecektir.
5. **Kare Zamanlayıcı ve Pacing (`FrameScheduler`):**
   - 16.67 ms (60 FPS) ve yüksek yenileme hızları (120/144 Hz) için p50, p95, p99 kare süreleri ve düşen kare (dropped frame) metrikleri toplanacaktır.

## Sonuçlar
- **Artılar:** Akıcı 60 FPS etkileşim, GPU hızlandırması, sıfır CPU israfı (damage tracking), sağlam cihaz kaybı toparlanması.
- **Ödünleşimler:** Donanım uyumsuzluklarında otomatik CPU fallback devreye girmeli ve CI'da headless test edilmelidir.
