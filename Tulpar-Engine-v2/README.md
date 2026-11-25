# Tulpar Engine — v2 / Chromium Rekabet Prompt Arşivi (M014–M024)

Bu paket, kullanıcının sağladığı `tulpar_engine_m013_sonras_d_nya_devlerine_yeti_me_yol_haritas_v2_m014_m021.html`
belgesini temel alır. HTML'deki M014–M021 planı korunmuş, teknik açıdan netleştirilmiş ve eksik
kritik alanlar M022–M024 ile tamamlanmıştır.

## Önce okunacaklar
1. `00-MASTER-V2-PROMPT.md`
2. `01-HTML-PLAN-INCELEMESI.md`
3. `governance/` altındaki kalite ve güvenlik kapıları
4. `milestones/00-BASELINE-AUDIT.md`
5. Mevcut projedeki gerçek durum doğrulandıktan sonra ilgili milestone.

## Çok önemli: otomatik olarak M014'ten başlama
HTML, M013'ün tamamlandığını ve bazı teknik özelliklerin mevcut olduğunu varsayıyor. Bu dosyalar
kullanıcının yol haritasındaki iddialardır; bağımsız doğrulama değildir. Önce `00-BASELINE-AUDIT.md`
uygulanmalı. Gerçek kod, test, CI ve release kanıtları görülmeden hiçbir tamamlanma iddiası
doğru kabul edilmemelidir.

## Paket yapısı
- `00-MASTER-V2-PROMPT.md`: Antigravity ana talimatı
- `01-HTML-PLAN-INCELEMESI.md`: HTML'nin teknik değerlendirmesi ve eklenen öneriler
- `milestones/00-BASELINE-AUDIT.md`: M013 sonrası gerçek başlangıç denetimi
- `milestones/14-M014.md` ... `24-M024.md`: v2 ve ek ileri aşamalar
- `agents/`: uzman ajan görevleri
- `governance/`: DoD, güvenlik, performans, conformance, release kapıları
- `research/`: araştırma ve ADR kayıt şablonları

## Gerçekçi hedef
Chromium ile rekabet etmek tek bir sürüm veya sekiz milestone ile garanti edilemez. Chromium,
Firefox ve WebKit onlarca yıllık mühendislik, büyük ekipler, geniş test altyapısı ve sürekli
güvenlik bakımıyla gelişmektedir. Bu plan, Tulpar'ı ölçülebilir biçimde üst düzey motor yönüne
taşımayı hedefler; eşitlik/üstünlük iddiası yalnızca gerçek uyumluluk, performans, güvenlik ve
kullanıcı deneyimi ölçümleriyle yapılabilir.
