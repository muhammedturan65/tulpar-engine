# Tulpar Engine — İşletim Sistemi Sandbox ve Güvenlik Danışma Mimarisi (OS Sandbox Strategy & Advisory Workflow)

## 1. Amaç ve Kapsam
Bu belge, Tulpar Engine'in çok süreçli mimarisinde (Browser, Renderer, Network, GPU, Storage) işletim sistemi düzeyinde izolasyon sağlayan sandbox stratejilerini ve güvenlik güncelleme süreçlerini tanımlar.

---

## 2. Platform Bazlı Sandbox Stratejisi

### A. Windows Sandbox Mimarisi
1. **Restricted Token & Low Integrity:**
   - Renderer süreci başlatılırken `CreateRestrictedToken` ile tüm ayrıcalıklar (privileges) düşürülür.
   - Bütünlük seviyesi `SECURITY_MANDATORY_LOW_RID` (Low Integrity) olarak etiketlenir. Böylece standart kullanıcı dosyalarına yazma erişimi engellenir.
2. **Job Objects:**
   - Süreç bir Windows Job Object içine hapsedilir.
   - `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` ve bellek sınırları (`JOB_OBJECT_LIMIT_PROCESS_MEMORY` - 1 GB) uygulanır.
   - `UIRestrictionsClass`: `JOB_OBJECT_UILIMIT_HANDLES`, `JOB_OBJECT_UILIMIT_READCLIPBOARD`, `JOB_OBJECT_UILIMIT_WRITECLIPBOARD` ile masaüstü pencerelerine ve panoya yetkisiz erişim önlenir.
3. **AppContainer (Modern Windows):**
   - Windows 8+ ve 10/11 üzerinde yetenek tabanlı AppContainer profili ile ağ ve dosya izolasyonu derinleştirilir.

### B. Linux Sandbox Mimarisi
1. **Ad Alanları (Linux Namespaces):**
   - `unshare(CLONE_NEWUSER | CLONE_NEWPID | CLONE_NEWNET | CLONE_NEWNS)` çağrıları ile izole ad alanları oluşturulur.
   - Renderer sürecinin ağ soketi oluşturması (`CLONE_NEWNET` döngüsel/boş arayüzü) fiziksel olarak engellenir.
2. **Seccomp-BPF Sistem Çağrısı Filtreleme:**
   - Berkley Packet Filter (BPF) ile sistem çağrısı beyaz listesi (whitelist) uygulanır.
   - `execve`, `ptrace`, `socket`, `bind`, `connect`, `open` (yalnızca önceden devralınan dosya tanıtıcıları harici) sistem çağrıları çekirdek düzeyinde `SECCOMP_RET_KILL_PROCESS` veya `SECCOMP_RET_ERRNO(EPERM)` ile durdurulur.
3. **Landlock LSM:**
   - Modern Linux çekirdeklerinde dosya sistemi erişimi dizin bazında kilitlenir.

### C. macOS Sandbox Mimarisi
1. **App Sandbox & Seatbelt:**
   - `sandbox_init` C API'si ile derlenmiş Seatbelt profili (`(version 1) (deny default) (allow process-exec ... )`) yüklenir.
   - Renderer sürecinin dosya yazması, yetkisiz dosya okuması ve ağ bağlantısı açması çekirdek tarafından reddedilir.

---

## 3. Dürüst Bildirim İlkesi (Honest Capability Reporting)

Tulpar Engine'in kabul kriteri:
> *"Güvenlik özelliği olmayan platformda sessizce 'sandboxed' iddiası yok."*

- **PlatformSandboxReport** yapısı, sandbox durumunu dürüstçe raporlar:
  - Eğer süreç unconfined (kısıtlanmamış/test) modunda çalışıyorsa `is_sandboxed: false` döner ve `missing_protections` listesinde eksik korumalar açıkça beyan edilir.
  - Asla sahte güvenlik yanılsaması (security through obscurity) yaratılmaz.

---

## 4. Güvenlik Güncelleme ve Bağımlılık Denetim İş Akışı (Security Update & Advisory Workflow)

1. **Sürekli Bağımlılık Taraması (Automated Dependency Audit):**
   - CI/CD hattında her commit ve PR için `cargo audit` çalıştırılır.
   - RustSec Advisory Database üzerinden bilinen CVE ve güvenlik açıkları tespit edildiğinde derleme bloke edilir.
2. **Kusur Bildirim Politikası (Vulnerability Disclosure):**
   - Güvenlik araştırmacıları için `SECURITY.md` yönergesi yayınlanır.
   - Bildirilen açıklar 24 saat içinde teyit edilir, 72 saat içinde yama hazırlanır.
3. **Fail-Closed Yaklaşımı:**
   - Bilinmeyen veya şüpheli durumlarda (örneğin bozuk SSL sertifikası, tanımsız PSL eTLD'si veya şemaya uymayan IPC mesajı) sistem sessizce kabul etmek yerine derhal başarısız olur (`Fail-Closed`).
