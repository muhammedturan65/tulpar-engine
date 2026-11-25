# ADR-0006: Origin/Site Ayrıştırmalı Kalıcı Depolama: SQLite

## Durum
Onaylandı

## Bağlam
Tarayıcı motoru çerezleri (cookies), Web Storage (LocalStorage/SessionStorage), IndexedDB ve önbellek meta verilerini diske kalıcı olarak yazmalıdır. Dosya bazlı özel binary formatlar veri bozulması (corruption) ve işlem (transaction) güvenliği açısından risklidir.

## Karar
1. Kalıcı depolama motoru olarak **`SQLite`** kullanılacaktır (`rusqlite` güvenli binding'i ile).
2. Veritabanı şeması ve depolama mekanizması kesinlikle **Origin / Site Partitioned** olacaktır; bir kökene ait veri başka bir kökenden izole tutulacaktır.
3. Şema versiyonlama ve otomatik geçiş (migration) mekanizması zorunlu tutulacak, beklenmedik çökmelerde kurtarma (crash recovery) desteklenecektir.
4. Gizli gezinme (incognito/private browsing) modunda disk yerine bellek-içi (in-memory) SQLite veritabanı kullanılacaktır.

## Sonuçlar
- **Artılar:** ACID işlem garantisi, sağlam veri bütünlüğü, yaygın test edilmiş dosya formatı.
- **Ödünleşimler:** C bağımlılığı (veya bundled SQLite derlemesi) gerektirir.
