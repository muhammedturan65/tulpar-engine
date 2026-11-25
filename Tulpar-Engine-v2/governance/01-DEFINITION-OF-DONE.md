# Definition of Done — Her Milestone İçin

Bir milestone aşağıdakiler sağlanmadan COMPLETE değildir:

1. İstenen davranış gerçek kod yolunda uygulanmış.
2. Public API ve architecture docs güncellenmiş.
3. Positive, negative, boundary, malformed input ve regression tests mevcut.
4. İlgili WPT/Test262/format/protocol suite sonuçları kaydedilmiş.
5. Fuzz target ve minimized corpus gerektiği yerde mevcut.
6. `cargo fmt --all -- --check`, clippy, workspace tests, docs ve cargo-deny sonuçları raporlu.
7. Hedef OS matrix test edilmiş; çalışmayan platformlar BLOCKED/NOT RUN.
8. Security/privacy/license impact değerlendirilmiş.
9. Implementer'dan bağımsız reviewer onaylamış.
10. Critical/High bulgu kalmamış.
11. Capability matrix güncellenmiş.
12. Rapor ve commit SHA'ları mevcut.

Testleri silmek, skip oranını artırmak, feature flag arkasına saklamak veya test harness'ini
zayıflatmak DoD karşılamaz.
