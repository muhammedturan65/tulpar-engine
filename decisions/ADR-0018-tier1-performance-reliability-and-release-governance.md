# ADR-0018: Tier-1 Performans Bütçeleri, Güvenilirlik Mimarisi, Ekosistem ve Release Governance

## Durum
**Kabul Edildi** (Milestone M024)

## Bağlam
Tulpar Engine v2 geliştirme döngüsünün nihai milestone'u (M024), motorun yalnızca işlevsel web standartlarını desteklemesini değil, aynı zamanda birinci sınıf (Tier-1) ticari ve açık kaynak tarayıcı motorları seviyesinde performans, güvenilirlik, sürüm mühendisliği ve topluluk yönetişimi standartlarına sahip olmasını gerektirmektedir.

M024 gereksinimleri şu temel zorlukları adresler:
1. **Deterministik Performans & Kaynak Yönetimi:**
   - Tekil ortalama süreler yanıltıcıdır; p50, p95, p99 ve varyans/standart sapma metriklerinin hesaplanması şarttır.
   - Düşük/orta/yüksek donanım profillerinde (Hardware Matrix) karşılaştırmalı testler.
   - Bellek baskısı altında arka plan sekmelerinin kaynak tüketimini kısmak (throttling), kaba bellek tüketimini önlemek için LRU ve medya durumuna göre sekme ıskartaya çıkarma (tab discarding).
   - Öncelik sıralı GPU ve render süreci zamanlaması (`Foreground`, `Background`, `Throttled`).

2. **Kritik Güvenilirlik ve Kilitlenme Direnci:**
   - Gizliliği koruyan, PII içermeyen kilitlenmesiz oturum oranı (crash-free session rate) hesaplayıcısı.
   - Yanıt vermeyen render süreçlerini (hung renderer) tespit eden ve kullanıcı arayüzünü kilitlemeden kurtaran kalp atışı (heartbeat) tabanlı bekçi (watchdog) mekanizması.
   - Bellek tükenmesi (OOM) öncesinde acil önbellek boşaltma ve aşamalı bellek baskısı yönetimi.
   - Uzun süreli kararlılık ve kaynak sızıntısı (leak) tespitini sağlayan soak test düzeneği.

3. **Açık Kaynak Ekosistemi & Dokümantasyon:**
   - `tulpar-embed` Rust SDK ve `tulpar.h` C-ABI için kamuya açık, eksiksiz API belgeleri.
   - Katkı rehberi (`CONTRIBUTING.md`), Davranış Kuralları (`CODE_OF_CONDUCT.md`), Güvenlik Bildirim Politikası (`SECURITY.md`).
   - Modül sahipliği ve kararlı/deneysel API yaşam döngüsü (`Stable`, `Experimental`, `Deprecated`).

4. **Sürüm Mühendisliği, Tedarik Zinciri & Güvenli Güncelleme:**
   - Standart JSON formatında Yazılım Malzeme Listesi (SBOM - Software Bill of Materials).
   - Tekrarlanabilir derleme ve kaynak provenansı (Reproducible Build Provenance).
   - Ed25519 dijital imzalı sürüm eserleri, anti-rollback güvenceli ve aşamalı dağıtımlı (`Canary`, `Beta`, `Stable`) güncelleme manifestoları.
   - Acil güvenlik yaması (emergency hotfix) iş akışı ve SLA güvencesi.

## Alınan Kararlar

### 1. Performans Bütçeleri ve Kaynak Yönetimi Mimarisi (`performance`)
- **İstatistiksel Metrikler:** Yalnızca ortalama değil; p50, p95, p99, medyan ve standart sapma hesaplayan `PerformanceBudgetEvaluator` modülü geliştirilir. Her benchmark için regresyon eşik bütçesi (%5 tolerans) tanımlanır.
- **Akıllı Sekme Iskartaya Çıkarıcı (`TabDiscarder`):** Bellek baskısı seviyesi `CriticalPressure` eşiğine ulaştığında, ses çalmayan ve son erişilme zamanı en eski olan (LRU) arka plan sekmeleri ıskartaya çıkarılır (`Discarded`). Kullanıcı sekmeye geri döndüğünde sekme durumu `SessionRecoveryManager` üzerinden saydam olarak geri yüklenir.
- **Süreç Öncelik Yönetimi (`ProcessPriorityScheduler`):** Ön plandaki sekmenin render sürecine `Foreground` önceliği verilerek CPU/GPU kaynakları tahsis edilir; arka plandaki süreçler `Background` veya `Throttled` durumuna düşürülerek zamanlayıcılar saniyede 1 çağrıya sınırlandırılır.

