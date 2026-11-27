# Tulpar Engine Tam Paket Denetimi — Yönetici Raporu

## 1. İncelenen materyal

Yüklenen ZIP'te 111 dosya bulundu:
- M000–M024 için 22 kapanış raporu dosyası (M010–M012 kapanış raporları pakette yok)
- v1 M000–M013 prompt arşivi
- v2 M014–M024 prompt arşivi
- v2.1 gerçekleştirme/wiring master promptu
- V3 M025–M032 için sekiz kısa milestone promptu
- M000–M024 denetim/eksik listesi ve V3 yol haritası

Paket, Rust kaynak kodunu, gerçek test loglarını, CI artefact'larını, WPT/Test262 corpus sonuçlarını veya kurulum binary'lerini içermiyor. Dolayısıyla bu inceleme rapor ve promptların iç tutarlılığı, kapsamı ve teknik kabul kriterleri hakkındadır. Raporlarda yazan `VERIFIED GO` ibaresi bu incelemede bağımsız olarak doğrulanmış sayılmaz.

## 2. En önemli bulgu: V2 raporları ile gerçeklik denetimi birbiriyle çelişiyor

`TULPAR-M000-M024-DENETIM-VE-EKSIKLER.md` dosyası v2 sonunda şu kritik ayrımı kendisi kabul ediyor: birçok alt sistem gerçek OS/GPU/network/crate bağlantısı yerine Safe Rust veri modeli, soyutlama veya simülasyon seviyesinde kalmış.

Örnekler:
- **M014:** `HeadlessPlatformWindow`, `GpuCommandBuffer` ve WGSL string üretimi mevcut; gerçek `winit` penceresi ile `wgpu::Device/Surface` üzerinde canlı HTML frame sunumu yok. M014 raporu da driver crash'in simüle edildiğini söylüyor.
- **M015:** Flex/Grid ve birkaç özel test raporlanmış; gerçek WPT Flexbox/Grid suite kanıtı yok. Transforms, filters, animations, container queries, writing modes ve fragmentation kapsamı eksik.
- **M016:** Bidi segmentasyonu ve elle yazılmış Arabic shaping mantığı gerçek font shaping motoru değildir. WOFF2 magic-byte sniff etmek WOFF2 decode etmek değildir. Gerçek font rasterizasyonu ve tam PNG/JPEG/WebP/AVIF decode kanıtı yok.
- **M017:** H2 frame parser, Alt-Svc ve QUIC fallback state modeli gerçek HTTP/2/HTTP/3 soket bağlantısı kanıtı değildir. Denetim belgesi canlı hyper/quinn sunucu testlerinin gerektiğini ayrıca belirtiyor.
- **M018:** ProcessId/FrameTree ve OS policy struct'ları gerçek OS process sandbox kanıtı değildir. Windows restricted token/Job Object ve Linux seccomp/Landlock gibi OS enforcement testleri gerektiği yazılmış.
- **M019:** Yaklaşık 25 opcode'luk Wasm MVP tam Wasm uyumluluğu değildir. IndexedDB ve Service Workers yok; resmi Test262 SHA'lı sonuç yok.
- **M020:** Demux iskeleti codec decoder değildir. Harici C compiler ile `tulpar.h` kullanan çalışan host binary kanıtı yok.
- **M021–M024:** WPT/Test262 runner, triage dashboard ve standards matrix nesnelerinin bulunması gerçek resmi corpus'un çalıştırıldığını göstermez. 317 Rust testi, WPT veya Test262 skoru değildir.

## 3. Raporlarda özellikle dikkat edilmesi gereken teknik riskler

### 3.1 M013 ile M014+ arasında destek seviyesi sıçraması
M013 raporu GPU, HTTP/2-3, Flexbox/Grid ve native OS sandbox'ı deferred/unsupported olarak açıkça listeliyor. Sonraki M014–M024 raporları bu alanlarda çok geniş tamamlanma iddiaları sunuyor; fakat aynı paketteki M000–M024 denetim belgesi gerçek pencere/GPU, network socket, OS sandbox ve resmi conformance testlerinin hâlâ eksik olduğunu belirtiyor. Bu nedenle M014–M024 `VERIFIED GO` kararları kaynak kod ve ham artefact görülmeden kabul edilmemeli.

