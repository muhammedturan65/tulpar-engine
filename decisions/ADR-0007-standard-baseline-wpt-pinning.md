# ADR-0007: Yaşayan Standartlar ve WPT Commit Sabitleme Stratejisi

## Durum
Onaylandı

## Bağlam
WHATWG (HTML, DOM, Fetch, URL, Encoding) ve W3C (CSSWG) spesifikasyonları "Living Standard" (sürekli güncellenen) niteliğindedir. Standartların dondurulması veya sabit bir sürüm ilan edilmesi mümkün değildir. Ancak testlerin ve uyumluluk iddialarının tekrarlanabilir (reproducible) olması için test edilen referansın kesin olarak kaydedilmesi gerekir.

## Karar
1. Standartların "sabit bir sürümde dondurulduğu" iddia edilmeyecektir.
2. Web Platform Tests (WPT) projesi, Tulpar Engine'in birincil uyumluluk test ölçütü olacaktır.
3. Her milestone ve test raporunda:
   - Test edilen WPT deposunun **Git commit SHA**'sı,
   - Test tarihi ve platformu,
   - Toplam çalıştırılan test sayısı,
   - Başarılı (PASS), başarısız (FAIL), atlanan (SKIP) ve zaman aşımına uğrayan (TIMEOUT) test sayıları açıkça kaydedilecektir.
4. Başarısız testler gizlenmeyecek veya test paketinden silinmeyecek; yerel hata kütüğüne (regression corpus) kaydedilecektir.

## Sonuçlar
- **Artılar:** Dürüst ve şeffaf uyumluluk ölçümü, tekrarlanabilir test koşumu, standartların değişimine adapte olabilme.
- **Ödünleşimler:** WPT test koşum altyapısının sürdürülmesi.
