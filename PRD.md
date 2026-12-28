# OIN Node · İlk MVP ürün gereksinimleri

**Sürüm 0.1 · Birlikte inceleme taslağı · Uygulama onayı bekliyor**

[Vizyon](VISION.md) · [Özellikler ve kabul testleri](FEATURES.md) · [Yol haritası](ROADMAP.md) · [Teknik başlangıç durumu](AUDIT.md)

## 1. Ürün kararı

Bir Mac sahibi, uyumlu bir metin modelini kendi cihazında çalıştırabilmeli, ayrıntılı ayarların etkisini ölçebilmeli ve aynı modeli izin verdiği bir uygulamaya API üzerinden sunabilmeli. **İlk teslimin kanıtı, başka bir cihazdaki web sunucusunun Mac’ten gerçek yanıt alması ve paylaşım kapatıldıktan sonra yerel sohbetin sürmesidir.**

Vizyon bu sonucu, Apple Silicon önceliğini ve merkezi hizmetten bağımsız çalışmayı belirliyor. Aşağıdaki kapsam, eşikler ve etkileşimler inceleme önerisidir. Özellikle §10’daki kararlar ürün sahibi tarafından henüz onaylanmadı. P0 önerilen ilk sürümü, P1 sonraki adayları gösterir.

## 2. Kim, hangi işi yapacak?

| Kullanıcı | Yapmak istediği iş | Başarı işareti |
|---|---|---|
| Mac sahibi | Hangi modeli çalıştırabileceğini anlamak, yüklemek ve yerel kullanmak | Hesap açmadan, model ediniminden sonra internet olmadan sohbet edebilir. |
| Deney yapan geliştirici | Aynı istemi farklı ayarlarla karşılaştırmak | Her yanıtın hangi ayarlar ve işlemciyle üretildiğini, hızını ve neden bittiğini görebilir. |
| Model sağlayıcısı | Tek bir modeli kontrollü biçimde paylaşmak | Kimin erişim izni olduğunu, etkin isteği ve paylaşımın gerçekten ne zaman durduğunu anlayabilir. |
| Web uygulaması geliştiricisi | Kendi sunucusundan standart HTTP çağrısı yapmak | OIN kurulumu veya model indirmeden yanıt, akış ve anlaşılır hata alabilir. |

Araştırmacılar ve topluluk projeleri uzun vadeli yararlanıcılar. İlk pilotta iki rolü aynı kişi iki cihazla sınayabilir. Pilot, dış kullanıcı talebini veya sosyal etkiyi doğrulamaz.

## 3. İlk sürümün sınırı

**Önerilen en küçük uçtan uca kapsam** — Apple Silicon masaüstü uygulaması, doğrulanmış bir GGUF metin modeli, CPU ve Metal, ayrıntılı ayarlar, yerel sohbet, tek aktif üretim, bir özel ağdaki yetkili web sunucusu ve oturumluk ölçümler. Model ağırlıkları sağlayıcıda kalır. Web sunucusu kabul testinin tüketicisidir.

**Sonraki ürün** — Farklı ağlardaki node’ları bulma ve yönlendirme, merkezi ters vekil, hesaplar, ödeme, bağış, kotalar ve havuz yönetimi. İlk sürümde cihazlar arası model bölme, uzaktan kod çalıştırma, eğitim, genel GPU kiralama, Windows/Linux, başsız servis ve ticari hizmet garantisi kapsam dışı önerilir.

## 4. İlk kullanım ve ekranların görevleri

Bu bölüm gezinme ve davranış taslağıdır. Görsel tasarım, ekran sayısı ve frontend teknolojisi ayrı onaylanacak.

