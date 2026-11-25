# Tulpar Engine — Prompt Arşivi

Bu arşiv, Tulpar Engine'in sıfırdan geliştirilmesi için hazırlanmış ana ajan talimatlarını,
M000–M013 kilometre taşı promptlarını, uzman subagent görevlerini ve kalite/yönetişim
kurallarını içerir.

## Kullanım sırası

1. `00-MASTER-PROMPT.md` dosyasını ana coding agent'a ver.
2. `governance/` altındaki kuralları projeye eklet ve bağlayıcı hale getir.
3. `milestones/00-M000.md` ile başla. M000 tamamlanmadan M001'e geçme.
4. Her milestone dosyasını yalnızca ilgili aşama başladığında ana ajana ver.
5. `agents/` altındaki rol promptlarını ayrı agent/session'lara ver. Uygulayıcı agent kendi
   işini tek başına onaylayamaz.
6. Her aşamada rapor, test kanıtı, bilinen eksikler ve bağımsız inceleme çıktısı iste.

## Proje ilkeleri

- Tulpar Engine, Chromium/Blink, Firefox/Gecko veya WebKit fork'u değildir.
- Ana dil Rust; hedef Windows, Linux ve macOS.
- HTML parser, DOM, CSS parser, style, layout, paint ve compositor Tulpar tarafından
  geliştirilecek temel motor bileşenleridir.
- Altyapı kütüphaneleri kullanılabilir; her kullanım lisans, güvenlik, bakım ve mimari
  bağımlılık incelemesinden geçer.
- İlk JavaScript çalışma zamanı Boa üzerinden, değiştirilebilir bir adapter arkasında
  kullanılacaktır. Bu, Boa'nın tüm web platformunu desteklediği anlamına gelmez.
- Desteklenmeyen özellikler açıkça `unsupported`/`unimplemented` olarak raporlanır.
- Stub, mock, demo veya sabit çıktı gerçek web standardı desteği gibi sunulamaz.
- Her milestone ölçülebilir kabul kriterleri ve bağımsız review ile kapanır.

## Mevcut kararlar

| Konu | Karar |
|---|---|
| JavaScript | Boa-first, runtime adapter arkasında |
| GPU | wgpu |
| Network | hyper + rustls + quinn; protokol desteği ayrı test edilir |
| Pencereleme | İlk prototipte winit; kalıcı platform soyutlaması winit'e kilitlenmez |
| DevTools | CDP'nin belgelenmiş alt kümesi |
| Kalıcı depolama | SQLite; origin/site partitioning ve güvenli migration |
| Tulpar lisansı | Apache-2.0 |
| Standart baseline | Living Standard'lar dondurulmaz; test edilen sürüm/commit sabitlenir |
| Public Suffix List | M001 öncesi R-005 düzeltmesi zorunlu |

## Önerilen geliştirme sırası

M000 Araştırma ve mimari → M001 HTML/DOM → M002 CSS/style → M003 layout → M004 paint →
M005 JavaScript/Bindings → M006 networking/fetch → M007 storage → M008 security/sandbox →
M009 graphics/media/canvas → M010 multiprocess/IPC → M011 DevTools → M012 compatibility,
WPT ve optimizasyon → M013 production hazırlığı.

Milestone kapsamları ihtiyaç halinde ADR ile değiştirilebilir; sessiz kapsam genişletme yapılmaz.
