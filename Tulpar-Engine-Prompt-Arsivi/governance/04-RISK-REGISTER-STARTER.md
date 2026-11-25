# Risk Register — Başlangıç Şablonu

| ID | Risk | Etki | Önlem | Kapanış kanıtı |
|---|---|---|---|---|
| R-001 | Standart kapsamının belirsizliği | Yanlış uyumluluk iddiası | Capability matrix + WPT baseline | Sürüm/commit bazlı rapor |
| R-002 | Bağımlılık/lisans uyumsuzluğu | Dağıtım engeli | cargo-deny + lisans incelemesi | CI çıktısı + notices |
| R-003 | JS runtime ile browser API'lerinin karıştırılması | Yanlış web desteği algısı | Runtime adapter + ayrı API matrix | Test262 ve WPT ayrı rapor |
| R-004 | Tek process prototipinin güvenli sanılması | Güvenlik sınırı eksikliği | Multiprocess roadmap ve açık beyan | M010 testleri |
| R-005 | Public Suffix List eksikliği | Site/cookie/storage isolation hatası | PSL public+private list desteği | co.uk, com.tr, github.io, IDN testleri |
| R-006 | Parser kaynak tüketimi | DoS/crash | Fuzzing, limitler, cancellation | Fuzz corpus ve resource tests |
| R-007 | Platformlar arası farklılık | Build/runtime hatası | OS CI matrix | Windows/Linux/macOS kanıtı |
| R-008 | Bağımsız review eksikliği | Kusurların kaçması | Ayrı reviewer agent/session | Review raporu |
