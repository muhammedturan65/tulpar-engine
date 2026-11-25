# Tulpar Engine — Uzman Subagent Sahiplik ve Denetim Matrisi

Bu matris, `Tulpar-Engine-Prompt-Arsivi/agents/` altında tanımlanan uzman alt ajanların görev alanlarını, dosya/crate sahipliklerini ve bağımsız denetçi eşleştirmelerini belirler.

## Sahiplik ve Reviewer Eşleştirmesi

| Agent ID & Rol | Sorumlu Olduğu Crate / Alan | Birincil Bağımsız Reviewer |
|---|---|---|
| **01-HTML-TOKENIZER** | `tulpar-html/src/tokenizer/` | 16-INDEPENDENT-REVIEWER, 02-HTML-TREE-BUILDER |
| **02-HTML-TREE-BUILDER** | `tulpar-html/src/tree_builder/` | 16-INDEPENDENT-REVIEWER, 03-DOM-ENGINEER |
| **03-DOM-ENGINEER** | `tulpar-dom/` | 16-INDEPENDENT-REVIEWER, 09-WEBIDL-DOM-BINDINGS |
| **04-CSS-PARSER** | `tulpar-css/src/parser/` | 16-INDEPENDENT-REVIEWER, 05-CSS-SELECTOR-CASCADE |
| **05-CSS-SELECTOR-CASCADE** | `tulpar-css/src/selector/`, `tulpar-style/` | 16-INDEPENDENT-REVIEWER, 06-LAYOUT |
| **06-LAYOUT** | `tulpar-layout/` | 16-INDEPENDENT-REVIEWER, 07-PAINT-COMPOSITOR |
| **07-PAINT-COMPOSITOR** | `tulpar-paint/`, `tulpar-compositor/` | 16-INDEPENDENT-REVIEWER, 13-PLATFORM-GRAPHICS |
| **08-JAVASCRIPT-RUNTIME** | `tulpar-js/` | 16-INDEPENDENT-REVIEWER, 09-WEBIDL-DOM-BINDINGS |
| **09-WEBIDL-DOM-BINDINGS** | `tulpar-dom/src/bindings/`, `tulpar-webidl/` | 16-INDEPENDENT-REVIEWER, 08-JAVASCRIPT-RUNTIME |
| **10-NETWORK-FETCH** | `tulpar-network/` | 16-INDEPENDENT-REVIEWER, 12-SECURITY-SANDBOX |
| **11-STORAGE-COOKIES** | `tulpar-storage/` | 16-INDEPENDENT-REVIEWER, 12-SECURITY-SANDBOX |
| **12-SECURITY-SANDBOX** | `tulpar-security/`, `tulpar-sandbox/` | 16-INDEPENDENT-REVIEWER, 17-CHIEF-ARCHITECT |
| **13-PLATFORM-GRAPHICS** | `tulpar-platform/`, `tulpar-compositor/gpu/` | 16-INDEPENDENT-REVIEWER, 07-PAINT-COMPOSITOR |
| **14-IPC-MULTIPROCESS** | `tulpar-ipc/`, `tulpar-browser/process/` | 16-INDEPENDENT-REVIEWER, 12-SECURITY-SANDBOX |
| **15-DEVTOOLS-TESTING** | `tulpar-devtools/`, `tests/wpt/` | 16-INDEPENDENT-REVIEWER, 17-CHIEF-ARCHITECT |
| **16-INDEPENDENT-REVIEWER** | Bağımsız denetim ve kalite kontrolü | 17-CHIEF-ARCHITECT (Süreç Doğrulama) |
| **17-CHIEF-ARCHITECT** | Mimari bütünlük, crate sınırları, entegrasyon | Kullanıcı & Bağımsız Reviewer |

## Çalışma Kuralları
1. Bir ajanın geliştirdiği kod parçası **kendisi tarafından onaylanamaz**.
2. Aynı dosya üzerinde eşzamanlı iki farklı ajan yazım yapamaz.
3. Mimari veya API sözleşmesi değişiklikleri önceden ADR ve Baş Mimar onayı gerektirir.