| Alan | İlk görünüm ve temel eylem | Kullanıcıyı çıkmazda bırakmayan davranış |
|---|---|---|
| Başlangıç | Model yoksa edinme seçeneği. Model varsa adı, hazır olma durumu, gerçek işlemci ve paylaşım durumu | Model olmadan da ayar açıklamaları ve yardım erişilebilir. Paylaşım kendiliğinden başlamaz. |
| Modeller | Kaynak, sürüm, boyut, quantization, lisans bilgisi ve doğrulama durumunu gör. İndir, içe aktar, yükle veya kaldır | İptal düğmesi aktarım boyunca çalışır. Silme yalnız yönetilen kopyayı etkiler. Hata sağlam dosyayı bozmaz. |
| Inference ayarları | Yükleme ve üretim ayarlarını ayır. Etkin değer, taslak, kaynak ve uygulanma anını göster | Geçersiz değerin yanında nedenini açıkla. Yeniden yükleme veya paylaşım kesintisi gerekiyorsa önceden bildir. |
| Playground | Sistem istemi, mesaj geçmişi, akış, durdur, yeniden dene, temizle | Reddedilen mesaj taslağa döner. Yeniden deneme aynı kullanıcı turunu çoğaltmaz. Hatalı üretim başarılı gibi görünmez. |
| API ve paylaşım | Modeli ve erişim alanını seç, aç, bağlantıyı sınayıp erişimi iptal et | Port doluysa kapalı kalır. Bağlantı bilgileriyle paylaşımın yerel mi uzak mı olduğu açıkça görünür. |
| Ölçümler | Model yükleme ve istek sonuçlarını ilgili ekranlarda göster | Ölçülemeyen değer açıkça belirtilir. Eski modelin ölçümleri aktif modele aitmiş gibi gösterilmez. |

**İlk kez açan kişi için yol** — Modeli edin → yükle → yerel soru sor → tek ayarı değiştir ve karşılaştır → API’yi aynı Mac’te dene → ikinci cihaza izin ver → paylaşımı kapat → yerel sohbeti sürdür. Uzak erişim yerel kullanım için zorunlu bir kurulum adımı olamaz.

## 5. Ayrıntılı inference ayarları

Ayar ekranı ilk sürümün ana özelliklerinden biridir. Her kontrolün amacı, birimi, geçerli aralığı, etkin değeri, varsayılana dönüşü ve etkilediği kaynak açıklanır. Model veya motorun desteklemediği seçenek neden kullanılamadığıyla birlikte gösterilir. Sabit değerler düzenlenebilir gibi sunulmaz.

| Önerilen P0 kontrol | Ne zaman uygulanır? | Kullanıcının doğrulayacağı davranış |
|---|---|---|
| CPU / Metal seçimi | Yüklemede | İstenen ve gerçekten kullanılan işlemci ayrı görünür. Metal kullanılamıyorsa nedeni ve CPU ile tekrar deneme seçeneği gösterilir. |
| Context uzunluğu | Yüklemede | Token cinsinden kapasite ve tahmini bellek değişir. Mesaj şablonu ve beklenen çıktı da bütçeye dahildir. |
| CPU thread sayısı | Yüklemede | Etkin değer motorla eşleşir. Desteklenmeyen değer uygulanmaz. |
| GPU’ya aktarılan katmanlar | Yüklemede | Metal için otomatik veya desteklenen katman sayısı. Gerçekte aktarılan sayı ya da ölçümün bulunmadığı gösterilir. |
| Sistem istemi | Sonraki yerel istek | Model talimatının kapsadığı konuşma açıklanır. Uzak istek bu talimatı miras almaz. |
| Maksimum çıktı tokenı | Sonraki istek | Sınıra ulaşma ve modelin doğal bitişi ayrı gösterilir. |
| Temperature, Top-P, Top-K | Sonraki istek | Açıklama ve etkin değer görünür. Greedy modunda etkisiz kontroller işaretlenir. |
| Seed, tekrar cezası | Sonraki istek | Deneyde kullanılan değer kaydedilir. Farklı cihazlarda birebir aynı çıktı garanti edilmez. |
| Durdurma dizileri | Sonraki istek | Eşleşmede üretim sonlanır. Dizi birden çok parçaya bölünse de çıktı doğru kesilir. |

**Ayarların yaşam döngüsü**

1. Düzenleme taslağı çalışan üretimi değiştirmez. Uygula öncesinde alan ilişkileri ve motor kapasitesi doğrulanır.
2. Yeniden yükleme gereken ayarlar açıkça işaretlenir. Paylaşım açıksa kullanıcıdan önce durdurması istenir. Başarısız yükleme sonrasında gerçek model durumu ve son geçerli ayarlarla tekrar deneme görünür.
3. Öneri olarak model başına son geçerli, hassas olmayan ayarlar saklanır. Sohbet, sistem istemi ve erişim anahtarı bu kayda girmez.
4. Uzak uygulama yalnızca belgelenen üretim alanlarını isteğe özel değiştirebilir. Sağlayıcının sınırlarını aşarsa istek reddedilir. İstek hiçbir yerel varsayılanı değiştiremez.
5. Karşılaştırma için aynı oturumdaki iki çalıştırmada model kimliği, etkin ayarlar, süreler, token sayısı ve bitiş nedeni yan yana incelenebilir. Deneyde bir defada tek değişken değiştirilir.

