# ADR-0029: Mobil Platform (Android ve iOS) Fizibilite ve Strateji Kararı

## Durum
Kabul Edildi (Karar: Android: **DEFER**, iOS: **NO-GO** / AB DMA: **DEFER**)

## Tarih
2026-11-28

## Bağlam ve Kapsam
Tulpar Engine V3 yol haritasında masaüstü motoru (Windows, Linux, macOS) temel standart uyumluluğu, GPU kompozitörü, çoklu süreç mimarisi ve Web platform API'leri üzerinde olgunlaşmaktadır. Milestone M030 gereği, mobil platformlara (Android ve iOS) açılımın teknik fizibilitesi, mimari gereksinimleri, işletim sistemi kısıtlamaları ve yasal/mağaza politikaları detaylıca analiz edilmeli; masaüstü kod tabanına yarım veya sentetik mobil implementasyonlar eklenmeden açık ve gerekçeli bir stratejik karar verilmelidir.

---

## 1. Android Platformu Teknik Fizibilitesi

### 1.1 Mimari ve NDK Katmanı
* **Native Entegrasyon:** Tulpar'ın Rust kod tabanı, `cargo-ndk` ve Android NDK (`aarch64-linux-android`, `x86_64-linux-android`) hedef mimarileri kullanılarak derlenebilir.
* **Yüzey ve Pencereleme:** Android `ANativeWindow` ve `SurfaceView` (veya `TextureView`) yaşam döngüsü masaüstü `winit` mekanizmasından tamamen farklıdır. Ekran kilitleme, uygulama arka plana geçişi (`onPause`, `onStop`, `onDestroy`) ve konfigürasyon değişiklikleri (ekran döndürme, katlanabilir ekran form faktörleri) yüzeyin aniden yok edilmesine (`surfaceDestroyed`) yol açar. Motorun GPU cihaz ve dokularını kaybetmeden bu geçişleri yönetmesi gerekir.
* **Girdi ve Metin (IME):** Dokunmatik girdi (Touch/Gesture/Pinch-to-zoom) ve karmaşık Android Input Method Editor (IME - sanal klavye, otomatik tamamlama, metin seçim büyüteci) Java/Kotlin katmanı (`InputConnection`) ile Rust event loop arasında çift yönlü ve düşük gecikmeli IPC gerektirir.

### 1.2 Süreç Modeli ve Bellek (LMK)
* **Low Memory Killer (LMK):** Android, bellek daralması durumunda arka plandaki ve yüksek bellek tüketen süreçleri önceden haber vermeksizin `SIGKILL` ile sonlandırır. Masaüstündeki çoklu süreç modeli (site izolasyonu / OOPIF), mobil cihazların katı bellek sınırları (2 GB - 8 GB RAM) altında agresif sekme dondurma (tab freezing) ve süreç birleştirme politikalarına ihtiyaç duyar.
* **Pil ve Termal Yönetim:** Sürekli 60/120 Hz render döngüleri ve arka plan JS event loop işlemleri, mobil cihazın termal sınırlara ulaşmasına ve CPU/GPU throttling'e yol açar.

### 1.3 Donanım Hızlandırma ve Medya
* **Grafik:** Android Vulkan 1.1+ ve OpenGL ES 3.2 sürücü desteği mevcuttur ancak üretici sürücü parçalanması (Qualcomm Adreno, ARM Mali, PowerVR) masaüstü standartlarına kıyasla çok daha yüksektir.
* **Medya:** Donanım video kod çözme için NDK `AMediaCodec` C-API'sine entegrasyon gerekir.

### 1.4 Dağıtım ve Mağaza Kuralları
* Google Play Store, bağımsız web motoru geliştirmeye ve dağıtmaya izin vermektedir (Chromium, Gecko/Firefox, Servo vb.). 64-bit zorunluluğu ve API Target Level politikaları geçerlidir.

### 1.5 Karar: DEFER (Ertelendi)
* **Gerekçe:** Android desteği teknik olarak uygulanabilirdir; ancak masaüstü motor koduna karmaşık JNI/NDK yapıştırıcıları veya yarım yamalak simülasyonlar gömmek çekirdek motor kararlılığını bozar. Android entegrasyonu, masaüstü V3 kararlı sürüme (M034) ulaştıktan sonra ayrı bir proje/crate (`tulpar-android`) ve bağımsız bir mobil program olarak başlatılmalıdır.

