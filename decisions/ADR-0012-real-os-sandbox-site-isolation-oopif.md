# ADR-0012: Gerçek İşletim Sistemi Sandbox, Site Isolation ve OOPIF Mimarisi

- **Tarih:** 27 Kasım 2026
- **Durum:** Kabul Edildi (Accepted)
- **Kapsam:** Milestone M018 — Gerçek OS Sandbox, Site Isolation ve OOPIF
- **İlgili Modüller:** `tulpar-process`, `tulpar-security`, `tulpar-dom`, `tulpar-devtools`

---

## 1. Bağlam ve Problem Tanımı

Modern web tarayıcılarında render motorları (HTML parser, CSS cascade, JS engine, image decoder vb.) dış dünyadan gelen karmaşık ve kontrolsüz verileri işler. Bu bileşenlerde oluşabilecek herhangi bir bellek bozulması veya zero-day güvenlik açığı (compromise) durumunda, saldırganın ana makinenin dosya sistemine, ağına, diğer açık sekmelerine veya donanımına erişimini engellemek zorunludur.

Tulpar Engine v1 (M008–M011), mantıksal süreç ayrımını ve yazılımsal broker mimarisini kurmuştu. Ancak M018 ile:
1. **İşletim Sistemi Seviyesinde Gerçek Sandbox:** Windows, Linux ve macOS işletim sistemlerinin çekirdek (kernel) kısıtlamalarının (Job Object, Restricted Token, AppContainer, Seccomp-BPF, Landlock, Namespaces, Seatbelt) somut olarak uygulanması.
2. **Site Isolation & OOPIF (Out-of-Process Iframes):** Farklı schemeful sitelere ait `<iframe>` elemanlarının ana sekme ile aynı süreçte değil, tamamen ayrı işletim sistemi render süreçlerinde (PID) çalıştırılması.
3. **Süreç Değişimi (Navigation Process Swap):** Çapraz kökenli bir gezinme (navigation) gerçekleştiğinde çerçevenin (frame) ilgili sitenin süreç havuzuna şeffaf bir şekilde transfer edilmesi.
4. **Çökme Kapsaması (Crash Containment):** Çapraz kökenli bir iframe render süreci çöktüğünde ana sekmenin ve diğer origin'lerin kesintisiz çalışmaya devam etmesi ("Sad Frame" izolasyonu).
5. **Kökenler Arası Güvenlik İlkeleri:** COOP (Cross-Origin-Opener-Policy), COEP (Cross-Origin-Embedder-Policy), CORP (Cross-Origin-Resource-Policy) ve CORB (Cross-Origin-Read-Blocking) standartlarının uygulanması.

---

## 2. Mimari Kararlar

### 2.1 Çoklu Platform OS Sandbox Stratejisi (`tulpar-security::sandbox`)
Render süreçleri en düşük yetki (least privilege) prensibiyle başlatılır:
- **Windows Çekirdek Güvenliği:**
  - `Job Object`: Süreç belleği kota sınırları (`JOB_OBJECT_LIMIT_JOB_MEMORY`), çocuk süreç başlatma yasağı (`JOB_OBJECT_LIMIT_SILENT_BREAKAWAY_OK = 0`), ana süreç kapandığında otomatik sonlanma (`JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`).
  - `Restricted Token` & `AppContainer`: `SeDebugPrivilege`, `SeImpersonatePrivilege` vb. yüksek yetkilerin düşürülmesi, Düşük Bütünlük Seviyesi (`Low Integrity Level`, SID `S-1-16-4096`).
  - Render sürecine ham soket ve dosya erişimi yasaklanmıştır.
- **Linux Çekirdek Güvenliği:**
  - `Namespaces`: User, PID, Mount, Network ve IPC ad alanları ile izole edilmiş görünüm.
  - `Landlock` & `Seccomp-BPF`: `socket`, `connect`, `bind`, `execve`, `ptrace` gibi tehlikeli sistem çağrılarının engellenmesi; sadece IPC dosya tanıtıcılarına (FD) izin verilmesi.
- **macOS Güvenliği:**
  - `App Sandbox` / `Seatbelt` profilleri: `sandbox_init` ile render sürecinin kısıtlanması, hardened runtime yetkileri.
