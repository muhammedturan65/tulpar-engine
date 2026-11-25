# Tulpar Engine — M000–M013 Yol Haritası ve Kalite Kapıları

Bu yol haritası, Tulpar Engine projesinin geliştirme aşamalarını, kilometre taşlarını (milestones) ve aşama geçiş koşullarını (Definition of Done) içerir.

## Kilometre Taşları ve Geçiş Kapıları

| Kod | Başlık | Ana Hedef | Geçiş Kapısı (Quality Gate) |
|---|---|---|---|
| **M000** | Araştırma, Mimari ve Proje Temeli | Mimari tasarım, ADR'ler, threat model, R-005 çözümü | R-005 ve dokümantasyon tam, kararlar onaylı |
| **M001** | HTML Tokenizer, Tree Construction & DOM | WHATWG HTML parsing state machine ve DOM arena | WPT html/syntax + DOM tests + bağımsız review |
| **M002** | CSS Syntax, Parser & Cascade/Style | CSS3 syntax, selector matching, specificity | WPT css/syntax + cascade conformance |
| **M003** | Layout ve Fragment Tree | Block/Inline formatting context, box model | Layout WPT + golden/reference tests |
| **M004** | Display List, Paint & 2D Compositing | Display list generation, wgpu rasterization | Gerçek render çıktısı + görsel testler |
| **M005** | JavaScript Adapter, Event Loop & Bindings | Boa runtime adapter, task queues, WebIDL | Test262 ve JS/WPT kapsam raporu |
| **M006** | Networking, URL, Fetch & Navigation | Hyper/rustls/quinn, TLS, CORS, Navigation | TLS/CORS/Fetch/URL deterministik testleri |
| **M007** | Cookies, Cache & Persistent Storage | SQLite origin/site partitioned storage | Partition/migration/corruption testleri |
| **M008** | Security, Sandboxing & Permission Model | OS sandbox, capability-based IPC, permissions | Bağımsız güvenlik denetimi |
| **M009** | Graphics, Images, Canvas & Media | Image decode, Canvas 2D, media demux | Format/API matrisi + fuzzing |
| **M010** | Multiprocess Architecture & IPC | Browser/Renderer/GPU/Network süreç ayrımı | Process/IPC güvenlik entegrasyon testleri |
| **M011** | Developer Tools & CDP Subset | Chrome DevTools Protocol uyumlu debug yüzeyi | Protocol conformance alt kümesi |
| **M012** | Web Compatibility, WPT & Performance | WPT genişletme, flamegraph optimizasyonu | Ölçümlü regresyon/iyileştirme raporu |
| **M013** | Production Readiness | Dağıtılabilir kararlı paketler ve belgeler | Final go/no-go + OS artifact'leri |

## Temel Kural
Milestone sırası değiştirilemez. Bir aşama **BLOCKED** ise sonraki aşama başlatılamaz. Tamamlanmamış hiçbir özellik tamamlandı olarak gösterilemez.
