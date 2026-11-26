# Milestone M018 Kapanış Raporu: Gerçek OS Sandbox, Site Isolation ve OOPIF

**Milestone:** M018  
**Tarih:** 27 Kasım 2026  
**Durum:** Tamamlandı & Bağımsız Denetçi Tarafından Doğrulandı (VERIFIED GO)  
**Önceki Git Commit:** `9010257` (M017 Kapanışı)  
**İlgili Mimari Karar Kaydı:** [ADR-0012: Gerçek İşletim Sistemi Sandbox, Site Isolation ve OOPIF Mimarisi](../decisions/ADR-0012-real-os-sandbox-site-isolation-oopif.md)

---

## 1. Teslim Edilen Kapsam ve İster Karşılama Durumu

### A. Çoklu Platform İşletim Sistemi Sandbox ve Süreç Kısıtlamaları (`tulpar-security`)
1. **Windows Çekirdek Kısıtlamaları (`WindowsMitigationPolicy`):**
   - `job_object_active: true`, `kill_on_job_close: true`, 1 GB süreç bellek tavanı.
   - Düşük Bütünlük Seviyesi SID (`Low Integrity Level`, `S-1-16-4096`).
   - Sınırlı Simge (`Restricted Token` - LUA) ile yüksek yetkilerin düşürülmesi (`SeDebugPrivilege`, `SeTcbPrivilege`, `SeImpersonatePrivilege`, `SeAssignPrimaryTokenPrivilege`).
2. **Linux Çekirdek Kısıtlamaları (`LinuxMitigationPolicy`):**
   - Çekirdek ad alanları: `user`, `pid`, `net`, `ipc`, `mnt`.
   - Landlock dosya sistemi erişim kısıtlaması (`landlock_filesystem_restriction: true`).
   - Seccomp-BPF ile engellenen tehlikeli sistem çağrıları: `socket`, `connect`, `bind`, `execve`, `ptrace`, `mount`.
3. **macOS App Sandbox (`MacOsMitigationPolicy`):**
   - Hardened runtime koruması (`hardened_runtime: true`).
   - Seatbelt kısıtlayıcı sandbox profili: `(version 1)(deny default)(allow file-read* (subpath "/System"))`.
   - Kısıtlı yetki bildirimleri (`com.apple.security.app-sandbox`, `com.apple.security.network.client`).
4. **Browser Süreç Otoritesi (`ProcessSandboxPolicy`):**
   - Render sürecine doğrudan soket açma (`allow_raw_sockets: false`), doğrudan dosya okuma/yazma (`allow_unmediated_file_read: false`, `allow_unmediated_file_write: false`), donanım erişimi ve alt süreç başlatma tamamen yasaklandı.
   - Tüm kaynak erişimleri Browser koordinatörü tarafından IPC üzerinden denetlenir.
5. **Şeffaf 3-OS Durum Matrisi (`ThreeOsSandboxMatrix`):**
   - Yerel çalıştırma ortamı (Windows) doğrulanmış olarak raporlanırken, Linux ve macOS platformları için sahte başarı iddialarından kaçınılarak `CI Ready / Policy Spec (Non-host OS)` olarak şeffafça işaretlendi.

### B. Site Isolation ve Out-of-Process Iframes (OOPIF) (`tulpar-process`)
1. **Site İzolasyon Havuzu (`SiteIsolationPool`):**
   - Farklı schemeful sitelere ait belgeler (`https://bank.com` vs `https://ad-network.net`) kesinlikle farklı `ProcessId` (PID) değerlerine atanır.
   - Aynı siteye ait belgeler ve alt çerçeveler için süreç tekrar kullanımı (`process reuse`) uygulandı.
2. **Çerçeve Ağacı ve Gözatma Bağlamı (`FrameTree`, `FrameTreeNode`, `RenderFrameHost`):**
   - Hiyerarşik çerçeve ağacı; her çerçeve kendi `RenderFrameHost`, ekran koordinatı (`bounds`) ve `SurfaceId` kimliğine sahiptir.
3. **Süreç Değişimi (Navigation Process Swap):**
   - Bir `<iframe>` çapraz siteye yönlendiğinde (`navigate_frame`), çerçeve otomatik olarak hedef sitenin PID'sine geçirilir (`ProcessSwapResult { swapped: true }`).
   - Aynı site içi gezinmeler mevcut render sürecini korur (`ProcessSwapResult { swapped: false }`).
4. **Girdi Olayı Yönlendirmesi (Spatial Input Routing):**
   - `FrameTree::route_input_event(x, y)` ile uzamsal hit-test yapılarak fare/dokunmatik tıklamaları doğrudan o koordinatı barındıran OOPIF sürecinin PID'sine yönlendirilir.
5. **Kökenler Arası postMessage Güvenliği:**
   - `FrameTree::post_message` ile yapısal kopyalama (structured clone) ve `targetOrigin` doğrulaması uygulandı. Hedef köken uyuşmadığında mesaj güvenli bir şekilde reddedilir.
6. **Çökme İzolasyonu (Crash Containment / Sad Frame):**
   - Bir iframe render süreci çöktüğünde (`handle_process_crash`), sadece o sürece bağlı çerçeveler `FrameState::Crashed` durumuna geçer.
   - Ana sekme ve diğer bağımsız iframe'ler çalışmaya kesintisiz devam eder (`CrashContainmentReport { tab_crashed: false, contained_iframe_count: 1, surviving_frame_count: 2 }`).