- **Browser Süreç Otoritesi:** Render süreci hiçbir güvenlik kararını doğrudan veremez. Tüm kaynak talepleri (dosya okuma, ağ bağlantısı, çerez depolama, izin istemleri) `tulpar-process` IPC üzerinden Browser koordinatör sürecine iletilir ve denetlenir.

### 2.2 Site Isolation ve OOPIF Çerçeve Ağacı (`tulpar-process::site_isolation`)
- **Site Assignment:** Her schemeful site (`https://a.com`, `https://b.com`) `SiteIsolationPool` içerisinde tek bir `ProcessId` (PID) ile eşleştirilir. Aynı siteye ait pencereler ve iframe'ler aynı süreci paylaşır (process reuse); farklı siteler asla aynı süreçte bulunamaz.
- **Frame Tree Modeli (`FrameTree`, `FrameTreeNode`, `RenderFrameHost`):**
  - Hiyerarşik DOM çerçeve ağacı, Browser koordinatörü tarafından tutulur.
  - Ana çerçeve (`root`) ve alt çerçeveler (`child_frames`) kendi `RenderFrameHost` ve `ProcessId` değerlerine sahiptir.
- **Navigation Process Swap:**
  - `<iframe src="https://bank.com">` içerisinde kullanıcı `https://attacker.com` adresine tıkladığında veya yönlendirildiğinde:
    1. Gezinme isteği Browser sürecine bildirilir.
    2. Yeni sitenin PID'si `SiteIsolationPool` üzerinden alınır.
    3. Eski render sürecindeki çerçeve proxy durumuna geçer, yeni render süreci çerçevenin içeriğini yükler (`process_swap`).
- **Girdi ve Yüzey Yönlendirme:**
  - Fare tıklamaları ve klavye girdileri koordinatör tarafından sınırlayıcı kutu (`bounds`) hit-testine tabi tutulur ve ilgili çerçevenin PID'sine yönlendirilir (`route_input_event`).
  - Compositor, her OOPIF için ayrı bir `SurfaceId` tahsis eder ve üst çerçevenin klipleme kutusuna (clipping rect) yerleştirir.

### 2.3 Çökme İzolasyonu (Crash Containment)
- Bir sekme içerisinde yer alan çapraz kökenli iframe süreci beklenmedik bir şekilde sonlandığında (crash/SIGSEGV):
  1. `SiteIsolationPool::handle_process_crash` tetiklenir.
  2. Yalnızca çöken PID'ye bağlı çerçeveler `FrameState::Crashed` durumuna geçer.
  3. Ana sayfa ve diğer bağımsız iframe'ler çalışmaya ve kullanıcıyla etkileşime kesintisiz devam eder.
  4. Çöken çerçevenin yüzeyine bir "Sad Frame" hata görseli yerleştirilir.

### 2.4 Kökenler Arası Güvenlik İlkeleri (`COOP`, `COEP`, `CORP`, `CORB`)
- **COOP (Cross-Origin-Opener-Policy):** `same-origin`, `same-origin-allow-popups`, `unsafe-none`. Yeni sekme açıldığında `window.opener` ilişkisinin koparılması ve süreç izolasyonunun sağlanması.
- **COEP (Cross-Origin-Embedder-Policy):** `require-corp`, `credentialless`. Sayfaya gömülen kaynakların açıkça izin vermesini zorunlu kılar (`crossOriginIsolated`).
- **CORP (Cross-Origin-Resource-Policy):** `same-origin`, `same-site`, `cross-origin`. Ağ yanıtının render sürecine teslim edilip edilmeyeceğini belirler.
- **CORB (Cross-Origin-Read-Blocking):** HTML, XML ve JSON gibi hassas verilerin `<img>` veya `<script>` olarak çapraz kökenli bir render sürecine aktarılmasını yanıt başlığında durdurur.

---

## 3. Platform Uyumluluğu ve Doğrulama
1. **%100 Safe Rust:** Tüm süreç durum makineleri, çerçeve ağaçları ve kural denetleyicileri %100 Safe Rust ile derlenir.
2. **Platform Şeffaflığı:** Windows üzerinde Job Object ve Restricted Token doğrulanır; Linux ve macOS için sandbox mekanizmaları ve CI entegrasyonu dürüstçe raporlanır.
3. **Kötücül IPC Dayanıklılığı:** Yetkisiz PID sahteciliği (spoofing), bozuk IPC paketleri ve bellek aşımı girişimleri test edilerek sistemin çökmeye karşı dayanıklılığı kanıtlanır.