**P1 adayları** — İsimli preset’ler, batch ve micro-batch, KV cache türü ve konumu, Flash Attention, mmap, mlock, Min-P, frequency/presence penalty, özel chat template ve yapılandırılmış çıktı. Bunların hangisinin ilk gün gerekli olduğu D3’te kararlaştırılacak.

## 6. Model ve üretim davranışı

- İlk referans model denetimde çalışan Qwen2.5-1.5B-Instruct Q4_K_M. Format, şablon ve motor uyumluluğu sınanmayan modeller destekleniyor diye listelenmez. Özet doğrulaması modelin güvenilirliğini tek başına kanıtlamaz.
- Kaynak ve boyut indirmeden önce gösterilir. Kullanıcı indirmeyi başlatır. Yerel dosyada referans özeti yoksa risk onayı istenir. Hasarlı veya desteklenmeyen dosya hazır duruma geçemez.
- Model durumu boş, yükleniyor, hazır, üretiyor veya hata olarak izlenir. Paylaşım durumu ayrıca kapalı, yalnız bu Mac, özel ağ veya durduruluyor olarak gösterilir. Eski oturumun olayı yeni oturumu değiştiremez.
- Tek aktif üretim önerisinde ilk kabul edilen istek tamamlanır. İkinci uzak çağrı 429 alır. Yerel kullanıcı çalışan isteği görebilir ve durdurabilir. Uzak kullanıcı başka isteği iptal edemez.
- İptalde yeni token gösterimi kesilir. Motor tekrar yükleme gerektiriyorsa arayüz bunu söyler. Konuşma ve ayarlar kaybolmadan yeniden üretim mümkün olmalıdır.
- Gerçek bağlam kapasitesini aşan istem sessizce kırpılmaz. Kullanıcıya geçmişi azaltma, bağlamı değiştirme veya çıktı limitini düşürme seçenekleri sunulur.

## 7. API ve veri sınırı

İlk öneri OpenAI biçiminde sınırlı bir metin API’si. Aşağıdaki sözleşme hedef davranıştır. Mevcut prototipte ürün HTTP sunucusu yoktur. Anthropic Messages desteği aynı çekirdeğe ikinci bir çağrı biçimi olarak değerlendirilecek.

| İşlem | Önerilen kabul sözleşmesi |
|---|---|
| GET /v1/models | Yetkili çağrıda yalnız paylaşılabilir etkin modelin kararlı kimliği. Hazır model yoksa boş liste. Yerel dosya yolları ve arşiv görünmez. |
| POST /v1/chat/completions | model ve sıralı messages zorunlu. system, user, assistant rolleri ve düz metin. İsteğe bağlı stream, temperature, top_p, max_tokens, stop. Desteklenmeyen alanlar anlaşılır hatayla reddedilir. |
| Tek yanıt | choices[0].message.content, finish_reason ve ölçülebilen token kullanımını döndürür. |
| Akış | SSE ile sıralı delta.content, bitiş nedeni ve normal bitişte tek [DONE]. Kopma veya motor hatasında sahte başarı yok. |
| Hatalar | 400 geçersiz alan veya bağlam, 401 geçersiz yetki, 404 paylaşılmayan model, 429 meşgul, 503 motor hazır değil. Kapanmış sunucuda yeni bağlantı kabul edilmez. |

**Erişim önerisi** — Uygulama kapalı paylaşımla başlar. Sağlayıcı model, arayüz ve portu seçer. Özel ağ erişimi ayrıca açılır. İlk pilotta doğrulanmış HTTPS ve iptal edilebilir oturum anahtarı önerilir. İstemci, sunucunun kimliğini doğrulamadan anahtar veya istem iletmez. Anahtar web sunucusunda tutulur. Tarayıcıya gönderilmez. İlk eşleştirme deneyimi M0’da tasarlanır.

**Sınırlar** — API üzerinden dosya, model yönetimi, geçmiş veya işletim sistemi komutu erişimi verilmez. İstek boyutu, çıktı ve süre sınırları belgelenir. Model değiştirme, yetki iptali veya paylaşımı kapatma sonrası eski izin başka modele taşınmaz. Paylaşımı kapatmak uzak üretimi sonlandırır ve dinleyiciyi bırakır. Devam eden yerel üretim korunur.

**Gizlilik** — Sağlayıcı cihazın uzak istemi işleyeceği tüketiciye açıklanır. Yerel ve uzak konuşmalar ayrı tutulur. Normal günlükler, hata raporları ve ölçümler ham istem, yanıt veya anahtar içermez. Ürün sahibi onayı olmadan dış telemetri yok. İlk testlerde sentetik içerik kullanılır.