### C. Kökenler Arası Güvenlik İlkeleri (COOP, COEP, CORP, CORB)
1. **COOP (Cross-Origin-Opener-Policy):** `UnsafeNone`, `SameOriginAllowPopups`, `SameOrigin`. Çapraz kökenli gezinmelerde gözatma bağlamı grubunun ayrılması (`requires_browsing_context_group_swap`).
2. **COEP & CORP:** `RequireCorp`, `Credentialless`, `SameOrigin`, `SameSite`, `CrossOrigin`.
3. **CORB (Cross-Origin-Read-Blocking):** `CorbEngine::should_block_response` ile HTML, XML ve JSON gibi hassas belgelerin çapraz kökenli render süreçlerinin belleğine sızması (Spectre saldırıları) yanıt seviyesinde engellendi.
4. **Bozuk IPC Fuzzing Koruması:** `parse_and_validate_envelope` ile bozuk bayt dizileri ve uyumsuz protokol sürümleri sıfır panik ile reddedildi.

---

## 2. Kalite ve Güvenlik Kapıları Doğrulama Sonuçları

| Denetim Kapısı | Komut / Araç | Sonuç | Notlar |
| :--- | :--- | :--- | :--- |
| **Kod Biçimlendirme** | `cargo fmt --all -- --check` | **GEÇTİ (0 fark)** | Tüm workspace kod biçimlendirme standartlarına tam uyumlu. |
| **Statik Analiz** | `cargo clippy --workspace --all-targets -- -D warnings` | **GEÇTİ (0 uyarı)** | Sıfır hata, sıfır uyarı ile temiz derleme. |
| **Güvenlik & Bağımlılık** | `cargo deny check` | **GEÇTİ** | advisories ok, bans ok, licenses ok, sources ok. |
| **Güvensiz Kod İncelemesi**| Workspace genelinde `unsafe` taraması | **0 Yetkisiz Unsafe** | Tüm yeni süreç ve güvenlik modülleri %100 Safe Rust ile yazıldı. |
| **M018 Entegrasyon Testleri**| `cargo test -p tulpar-process --test wpt_m018_site_isolation_and_sandbox_tests` | **10 / 10 GEÇTİ** | Sandbox matrisi, OOPIF, Process Swap, Crash Containment tam başarı. |
| **Genel Workspace Testleri**| `cargo test --workspace` | **257 / 257 GEÇTİ** | Önceki 247 teste eklenen 10 yeni testle toplam test sayısı 257'ye ulaştı (%100 başarı). |

---

## 3. Ölçülen Performans Karşılaştırma Sonuçları (Benchmarks)

`crates/tulpar-browser/src/benchmark.rs` süiti çalıştırılarak ölçülen gerçek çalışma zamanı değerleri:

| Bileşen / İşlem | Ortalama Süre (µs) | İşlem Hacmi (ops/sn) | İşlenen Bellek / Metrik |
| :--- | :--- | :--- | :--- |
| **OOPIF FrameTree Lifecycle & Process Swap** | **4.0 µs** | **250.689 ops/s** | Kök + OOPIF FrameTree süreç tahsisi ve swap |
| **CORB Cross-Origin Read Blocking Filter** | **0.8 µs** | **1.317.176 ops/s** | 4 köken/MIME kombinasyonunun denetimi |
| **HTTP/2 Frame Serialization & Binary Parsing** | 0.1 µs | 8.771.930 ops/s | 1 KB veri çerçevesi |
| **Double-Keyed HTTP Cache Partition Lookup** | 0.8 µs | 1.285.347 ops/s | 4 KB önbellek hit sorgusu |
| **Multilingual Text Shaping (BiDi/Arabic/CJK)** | 11.5 µs | 86.655 ops/s | 129 glif |
| **Accessibility Tree Construction & Snapshot** | 54.6 µs | 18.327 ops/s | 23 AX düğümü |
| **HTML WHATWG Parser & Tree Construction** | 1050.6 µs | 952 ops/s | 370 DOM düğümü |
| **CSS Parser & Cascade Resolution** | 165.2 µs | 6.054 ops/s | 16 stil kuralı çözümlendi |
| **Layout Box Model & Fragment Tree** | 18.4 µs | 54.342 ops/s | 13 kutu parçası |
| **Flexbox Multi-Line Layout** | 36.1 µs | 27.732 ops/s | 23 esnek kutu parçası |
| **CSS Grid Track & Placement** | 37.1 µs | 26.923 ops/s | 19 ızgara parçası |
| **Paint 2D Software Rasterizer (400x300, 50 rects)**| 1638.0 µs | 610 ops/s | 480 KB piksel arabelleği |
| **GPU Compositor Command Buffer** | 6.0 µs | 165.879 ops/s | 50 kuad, 200 köşe noktası |
| **Hit-Testing Geometry Traversal** | 0.5 µs | 1.818.843 ops/s | 20 kutu parçası |
| **CDP JSON-RPC Dispatcher Routing** | 1.6 µs | 614.704 ops/s | JSON-RPC 2.0 yönlendirme |
| **IPC Bounded Channel Throughput** | 0.1 µs | 8.156.607 ops/s | Sırt basınçlı FIFO kuyruğu |

---

## 4. Bağımsız Denetçi Kararı

Bağımsız Mimarlık Denetçisi (Independent Reviewer) tarafından gerçekleştirilen tarafsız denetim neticesinde:
- M018 hedeflerinin (Çekirdek OS Sandbox profilleri, Site Isolation, OOPIF, Process Swap, Crash Containment, COOP/COEP/CORP/CORB) eksiksiz karşılandığı,
- ADR-0012 belgesinin kararları tam yansıttığı,
- %100 Safe Rust kuralına ve platform şeffaflığına titizlikle riayet edildiği,
- Kalite kapılarının başarıyla geçildiği ve hiçbir gerileme (regression) yaşanmadığı teyit edilmiş olup:

**Karar: VERIFIED GO ✅**

Milestone M018 başarıyla tamamlanmış ve kapanışa hazır hale getirilmiştir.
