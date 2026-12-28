# OIN Node · Apple Silicon MVP yol haritası

**Revizyon 2 · Onaya sunulan sıra.** [Vizyon](VISION.md) · [PRD](PRD.md) · [Özellik matrisi](FEATURES.md) · [Denetim](AUDIT.md)

Önceki plandaki yerel sohbet, Metal, doğrudan API ve iki cihazlı pilot korunuyor. Ayrıntılı inference ayarları ve karşılaştırma artık ayrı teslimler. Aşama numaraları yeniden düzenlendi. Takvim ve sürüm tarihi taahhüdü yok.

**Bitiş noktası** — Mac’te model ve ayar seç → yerel dene → başka cihazdaki web sunucusuna yetki ver → gerçek yanıt al → erişimi kapat → yerel kullanıma devam et.

## Teslim sırası

| Aşama | Önkoşul | Kapsam | Geçiş kanıtı |
|---|---|---|---|
| M0 · Ürün ve tasarım kararı | Şimdi | PRD §10, ekran akışları ve hata durumları | Yazılı kapsam kararları, ardından ayrı görsel tasarım onayı. Bu aşamada kod yok. |
| M1 · Mac temeli | M0 ve geliştirme izni | F01, F05, F06 | Temiz build, gerçek pencere, referans GGUF ile CPU ve Metal çalıştırma, başarısız yüklemeden dönüş. |
| M2 · Model yönetimi | M1 | F02–F04 | Edinme, canlı iptal, içe aktarma, silme, hasarlı dosya ve ağsız yeniden açılış demosu. |
| M3 · Inference ayarları | M1, M2’deki model kimliği | F07–F09 | Yükleme ve üretim ayarları motorla eşleşir. Geçersiz değerler reddedilir. Geçerli model ayarları geri gelir. |
| M4 · Playground ve ölçüm | M2, M3 | F10–F12 | İnternetsiz sohbet, tekrar deneme, iki ayarın karşılaştırılması ve CPU/Metal ölçüm raporu. |
| M5 · Yerel API | M4 | F13–F15 | Aynı Mac’te bağımsız HTTP istemcisinden JSON ve SSE. Akış, meşgul durum, hata ve oturum ayrımı testleri. |
| M6 · Doğrudan paylaşım | M5 ve seçilen ağ kapsamı | F16–F18 | İkinci cihazdaki web sunucusu OIN kurmadan yanıt alır. Paylaşımı kapatma ve eski yetki testleri geçer. |
| M7 · Özel pilot | M6 | F19–F20 ve tüm P0 tekrarları | İkinci Mac’e temiz kurulum, PRD §9 demosu, gizlilik ve toparlanma kanıtları, ürün sahibinin kabulü. |

## Aşama başına öğrenme deneyi

- **M0** — Bir istek çizimi üzerinden hangi verinin hangi cihazda kaldığını birlikte belirle.
- **M1** — Aynı modeli CPU ve Metal ile çalıştır. Kütüphanenin bulunması ile gerçek katman aktarımını ayır.
- **M2** — GGUF dosyası, quantization, dosya özeti ve modelin çalışırken tükettiği belleği karşılaştır.
- **M3** — Context ve çıktı sınırının ilişkisini incele. Sabit istemle tek örnekleme parametresini değiştir.
- **M4** — Kısa ve uzun istemlerde ilk token gecikmesini ve sonraki üretim hızını karşılaştır. Model yükleme süresini ayrı ölç.
- **M5** — Aynı messages içeriğini JSON ve SSE ile gönder. İlk içerik, tamamlanma ve iptal anlarını gözle.
- **M6** — Uzak isteği iki cihazda aynı istek kimliğiyle izle. İçeriği kaydetmeden ağ gecikmesi ile model süresini ayır.
- **M7** — Uygulamayı geliştirme araçları olmayan cihazda kur. Beklenmeyen ağ, dosya ve günlük davranışlarını incele.

## Teknik başlangıç ve riskler

| Risk | Planlanan önlem |
|---|---|
| Mevcut kesit Git geçmişi taşımıyor. Tauri simgesi eksik, yardımcı yolları tutarsız. | M1’de yetkili kaynağı seç, bağımlılıkları sabitle, temiz kurulumla doğrula. Public repoya eski günlük, yerel yol veya model taşıma. |
| CPU adaptörü dört thread, greedy ve 64 çıktı tokenına sabit. | M1’de CPU referansını koru. M3’te gerçek motor ayarlarını, bitiş nedenini ve etkin değerleri sınayacak testler ekle. |
| UI iptali engelliyor. Eşit revizyon ret ve yükleme hatasını gizliyor. | M1, M2 ve M4’te denetimdeki deneyleri hata tekrar testlerine dönüştür. |
| Tüm olayların WebView’a yayılması uzak veriyi açığa çıkarabilir. | M5’te istek sahibine özel çıktı yolu kullan. Yerel ve uzak taraf tek üretim hakkını paylaşsın. |
| secure/ içindeki yanıtlar sentetik. Özel ağdan erişim kanıtlanmadı. | M5–M6’da yanlış alıcı ve eski izin testlerini gerçek modele bağlı API üzerinde tekrarla. |
| Donanım kapasitesi ve ağ ortamı belirsiz. | D1 ve D7 kararlarına göre pilotu sınırla. Ölçülmeyen platformlara destek sözü verme. |

## Kararların plana etkisi

- D1 farklı ağları içerirse M0’da bağlantı yöntemi seçilir ve M6’ya ayrı uzak ağ testi eklenir.
- D2 iki API ailesini kapsarsa F21, M5 ve M6’ya taşınır. İlk API’nin çalışması ikinciyi doğrulamaz.
- D3 ve D4 genişlerse F23–F24 M3’e, F22 M2’ye eklenir.
- D5–D7 kapanınca M6 yaşam döngüsü, M5 kapasite politikası ve M7 cihaz matrisi netleşir. F25 ancak kuyruk seçilirse uygulanır.

Her aşamada önce kısa teknik açıklama, sonra demo ve ölçüm, ardından birlikte değerlendirme yapılır. Merkezi proxy, yönlendirme, ücretlendirme ve bağış modeli için bu sürümde geliştirme yapılmaz.
