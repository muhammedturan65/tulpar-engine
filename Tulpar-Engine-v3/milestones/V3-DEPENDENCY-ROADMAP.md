# V3 M025–M032 Bağımlılık ve Geçiş Planı

| Milestone | Ana hedef | Zorunlu ön koşul | Kritik bağımlılık |
|---|---|---|---|
| M025 | WebGL2/WebGPU + gerçek GPU | V2.1 Gate 1 + process/security model | WebIDL, canvas, GPU process |
| M026 | CSS correctness + incremental layout | M015/M016 audit + real rendering | DOM/style/layout invalidation |
| M027 | JS/runtime + IndexedDB/SW/WebCrypto | event loop + WebIDL + storage isolation | M018 sandbox, M021 tests |
| M028 | MSE/WebRTC/media | real network + process sandbox + permissions | M017 network, M016 media, M025 GPU |
| M029 | standards/real-world compat | WPT/Test262/CTS runners working | all API milestones |
| M030 | MV3 + mobile feasibility | extension isolation + M018 security | M027 SW, M017 network |
| M031 | continuous fuzz/security | stable parser/API surfaces | all subsystems |
| M032 | release qualification | platform matrix + security response | all prior hard gates |

## Önemli sıralama düzeltmesi
- M026 sequential correctness önce; parallelization sonra. Paralel layout, eksik CSS semantiğini çözmez.
- M027 JIT yalnızca profiling sonucu gerekli ise; IndexedDB, Service Workers ve WebCrypto ayrı feature gates.
- M028 EME/DRM varsayılan kapsam dışı; legal/commercial ADR şart.
- M030 mobil SDK doğrudan desktop milestone'una gömülmez; feasibility GO ayrı.
- M029 compatibility harness erken geliştirilebilir; büyük ölçekli site taraması izin/etik/kapasite onayından sonra.
- M031 fuzzing sürekli programdır ve tüm geliştirme boyunca sürmelidir; yalnızca M031'de başlamaz.
- M032 release engineering hazırlığı erken yapılabilir; final release gate burada uygulanır.
