# Tulpar Engine — Süreç ve İzolasyon Modeli (Process Model)

## 1. Giriş ve Hedef Model
Tulpar Engine, web içeriklerinin güvenli ve güvenilir bir şekilde çalıştırılması için çok süreçli (multiprocess) mimariyi hedeflemektedir. İlk geliştirme prototiplerinde (M000–M007) geliştirme hızını artırmak amacıyla tek süreç (single-process) kütüphane testleri uygulanabilmekle birlikte, mimari tasarım ilk günden çok süreçli sınırlara göre inşa edilir (M010).

## 2. Süreç Türleri ve Sorumlulukları

```mermaid
graph TD
    UI[Browser / UI Process - Trusted] -->|IPC / Cap| Net[Network Process - Semi-Trusted]
    UI -->|IPC / Cap| GPU[GPU / Compositor Process - Sandbox]
    UI -->|IPC / Site Isolation| RendA[Renderer Process Site A - Strict Sandbox]
    UI -->|IPC / Site Isolation| RendB[Renderer Process Site B - Strict Sandbox]
    UI -->|IPC / Storage Access| Storage[Storage Process - SQLite / Partitioned]
```

### 1. Browser Process (Yetkili Koordinatör - Trusted)
- İşletim sistemi pencerelerini (`winit`), kullanıcı arayüzünü ve sekme yönetimini yönetir.
- Diğer tüm süreçleri (renderer, network, GPU) başlatır, izler ve gerektiğinde yeniden başlatır (crash recovery).
- Yetkisiz sistem çağrılarına izin vermeyen birincil otoritedir (capability broker).

### 2. Renderer Process (İçerik Yürütücü - Strict Sandbox)
- HTML ayrıştırma, DOM, CSS çözümleme, yerleşim (layout) ve JavaScript yürütme bu süreçte gerçekleşir.
- Her farklı site/origin için ayrı bir renderer süreci atanır (Site Isolation).
- Doğrudan dosya sistemine, mikrofona, kameraya veya keyfi ağ soketlerine erişimi işletim sistemi sandbox'ı tarafından kısıtlanır.

### 3. GPU Process (Grafik Hızlandırıcı - Sandbox)
- `wgpu` grafik komutlarını alır ve ekran kartı donanımıyla etkileşime girer.
- Sürücü çökmeleri (GPU driver crash/hang) durumunda tüm tarayıcının çökmesini engeller; kurtarma stratejisi uygular.

### 4. Network Process (Ağ Yığını - Semi-Trusted)
- HTTP/1.1, HTTP/2, HTTP/3, TLS handshake ve DNS sorgularını yönetir.
- Ağ soketlerini açma yetkisine sahiptir; renderer süreçleri doğrudan ağ soketi açamaz, Fetch istekleri IPC üzerinden doğrulanarak buraya aktarılır.

### 5. Storage Process (Kalıcı Depolama - Partitioned)
- SQLite veritabanı dosyalarına erişir.
- Çerezler (cookies), Web Storage ve önbellek sorgularını origin/site izolasyon kurallarına göre filtreler.

## 3. IPC ve Güvenlik Sınırları
- IPC mesajlaşması strongly-typed, şema doğrulamalı ve sürüm etiketli olacaktır.
- Renderer süreci ele geçirilse (compromised renderer) dahi, IPC mesajı browser process tarafından sıkı yetki ve origin kontrolünden geçirilir (Capability-based access).
- Paylaşılan bellek (Shared Memory / shmem), GPU yüzeyleri ve raster arabelleği aktarımlarında kopyalama maliyetini önlemek için güvenli tampon sahipliği (buffer ownership) ile kullanılır.
