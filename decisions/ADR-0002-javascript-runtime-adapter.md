# ADR-0002: JavaScript Motoru Olarak Boa ve JsRuntime Adapter Katmanı

## Durum
Onaylandı

## Bağlam
Web motorları ECMAScript yürütmek için bir JavaScript çalışma zamanına ihtiyaç duyar. V8 (C++), SpiderMonkey (C++) gibi motorlar güçlü olmakla birlikte doğrudan bağlama (binding) karmaşıklığı, C++ derleme yükü ve bellek güvenliği riskleri taşır. QuickJS C tabanlıdır. Boa ise %100 saf Rust ile yazılmış, hızla gelişen bir ECMAScript motorudur.

## Karar
1. Tulpar Engine'in ilk aşamadaki varsayılan JS motoru **Boa** olacaktır.
2. Motor doğrudan iç katmanlara sızdırılmayacak; **`JsRuntime`** benzeri motordan bağımsız bir soyutlama arayüzünün arkasında tutulacaktır.
3. DOM nesneleri ile JS nesneleri arasındaki etkileşim WebIDL uyumlu bağımsız binding katmanı üzerinden yürütülecektir.
4. Boa'nın varlığı, web platformunun tüm JS API'lerini desteklediği anlamına gelmez. Desteklenen ECMAScript özellikleri Test262 ile, Web API'leri ise WPT ile ayrı ayrı ölçülecektir.
5. İleride performans veya uyumluluk gerekçesiyle başka bir JS motoruna (ör. V8/rusty_v8) geçiş gerekirse bu adapter arayüzü sayesinde tüm tarayıcı mimarisi bozulmadan gerçekleştirilebilecektir.

## Sonuçlar
- **Artılar:** Saf Rust ekosistemi, kolay çapraz derleme, bellek güvenliği, minimum C++ araç bağımlılığı.
- **Ödünleşimler:** Boa henüz V8 kadar olgun ve JIT optimize değildir; bazı modern ECMAScript özellikleri eksik olabilir (bu durum M005 raporunda Test262 ile belgelenecektir).