### 3.2 M023 fingerprinting savunması
Rapor deterministic canvas noise, WebGL renderer spoofing ve `performance.now()` 100µs kuantalamasını savunma olarak anlatıyor. Bunlar tek başına güçlü anti-fingerprinting çözümü değildir:
- Deterministik gürültü tekrar sorgularla ortalanabilir; randomization'ın site başına/oturum başına tutarlılığı ve API semantiği değerlendirilmelidir.
- WebGL renderer spoofing gerçek capability ile çelişirse feature detection ve site uyumluluğunu bozabilir.
- Zamanlayıcı kuantalaması Spectre veya tüm yan kanal risklerini “etkisiz” kılmaz.
Bunlar ayrı threat model, privacy review ve WPT/interop testleri gerektirir.

### 3.3 M017 DoH fallback
M017 raporu DoH Strict modda captive portal durumunda şifresiz DNS'e geçici bypass yapıldığını söylüyor. Strict modun kullanıcı/kurum politikasını sessizce düşürmesi güvenlik ve gizlilik kararıdır; varsayılan kabul edilmemeli. Açık kullanıcı/enterprise policy, görünür durum, fallback gerekçesi ve leak testleri gerekir.

### 3.4 M024 performans ve güvenilirlik
Percentile hesaplayıcı, OOM manager veya watchdog veri modeli yazmak gerçek işletim sistemi ölçümü/koruması değildir. 50 örnekli sentetik benchmark, gerçek site performansını kanıtlamaz. Tab discard, process priority ve memory pressure OS üzerinde doğrulanmalıdır. SBOM generator'ın kendisini yazmak da gerçek release artifact'ının SBOM'u üretildiğini ve doğrulandığını kanıtlamaz.

## 4. V3 taslaklarının değerlendirmesi

Mevcut M025–M032 promptları iyi konu başlıkları seçiyor ancak Chromium ölçeği için fazla kısa ve kapsamları fazla geniş. Özellikle:
- **M025:** WebGPU + WebGL2 + gelişmiş CSS efektleri tek aşamada. WebGPU/WebGL2 iki ayrı, büyük API ailesi; GPU process izolasyonu, shader validation, resource quotas, context loss ve conformance yok.
- **M026:** Paralel CSS/layout, Subgrid, container queries, fragmentation aynı anda isteniyor. Layout algoritmaları tam ve deterministik değilken paralelleştirme correctness riskini büyütür.
- **M027:** JIT, IndexedDB, Service Worker, Cache API, WebCrypto ve Workers tek milestone'a yığılmış. Bunların her biri ayrı standard, storage, security ve lifecycle kapsamı gerektirir. JIT kararı önce profiler ve runtime parity ile verilmelidir.
- **M028:** MSE, WebRTC, hardware AV1/VP9 ve EME aynı pakette. Codec ve EME/CDM lisansları, OS medya API'leri, permission, privacy ve interop ayrı kapılar ister.
- **M029:** Top-100.000 site taraması robots.txt ile tek başına etik/izinli hâle gelmez. Veri kaynağı, kullanım şartları, rate limit, robots, consent, PII, login-wall ve anti-bot kuralları gerekir. Önce temsilî ve izinli Top-100/Top-1000 corpus.
- **M030:** MV3 ve Android/iOS SDK aynı aşamada. Mobil browser engine ayrı platform/lifecycle/input/compositor/security projesidir. Beş eklenti smoke testi MV3 uyumluluğu için yeterli değildir.
- **M031:** “7 gün sıfır crash” güvenlik kanıtı değildir. Fuzzing coverage, CPU-hours, corpus, sanitizer, unique crashes, dedup, triage SLA ve regression reproduction ölçülmeli. Bug bounty ancak yasal/operasyonel kapasite varsa açılmalı.
- **M032:** Release paketleri, imza, notarization ve community/funding birbirine karıştırılmış. Release engineering ayrı teknik kapı; topluluk ve fonlama ayrı program olmalı. Mobil release M030'un gerçek platform hazır olmasına bağlı.

