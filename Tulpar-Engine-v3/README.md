# Tulpar Engine — V3 Denetimli Prompt Arşivi

Bu paket, kullanıcının sağladığı `tulpar-tam-paket-m000-m032.zip` içindeki promptları, M000–M024 kapanış raporlarını, v2.1 wiring promptunu ve M025–M032 v3 taslaklarını inceleyerek hazırlanmıştır.

**Önemli sınır:** İncelenen ZIP'te Tulpar Engine'in gerçek Rust kaynak kodu, test logları, CI artefact'ları, WPT/Test262 sonuç paketleri ve release binary'leri bulunmuyor. Bu nedenle raporlardaki implementasyon iddiaları doğrulanmış gerçekler olarak kabul edilmemiştir. Bu arşiv bir doküman/prompt denetimidir; kod tabanı denetimi değildir.

## Başlangıç sırası

1. `00-EXECUTIVE-AUDIT.md` dosyasını oku.
2. `01-V3-MASTER-ORCHESTRATION-PROMPT.md` dosyasını ana ajana ver.
3. İlk iş olarak `02-V2.1-READINESS-AND-WIRING-GATE.md` çalıştırılsın.
4. V2.1 hard gate'leri geçmeden M025–M032 uygulamasına başlanmasın.
5. Her milestone için ilgili `milestones/` promptu ve gerekli uzman ajanlar kullanılsın.
6. Her aşama `governance/` belgelerine göre bağımsız doğrulamadan geçsin.

## Paket yapısı

- `00-EXECUTIVE-AUDIT.md`: Kaynak ZIP incelemesinin bulguları ve güvenilirlik değerlendirmesi
- `01-V3-MASTER-ORCHESTRATION-PROMPT.md`: Ana ajan için orkestrasyon promptu
- `02-V2.1-READINESS-AND-WIRING-GATE.md`: V2.1 zorunlu gerçek dünya kablolama ve kanıt kapısı
- `milestones/M025...M032`: Revize edilmiş V3 milestone promptları
- `milestones/V3-DEPENDENCY-ROADMAP.md`: Bağımlılık ve sıralama planı
- `agents/`: Uzman subagent görevleri
- `governance/`: DoD, güvenlik, uyumluluk, performans, fuzzing ve release politikaları
- `research/ADR-TEMPLATE.md`: Mimari karar şablonu

## Kritik karar

V3'ün amacı Chromium seviyesine ulaşıldığını iddia etmek değil; gerçek motor yeteneklerini ölçülebilir biçimde geliştirmek. “Chromium seviyesi” tek bir yüzde veya milestone ile kanıtlanamaz. Her özellik için standart uyumu, gerçek API davranışı, güvenlik sınırı, platform kapsamı ve bağımsız test kanıtı gerekir.