## 8. Ölçüm ve öğrenme

| Ölçüm | Tanım ve kullanım |
|---|---|
| Yükleme süresi | Yükle komutundan model hazır olayına kadar. Dosya hazırlığı dahil olduğu belirtilir. |
| İlk içerik gecikmesi | İstek kabulünden ilk boş olmayan metin parçasına kadar. Uzak tüketicide ölçülen toplam süre ayrıca gösterilir. |
| Üretim hızı | İlk token sonrası üretilen token sayısı / geçen saniye. Yetersiz örnekte değer gösterilmez. |
| Bellek | Tahmin ve ölçülmüş tepe ayrı. Ölçümün hangi süreçleri kapsadığı belirtilir. Birleşik bellek iki kez sayılmaz. |
| İstek sonucu | Yerel/uzak kaynak, model, gerçek işlemci, giriş/çıkış tokenı, bitiş nedeni ve başarı/iptal/hata. Bunlar faturalandırma kaydı değildir. |

CPU ve Metal aynı cihaz, model özeti, istem, bağlam ve örnekleme ayarlarıyla karşılaştırılır. Öneri her koşul için üç soğuk yükleme ve beş sıcak istek, medyan ve aralık raporu. Cihaz ve performans hedefleri ölçümden sonra birlikte belirlenir.

## 9. MVP kabul oturumu

1. İkinci bir Apple Silicon Mac’e geliştirme araçları gerektirmeden kurulumu dene. Modeli edin, kapat, internetsiz yeniden aç.
2. Yerel sohbeti çalıştır. CPU ve Metal kullanımını doğrula. Aynı soruda çıktı sınırını değiştir ve bitiş nedenini karşılaştır.
3. İptal, reddedilen istem, hatalı yükleme ve yeniden denemede arayüzün kullanılabilir kaldığını göster.
4. Yerel API’yi ve ardından onaylanan ağ erişimini aç. Başka cihazdaki bağımsız web sunucusundan hem tek yanıt hem akış al. Yanlış anahtarla model bilgisi alınamadığını göster.
5. Eşzamanlı istek, bağlantı kopması, paylaşımı kapatma ve eski anahtarın reddini sına. Yerel sohbete geri dön.
6. [P0 özellik matrisi](FEATURES.md) için her sonucu cihaz, sürüm ve kanıtla işaretle. Çalıştırılmamış test açık kalır. P0’lar geçmeden ve ürün sahibi demoyu kabul etmeden MVP tamamlandı sayılmaz.

## 10. Birlikte kararlaştırılacak konular

| ID | Öneri | Alternatif ve etkisi |
|---|---|---|
| D1 · İlk erişim alanı | Aynı özel ağdaki iki cihaz | Farklı internet bağlantıları ilk sürümde istenirse erişim, kimlik ve bağlantı tasarımı M0’da genişler. |
| D2 · API | Önce OpenAI biçiminde listeleme ve metin sohbeti | Anthropic Messages ilk sürümde gerekirse ayrı mesaj, akış ve hata testleri eklenir. |
| D3 · Ayar derinliği | §5 tablosunun tamamı | KV cache, batch veya preset gibi P1 kontrolleri ilk güne alınabilir. |
| D4 · Model seçimi | Sabit doğrulanmış başlangıç modeli ve uyumlu yerel GGUF | Tam Hugging Face araması ve farklı model aileleri için edinim ve şablon matrisi genişler. |
| D5 · Uygulama ömrü | Pencere kapatılınca paylaşım sürüyorsa menü çubuğunda görünür kalsın. Tam çıkışta dursun. | Pencere kapanınca tüm paylaşımın durması daha basit. Arka plan servisi ayrı teslim. |
| D6 · Eşzamanlılık | Tek model, tek üretim, kuyruk yok | Yerel otomatik öncelik, kuyruk veya eşzamanlı istek için farklı iptal ve bellek politikaları gerekir. |
| D7 · Pilot ortamı | Eldeki iki Mac’te özel pilot | İlk cihazların çip, birleşik bellek ve macOS sürümlerini kaydet. Genel destek alt sınırını bu deneye dayanarak ayrıca seç. |

İlk inceleme için D1–D4 yeterli. D5–D7 ve erişim deneyimi tasarım oturumunda kapanabilir. PRD onayı görsel tasarım, commit, yayın veya dağıtım izni vermez.