## 5. Eklenmesi gereken ama V3'te görünmeyen alanlar

1. **WebGL2 ve WebGPU ayrı conformance programları:** API surface, WebIDL, security validation, limits, error scopes, device/context loss, extensions, canvas integration.
2. **Web platform çekirdeği:** Fetch/CORS/redirect/preflight, URL, Encoding, Events, Navigation, History, forms, CSP, Permissions, Storage, BroadcastChannel, MessageChannel, structured clone.
3. **DOM ve HTML uyumluluğu:** mutation semantics, custom elements, templates/slots, parser edge cases, focus, selection, editing, shadow DOM event retargeting.
4. **CSS rendering kapsamı:** transforms, filters, gradients, shadows, transitions, animations, scroll/overflow, sticky, containment, logical properties, fragmentation, print/PDF.
5. **Graphics correctness:** color management/HDR, image decode, SVG, canvas, WebGL/WebGPU resource lifetime, GPU process crash recovery.
6. **Accessibility:** platform API integration, keyboard, screen reader, focus order, text scaling, high contrast, reduced motion.
7. **Storage correctness:** IndexedDB transactions/versionchange/quota/eviction/crash recovery, Cache API, Storage Buckets, partitioning.
8. **Service Worker correctness:** install/activate/update, fetch interception, lifecycle termination/restart, clients, navigation preload, offline.
9. **Security:** site/origin isolation, PSL, COOP/COEP/CORP/CORS, CSP, Trusted Types, sandbox, permissions, downloads, extension boundaries.
10. **Mobile:** ayrı mobil platform milestone/roadmap; masaüstü ile aynı DoD'ye zorlanmamalı.
11. **WebDriver/BiDi:** otomasyon, browser interoperability ve gerçek test harness entegrasyonu.
12. **Internationalization:** ICU/CLDR, locale negotiation, date/number formatting, bidi, IME, font fallback, accessibility language metadata.
13. **Printing/PDF, clipboard, drag-drop, file picker, notifications, geolocation, camera/mic permissions.**
14. **Crash/diagnostics:** minidumps, symbolication, privacy-preserving opt-in, process-level crash recovery.

## 6. Sayısal hedeflerin düzeltilmesi

V3 yol haritasındaki “v2.1 sonrası %25–40” ve “Chromium %70–85+” tahminlerinin ölçüm yöntemi yok. Bu oranlar kaldırılmalı. Yerine:
- Sabit WPT commit + manifest + pass/fail/timeout/skip/disabled/harness-error sayıları
- Test262 ayrı raporu
- WebGPU/WebGL conformance ayrı raporu
- Speedometer/JetStream/MotionMark gibi benchmark'ların sabit sürüm ve ortam bilgileri
- Top-site test listesi, izin/etik uygunluk kaydı ve kırılma sınıflandırması
kullanılmalı.

## 7. Nihai tavsiye

**V3'e hemen başlamayın.** İlk olarak V2.1 promptunu gerçek kanıt kapısına dönüştürün. V2.1 tamamlanmadan WebGPU, JIT, WebRTC veya mobil SDK eklemek mevcut soyutlamaların üstüne yeni soyutlamalar yığar. V2.1'deki her hard gate bağımsız olarak PASS olmalı; PARTIAL/BLOCKED alanlar v3 kapsamına taşınmalı veya milestone önkoşulu olarak kalmalı.

Bu rapor, ZIP içindeki belgelerin incelenmesine dayanır; gerçek kaynak kodunu veya CI artefact'larını görmeden “Tulpar'ın mevcut gerçek seviyesi budur” diye kesin hüküm vermez.