---

## 2. iOS Platformu Teknik Fizibilitesi

### 2.1 Apple App Store Politikaları ve Yasal Çerçeve
* **Kural 2.5.6 (Küresel Kısıtlama):** Apple App Store İnceleme Kılavuzu Madde 2.5.6 şunu emreder:
  > *"Apps that browse the web must use the appropriate WebKit framework and WebKit Javascript."*
  Küresel App Store'da WebKit dışındaki herhangi bir motorun (Chromium Blink, Gecko veya Tulpar) dağıtılması kesin olarak **yasaktır**.
* **Avrupa Birliği DMA (Dijital Piyasalar Yasası) İstisnası:** iOS 17.4 ile birlikte yalnızca AB üye ülkelerindeki kullanıcılara sunulmak üzere alternatif tarayıcı motoru hakkı (`Browser Engine Entitlement`) tanımlanmıştır. Ancak bu hak:
  1. AB'de tüzel kişilik sahibi olmayı,
  2. Apple ile özel ticari sözleşme imzalamayı,
  3. Zorunlu güvenlik ve gizlilik denetimlerinden geçmeyi şart koşar.

### 2.2 Donanım ve İşletim Sistemi Sınırlamaları
* **JIT Kısıtlaması (W^X):** iOS, genel uygulamalarda dinamik bellek üzerinde eşzamanlı yazma ve çalıştırma (`W^X` / JIT) yetkisini engeller. WebKit dışındaki motorlar standart App Store dağıtımında JIT kullanamaz (yalnızca interpreter modunda çalışabilir).
* **Bellek Kısıtlamaları (Jetsam):** iOS süreç bellek sınırları (uygulama başına ~1.5 GB - 2 GB) aşıldığında Jetsam süreci anında öldürür.
* **Metal Grafik Hattı:** iOS yalnızca Apple Metal grafik API'sini destekler. Tulpar'ın `wgpu` Metal arka ucu teorik olarak çalışabilir ancak iOS CAMetalLayer yaşam döngüsü masaüstünden farklıdır.

### 2.3 Karar: NO-GO (Küresel) / DEFER (AB DMA)
* **Gerekçe:** Küresel App Store için üçüncü taraf web motoru dağıtımı hukuken imkansızdır (WebKit zorunludur). AB DMA kapsamındaki özel izin ise mevcut aşamada ticari ve tüzel gereksinimler nedeniyle Tulpar açık kaynak projesinin kapsamı dışındadır. Bu nedenle masaüstü kod tabanına iOS ile ilgili herhangi bir kod veya WebKit sarmalayıcısı eklenmeyecektir.

---

## 3. Mimari İzolasyon İlkesi

Masaüstü Tulpar Engine kod tabanı (`crates/*`) şu kurala mutlak olarak uymak zorundadır:
> **Kural:** Masaüstü motoru içerisine hiçbir `#ifdef` benzeri mobil sahte stub, boş `AndroidJni` modülü veya çalıştırılamayan iOS sınıfları gömülmeyecektir. Tüm platform genişlemeleri, o platformun gerçek donanım/test ortamı hazır olduğunda bağımsız modüller halinde inşa edilecektir.

---

## Özet Karar Tablosu

| Platform | Teknik Fizibilite | Mağaza / Hukuki Durum | Nihai Karar | Eylem Planı |
| :--- | :--- | :--- | :--- | :--- |
| **Android** | Mümkün (NDK + Vulkan + ANativeWindow) | İzin Veriliyor (Google Play) | **DEFER** | Masaüstü M034 kararlılığından sonra bağımsız mobil program olarak ele alınacak. |
| **iOS (Küresel)** | Teknik kısıtlı (JIT yok, Jetsam katı) | **YASAK** (App Store Kuralı 2.5.6) | **NO-GO** | Desteklenmeyecek; WebKit sarmalama yapılmayacak. |
| **iOS (AB DMA)** | Özel izinle mümkün | Ağır bürokratik ve tüzel yükümlülük | **DEFER** | Yalnızca gelecekte resmi AB tüzel kuruluşu sağlandığında değerlendirilecek. |
