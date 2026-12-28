# OIN Node · Özellik ve kabul matrisi

[PRD](PRD.md) · [Yol haritası](ROADMAP.md) · [Denetim](AUDIT.md)

**İnceleme taslağı.** P0 önerilen ilk MVP kapsamıdır. Başlangıç sütunu önceki denetime aittir. Çekirdek testi geçen özellik için de masaüstü kabulü gerekir. Yeni test çalıştırılmadı.

## P0 · İlk MVP önerisi

| Kimlik | Özellik | Başlangıç | Kabul testi |
|---|---|---|---|
| F01 | Tekrarlanabilir Mac build | Eksik simge ve yardımcı yolu | Temiz dizinde geçici simge olmadan derle, aç ve 27 mevcut testi gerçek girdilerle tekrar çalıştır. |
| F02 | Doğrulanmış model edinimi | Gerçek indirme geçti | Boyut, kaynak, lisans bilgisi ve özeti göster. İndirdikten sonra aynı modeli ağsız yeniden aç. |
| F03 | Yerel GGUF ve kaldırma | Çekirdek kısmi | Referanssız dosyada onay iste. İptalde kayıt oluşmasın. Yönetilen kopyayı silince orijinal kalsın. |
| F04 | İndirme iptali ve kurtarma | UI iptali engelliyor | Canlı aktarımda iptal komutu ulaşsın. Kesinti, disk doluluğu ve yanlış özette sağlam kopya korunsun, yarım kayıt etkinleşmesin. |
| F05 | Yükleme, kapasite ve boşaltma | CPU var, hata durumu tutarsız | Tahmini belleği göster. Bozuk modelde yükleniyor durumu bitsin. Doğru modeli tekrar yükle ve yeniden başlatmadan boşalt. |
| F06 | Metal ve CPU | Yalnız CPU | Aynı modelde gerçek GPU katman kullanımını gözle. Metal kullanılamadığında CPU’ya geçiş görünür olsun. |
| F07 | Yükleme ayarları | Context kısmi, diğerleri sabit | PRD §5’teki yükleme alanlarını değiştir. Uygulamadan etkin değer değişmesin. Yeniden yüklemede motor değerleriyle eşleşsin. |
| F08 | Örnekleme ve çıktı | Greedy ve 64 token sabit | Temperature, Top-K, Top-P, seed, tekrar cezası, çıktı sınırı ve durdurma dizilerinin motora aktarıldığını ayrı ayrı doğrula. Doğal bitiş ile limit ayrışsın. |
| F09 | Ayar doğrulama ve saklama | Eksik | Hatalı aralıkta alanı işaretle. Varsayılana dön. Yeniden açılışta model ayarı korunsun, sohbet ve sırlar saklanmasın. |
| F10 | Yerel Playground | Çekirdek gerçek, WebView doğrulanmadı | API kapalı ve internet yokken sistem istemiyle iki turlu sohbet et. Sıralı metin akışını, geçmiş temizlemeyi ve bağlam reddini doğrula. |
| F11 | Durdurma ve yeniden deneme | İptal sonrası yükleme gerekebilir | Retten sonra taslak geri gelsin. Aynı turu çoğaltmadan tekrar üret. 10 döngüde sıfır geç token ve OS gözleminde sıfır sahipsiz yardımcı süreç. |
| F12 | Ölçüm ve karşılaştırma | Bazı zamanlar var | İki çalıştırmada etkin ayarlar, model, işlemci, ilk içerik, token/s, token sayıları, bellek ve bitiş nedeni karşılaştırılsın. Eksik ölçüm sıfır yazılmasın. |
| F13 | Yerel API ve model listesi | Ürün API’si yok | Varsayılan durumda dinleyici yok. Açınca bağımsız istemciyle yetkili GET başarılı. Port doluyken kapalı kalır. |
| F14 | Metin sohbeti ve akış | Sentetik deneme | Aynı modele POST ile gerçek JSON ve SSE al. Doğru bitiş nedenini, tek [DONE] ve kopmada üretimin serbest kalmasını doğrula. |
| F15 | Ortak kapasite ve veri ayrımı | Yerel bilet var | PRD §7 hata tablosunu sına. Yerel/uzak yarışında tek üretim olsun. Uzak istem ve cevap yerel konuşmaya karışmasın. |
| F16 | İkinci cihazdan API | Yok | OIN kurulu olmayan web sunucusu doğrulanmış hedefe bağlansın. Yanlış hedefte sıfır anahtar ve istem aktarımı. Anahtar tarayıcıya ulaşmasın. |
| F17 | Paylaşımı geri alma | Yok | Kapatma uzak akışı kesip portu bıraksın. Anahtar iptal edilince veya model değişince eski izin geçmesin. Yerel sohbet sürsün. |
| F18 | Erişim görünürlüğü | Kısmi UI | Adres, seçili model, erişim alanı ve istek kaynağı görünür olsun. Pencere ve çıkış davranışı D5 ile eşleşsin. |
| F19 | Gizlilik ve dayanıklılık | Ölçülmedi | Sentetik anahtar/istem/yanıt için günlük ve kalıcı önbellek taraması temiz olsun. Beklenmeyen dış trafik olmasın. Yardımcı çökmesi ve uyku sonrası uygulama toparlansın. |
| F20 | Özel pilot kurulumu | Paket yok | İkinci Mac’te SDK olmadan kur. Paket içeriği, lisanslar ve test ortamı kayıtlı olsun. Klavyeyle ana akışı ve PRD §9 demosunu tamamla. |

## P1 · Onaya göre sonraki adaylar

| Kimlik | Özellik | İlk kabul örneği |
|---|---|---|
| F21 | Anthropic Messages | Bağımsız istemciden /v1/messages ile gerçek metin, akış ve belgelenmiş hata al. |
| F22 | Hugging Face arama ve model aileleri | Quantization seçimi, şablon uyumluluğu ve lisans bilgisiyle ikinci model ailesini doğrula. |
| F23 | İsimli preset ve gelişmiş yükleme | İki profili kaydet ve geri yükle. Desteklenmeyen KV cache veya batch seçeneklerini gerekçesiyle göster. |
| F24 | İleri sampling ve yapılandırılmış çıktı | Desteklenen ek alanları belgeleyip etkin değerlerle ve geçerli çıktı örnekleriyle doğrula. |
| F25 | İstek kuyruğu ve kapasite politikası | İki istemcide bekleme sırası, iptal, zaman aşımı ve yerel kullanıcı önceliğini birlikte sına. |

Her kabul kaydında özellik kimliği, cihaz, uygulama sürümü, model özeti, adımlar, beklenen ve gözlenen sonuç ile kanıt bağlantısı bulunmalı. Sonuç seçenekleri geçti, kaldı veya koşulmadı.
