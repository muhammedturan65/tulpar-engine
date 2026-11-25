# M013 Sonrası Başlangıç Denetimi — Zorunlu Ön Koşul

## Amaç
HTML'deki M013 tamamlanma varsayımını gerçek repository üzerinde doğrula. Bu aşama kod değiştirmez.

## Görevler
1. Git branch, status, tags, son 30 commit ve release tag'lerini kaydet.
2. Workspace crate listesini, bağımlılık grafiğini ve target/platform konfigürasyonunu çıkar.
3. Her crate için gerçek entry points ve çağrı zincirini incele; boş crate ve kullanılmayan kodu ayır.
4. Stub/mock/TODO/Unimplemented/feature-gated/CPU fallback durumlarını ara.
5. HTML'de iddia edilenleri tek tek doğrula:
   - HTML5 tokenizer
   - CSS selector/cascade
   - BFC/IFC layout
   - GPU compositor vs CPU rasterizer
   - canlı pencere ve input
   - Boa runtime + DOM bindings
   - HTTP/1.1, HTTP/2, HTTP/3/QUIC
   - SQLite storage partitioning
   - multiprocess ve gerçek OS sandbox
   - OOPIF
   - CDP WebSocket/live DevTools
   - accessibility platform bridge
   - media decode
   - embedding SDK/C ABI
   - browser shell/profiles/extensions
   - WPT/Test262/fuzz CI
6. Testleri gerçek komutlarla çalıştır; yalnızca rapordaki eski sayılara güvenme.
7. WPT/Test262 commit SHA, suite config, harness, pass/fail/timeout/skip ve flaky sonuçlarını doğrula.
8. Windows/Linux/macOS CI kanıtlarını ayrı ayrı kontrol et.
9. Benchmark'ların makine, OS, GPU, driver, profile, warm/cold ve p95/p99 metadata'sını kontrol et.
10. Security review: origin/site/PSL, cookies, storage, IPC, sandbox, download, TLS, permissions.
11. License/NOTICE/SBOM ve dependency audit.
12. Eksik kanıtları "unverified" yaz; varsayımla tamamlandı deme.

## Çıktılar
- `reports/M013-BASELINE-AUDIT.md`
- `reports/CAPABILITY-MATRIX.md`
- `reports/OPEN-RISKS.md`
- `reports/V2-PRIORITY-RECOMMENDATION.md`

## Kabul
- Her iddia kanıt linki/komut/commit ile sınıflandırılmış.
- M014 için blocker listesi var.
- Kullanıcı onayı olmadan kod veya bağımlılık değişikliği yapılmamış.
