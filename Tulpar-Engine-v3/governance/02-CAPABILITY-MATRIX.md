# Capability Matrix Status Definitions

- `IMPLEMENTED-AND-VERIFIED`: Gerçek execution path + conformance evidence.
- `IMPLEMENTED-BUT-NOT-CONFORMANT`: Çalışıyor ancak standard testlerinde eksik.
- `PARTIAL`: Sadece belgelenmiş alt küme.
- `EXPERIMENTAL`: Behind flag, unsupported API changes possible.
- `MOCK-OR-SIMULATED`: Model/mock/synthetic state; user-facing support sayılmaz.
- `UNSUPPORTED`: Bilinçli olarak desteklenmiyor.
- `BLOCKED`: Dependency/security/platform blocker.
- `UNVERIFIED`: Kanıt henüz incelenmedi.

Her satır: feature/spec version, status, platforms, implementation path, test suite+SHA, pass/fail, known deviations, security notes, owner, last verified commit.
