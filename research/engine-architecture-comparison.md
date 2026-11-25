# Araştırma: Tarayıcı Motorları Mimari Karşılaştırması ve Çıkarılan Dersler

## 1. Giriş
Tulpar Engine bağımsız bir motordur; hiçbir açık kaynak tarayıcı motorunun kodunu kopyalamaz veya fork etmez. Ancak Blink (Chromium), Gecko (Firefox) ve WebKit mimarilerinin yıllar süren mühendislik evriminden önemli tasarım dersleri çıkarılmıştır.

## 2. Motor Karşılaştırması

| Kriter | Blink (RenderingNG) | Gecko (WebRender / Quantum) | WebKit | Tulpar Engine Kararı |
|---|---|---|---|---|
| **Ana Dil** | C++ | Rust (WebRender/Stylo) + C++ | C++ | **Saf Rust** |
| **GPU Kompozisyon** | Viz / Skia | WebRender (Rust tabanlı GPU sahne çizimi) | CoreAnimation / Metal / Cairo | **wgpu (WebGPU / Vulkan / D3D12 / Metal)** |
| **JS Motoru** | V8 (C++) | SpiderMonkey (C++) | JavaScriptCore (C++) | **Boa (Saf Rust) + `JsRuntime` Adapter** |
| **HTML/DOM** | C++ Tree Builder | C++ parser + Rust Stylo entegrasyonu | C++ DOM | **Tulpar Arena DOM & WHATWG State Machine** |
| **Ağ Katmanı** | Cronet / Chromium Network Service | Necko | NetworkProcess / CFNetwork | **hyper + rustls + quinn (Tokio tabanlı)** |
| **Depolama** | SQLite / LevelDB | SQLite / IndexedDB | SQLite | **SQLite (Origin/Site Partitioned)** |

## 3. Çıkarılan Temel Mimari Dersler
1. **İşleme Hattı Aşamalarının Ayrılması:** Blink'in RenderingNG mimarisinde kanıtlandığı gibi, DOM, Style, Layout, Paint ve Composite aşamaları kesinlikle birbirinden ayrılmalıdır. Layout işlemi asla doğrudan DOM düğümlerine boyut yazmamalı, bağımsız bir Fragment Tree üretmelidir.
2. **GPU Güvenliği ve Donanım Soyutlaması:** Gecko'nun WebRender ile kanıtladığı gibi, grafik komutlarının ayrı bir süreçte ve GPU donanım katmanında çalışması tarayıcı stabilitesini katbekat artırır.
3. **Bellek Güvenliği (Memory Safety):** Web tarayıcılarındaki kritik güvenlik açıklarının %70'inden fazlası Use-After-Free ve sınır aşımı (buffer overflow) kaynaklıdır. Tulpar Engine'in Rust ile yazılması bu açıkları dil seviyesinde bertaraf eder.
4. **Adapter Katmanı Zorunluluğu:** JS motoru veya pencereleme kütüphanelerine doğrudan bağımlılık gelecekte motoru kilitleyebilir. Tüm dış kütüphaneler adapter katmanı arkasında izole edilmelidir.
