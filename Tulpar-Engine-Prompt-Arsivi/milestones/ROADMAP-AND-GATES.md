# Tulpar Engine — M000–M013 Yol Haritası ve Geçiş Kapıları

| Milestone | Ana çıktı | Geçiş kapısı |
|---|---|---|
| M000 | Araştırma, mimari, ADR, risk, CI temeli | R-005 ve rapor kusurları kapalı, kararlar onaylı |
| M001 | HTML tokenizer/tree builder + DOM | WPT/fuzz + bağımsız review |
| M002 | CSS syntax, selector, cascade | Parser/cascade conformance |
| M003 | Layout/fragment tree | Layout WPT + golden/reference tests |
| M004 | Display list, paint, compositor | Gerçek render + visual tests |
| M005 | Boa adapter, event loop, bindings | Test262 ve JS/WPT kapsam raporu |
| M006 | Network, Fetch, navigation | TLS/CORS/Fetch/URL testleri |
| M007 | Cookies, SQLite storage, cache | Partition/migration/corruption testleri |
| M008 | Security, sandbox, permissions | Independent security review |
| M009 | Images, Canvas, media, graphics | Format/API matrix + fuzz |
| M010 | Multiprocess, IPC, site isolation | Process/IPC/security integration tests |
| M011 | CDP subset, DevTools | Protocol conformance subset |
| M012 | WPT genişletme, compatibility, perf | Ölçümlü regresyon/iyileştirme |
| M013 | Production readiness | Final go/no-go + OS artifacts |

## Genel kural
Milestone'lar bağımlılıklarına göre yürütülür. Bir aşama BLOCKED ise sonraki aşama başlamaz.
Güvenlik veya mimari gerekçe ile sıra değişikliği gerekiyorsa ADR ve açık onay gerekir.
