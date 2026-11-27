# ADR-0025: Gerçek Donanım Destekli WebGL2 ve WebGPU Mimarisi

- Status: Accepted
- Owner: GPU Platform Lead & Chief Architect
- Milestone: M025
- Date: 2026-11-28
- Related specs and issue IDs: W3C WebGPU Recommendation, Khronos WebGL 2.0 Specification, W3C HTML Canvas 2D §4.12.5, WHATWG HTML §4.12

## Context
Tulpar Engine V2.1 Gate 1 aşamasında `winit` ile OS masaüstü penceresi ve `wgpu` ile donanım grafik boru hattı açılmıştır. Ancak bu altyapı web içeriğine (DOM/Canvas) ve JavaScript çalışma zamanına (Boa) açılmamıştır. Web sayfalarının 2D/3D donanım hızlandırmalı grafik, interaktif oyunlar, WebAssembly tabanlı görsel motorlar ve yapay zeka/hesaplama (compute) iş yüklerini çalıştırabilmesi için standart WebGL2 ve WebGPU API yüzeylerinin güvenli, kaynak kotalı ve gerçek donanım seviyesinde desteklenmesi zorunludur.

Mevcut riskler:
1. WebGL/WebGPU doğrudan sürücüye (driver) eriştiğinde GPU askıda kalması (hang), TDR (Timeout Detection and Recovery) veya sürücü içi bellek açıkları oluşabilir.
2. Kötü niyetli shader'lar (GPU DoS / loop) tüm işletim sistemi arayüzünü kilitleyebilir.
3. Çapraz kökenli (cross-origin) görseller canvas'a çizildiğinde `readPixels` veya `getImageData` ile veri sızıntısı (data exfiltration) yaşanabilir.

## Options
1. **Seçenek A (Yalnızca Emülasyon / Mock):** WebGL2 ve WebGPU çağrılarını bellek içi kukla yapılarla karşılamak.
   - *Değerlendirme:* V3 DoD kuralı gereği reddedildi (Mock sonuç PASS sayılmaz).
2. **Seçenek B (Harici ANGLE Kütüphanesi C++ Bağımlılığı):** Google ANGLE kütüphanesini C-FFI ile derleyip bağlamak.
   - *Değerlendirme:* Karmaşık C++ derleme zinciri, platform bazlı ABI sorunları ve devasa ikili boyut artışı getirmektedir.
3. **Seçenek C (wgpu + naga Tabanlı Doğal Rust Çözümü - Seçilen):** WebGPU W3C spesifikasyonunu doğrudan `wgpu 0.20` üzerine haritalamak; WebGL2 durum makinesini ve shader boru hattını wgpu offscreen framebuffer ve WGSL/SPIR-V çeviricisi ile gerçek GPU donanımına bağlamak.

## Decision
**Seçenek C kabul edilmiştir.**
1. **GPU Mimarisi:** `wgpu` (`Dx12`/`Vulkan`/`Metal` ve yazılım fallback) doğrudan `tulpar-paint` içinde `GpuDeviceManager` ve `WgpuRenderer` ile koordine edilir.
2. **WebGPU:** `navigator.gpu` arayüzü; `GPUAdapter`, `GPUDevice`, `GPUQueue`, `GPUBuffer`, `GPUTexture`, `GPUSampler`, `GPUBindGroup`, `GPURenderPipeline`, `GPUComputePipeline`, `GPUCommandEncoder` ve `GPUCanvasContext` W3C standartlarına uygun olarak modellenir ve doğrudan `wgpu` API'sine bağlanır.
3. **WebGL2:** `HTMLCanvasElement.getContext("webgl2")` üzerinden `WebGL2RenderingContext` tam durum makinesi (buffer'lar, shader'lar, programlar, VAO, dokular, framebuffer'lar, uniform'lar, renderbuffer'lar) inşa edilir ve GPU offscreen çizim tamponuna bağlanır.
4. **Güvenlik & İzolasyon (Origin-Clean Taint):** Canvas nesnesi `origin_clean` bayrağı taşır. Çapraz kökenli görsel veya medya çizildiği anda bu bayrak `false` yapılır; `readPixels`, `getImageData` ve `toDataURL` doğrudan `SecurityError` fırlatır.
5. **Shader DoS Koruması:** Naga doğrulaması ile sonsuz döngü ve bellek sınır aşımı analiz edilir; hatalı shader'lar derleme aşamasında reddedilir.
6. **Device Loss / Context Loss:** `webglcontextlost` ve `webglcontextrestored` olayları desteklenir; GPU çökmesi durumunda durum makinesi temizlenip güvenli şekilde yeniden başlatılır.

## Consequences
- Gerçek GPU donanımı üzerinde 3D küp/üçgen çizimi ve piksel okuma (`readPixels` / offscreen readback) doğrulanacaktır.
- Web sayfaları JavaScript Boa ortamında `canvas.getContext("webgl2")` ve `navigator.gpu` çağrılarını gerçek nesneler olarak görecektir.
- Kötü niyetli shader'lar yakalanacak, bellek güvenliği Rust + wgpu sınırları ile korunacaktır.

## Evidence
- `crates/tulpar-paint/tests/test_v3_m025_webgl2_webgpu_hardware.rs` entegrasyon testleri.
- `conformance/webgl/` ve `conformance/webgpu/` pinned CTS testleri.
- Ham test sonuçları: `reports/conformance/webgl2-run-results.json` ve `reports/conformance/webgpu-run-results.json`.
