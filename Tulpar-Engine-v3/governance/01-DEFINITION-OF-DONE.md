# Definition of Done — Tarayıcı Motoru

Bir özellik yalnızca aşağıdakiler sağlandığında `IMPLEMENTED-AND-VERIFIED` olabilir:
1. Normative spec maddesi ve desteklenen alt kapsam açıkça tanımlı.
2. Gerçek browser execution path üzerinde çalışıyor.
3. Unit + integration + regression testleri var.
4. İlgili WPT/CTS/Test262 testleri pinned revision ile koşulmuş.
5. Platform matrix ve unsupported behavior belgelenmiş.
6. Security/privacy review yapılmış.
7. Performance ölçümü ve raw data var.
8. Bağımsız reviewer onayı var.
9. Docs, capability matrix, changelog ve risk register güncel.
10. Mock/simulated path gerçek destekten ayrı etiketli.

`cargo test` başarısı, API type/struct bulunması veya benchmark modelinin hızlı çalışması tek başına DoD değildir.