### 2. Güvenilirlik, Bekçi ve OOM Savunma Mimarisi (`reliability`)
- **Hung Renderer Bekçisi (`HungRendererWatchdog`):** Render süreçleri koordinatöre periyodik (ör. 5 saniyede bir) kalp atışı (`Heartbeat`) gönderir. 15 saniye boyunca yanıt alınamayan süreç `Hung` olarak işaretlenir ve kullanıcıya bekleme ya da sonlandırma seçeneği sunularak arayüz donması önlenir.
- **Aşamalı OOM Koruması (`OomPreventionManager`):** Sistem bellek kullanımı izlenir:
  - `Normal`: Standart önbellekleme ve yürütme.
  - `ModeratePressure`: HTTP ve resim önbelleklerinin %50'si boşaltılır.
  - `CriticalPressure`: Tüm disk dışı geçici önbellekler boşaltılır, arka plan sekmeleri ıskartaya çıkarılır.
  - `OomImminent`: En yüksek bellek tüketen izole render süreci kontrollü biçimde sonlandırılarak tarayıcı çekirdeğinin çökmesi önlenir.
- **Gizliliği Koruyan Kilitlenme Oranı Analitiği (`PrivacySafeCrashMetrics`):** Hiçbir kullanıcı kimliği, URL veya donanım seri numarası içermeksizin yalnızca oturum süresi ve kilitlenme bayrağı üzerinden kilitlenmesiz oturum oranı hesaplanır.

### 3. Ekosistem, Kamusal Belgeler ve API Yönetişimi (`governance`)
- **API Kararlılık Aşamaları:**
  - `Stable`: En az iki minör sürüm boyunca geriye dönük uyumluluk garantisi (kaldırma öncesi 6 ay uyarı).
  - `Experimental`: Ön eki `tulpar_exp_` olan ve bir sonraki sürümde değişebilecek API'lar.
  - `Deprecated`: Değiştiricisi belirtilmiş ve bir sonraki majör sürümde kaldırılacak API'lar.
- **Açık Kaynak Belgeleri:** Depo kök dizininde `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md`, `SECURITY.md` ve `docs/sdk/` altında kapsamlı dokümantasyon yayımlanır.

### 4. Sürüm Mühendisliği, SBOM ve Provenans Mimarisi (`governance::release`)
- **Standart SBOM Üreticisi (`SbomGenerator`):** Depodaki tüm Rust çalışma alanı bağımlılıklarını tarayarak lisanslar, sürümler ve kaynak depolarıyla birlikte SBOM JSON nesnesi üretir.
- **Provenans Doğrulayıcısı (`BuildProvenanceAttestation`):** Kaynak Git commit hash'i, derleyici sürümü, hedef üçlü (target triple) ve ikili eserlerin SHA-256 sağlama toplamlarını içeren kriptografik kanıt belgesi oluşturur.
- **Güvenli Güncelleme ve Dağıtım Halkaları (`ReleaseRingManager`):** Canary, Beta ve Stable kanalları yönetilir. Geriye dönük düşürme saldırılarını önlemek için `min_version_allowed` kuralı zorunlu tutulur.

## Sonuçlar ve Uyumluluk
- Tulpar Engine v2, kurumsal ölçekte bağımsız bir web tarayıcı motorunun gerektirdiği tüm sürüm güvenliği, ekosistem açıklığı, donanım uyumluluğu ve hata toleransı standartlarını tamamlar.
- Kod tabanında %100 Güvenli Rust (Safe Rust) ilkesi korunur.
