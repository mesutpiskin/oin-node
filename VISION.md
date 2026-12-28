# Open Inference Network · Vizyon ve amaç

## Vizyon

Yapay zekâ modellerini kullanma imkânını daha fazla insana ulaştırmak için kişisel bilgisayarlarda ve sunucularda bulunan işlem gücünü, sahiplerinin izniyle paylaşılabilen bir inference ağına dönüştürmek.

## Amacımız

Donanım sahipleri kendi seçtikleri modelleri çalıştırabilsin, üretim ayarlarını kontrol edebilsin ve modellerini başkalarının uygulamalarına açabilsin. Güçlü bir GPU’ya veya yeterli bütçeye sahip olmayan araştırmacılar, akademisyenler ve topluluk projeleri de bu modellerden yararlanabilsin. Uzun vadede hem gönüllü katkıyı hem ücretli hizmeti desteklemek istiyoruz.

Bu aynı zamanda bir öğrenme projesi. Ürün sahibi teknik kararların ve deneylerin içinde olacak. Modelin nasıl yüklendiğini, bir istemin nasıl yanıta dönüştüğünü ve ayarların hız, bellek ve çıktı üzerindeki etkilerini gerçek cihazlarda birlikte inceleyeceğiz.

## İlk ürün · OIN Node

OIN Node, bilgisayara kurulabilen ve merkezi OIN hizmeti olmadan çalışabilen bir inference uygulamasıdır. İlk hedef Apple Silicon M serisi Mac’lerdir. LM Studio, yerel model yönetimi ve kullanım deneyimi için referanstır. Görsel tasarım henüz onaylanmadı.

İlk MVP’de kullanıcı şunları yapabilmeli.

1. Hugging Face’ten edindiği uyumlu bir modeli Mac’inde yükleyip yerel olarak çalıştırmak ve Apple GPU kullanımını gözlemlemek.
2. Ayrıntılı bir ekrandan model yükleme, bağlam ve yanıt üretme ayarlarını değiştirmek, etkilerini yerel sohbetle karşılaştırmak.
3. Seçtiği modeli standart bir HTTP API üzerinden yetkili uygulamalara açmak ve paylaşımı durdurmak. OpenAI ve Anthropic Messages (Claude) popüler sözleşme örnekleridir. İlk sürümün destekleyeceği uçlar henüz kesinleşmedi.

**İlk başarı ölçütü** — Evdeki Mac Mini modeli çalıştırırken başka bir cihazdaki sıradan bir web sunucusu API üzerinden gerçek yanıt alabilmeli. Tüketicinin OIN kurması veya modeli indirmesi gerekmemeli. Paylaşım kapatılınca uzak erişim sona ermeli ve yerel kullanım sürebilmeli.

## Sonraki ürün · Open Inference Network

İleride farklı bilgisayarlar ve sunucular OIN Node ile ağa katılabilecek. Proje sahibinin yönettiği merkezi ters vekil ve ara katman, yetkili kullanıcının isteğini uygun modele ve sağlayıcıya yönlendirecek. Erişim politikaları, kullanım ölçümü, ücretlendirme ve gönüllü kapasite tahsisi bu aşamada ele alınacak.

Örneğin bir Mac Mini ve NVIDIA GPU’lu bir bilgisayar bağımsız modeller sunabilecek. Havuz, bu cihazların sunduğu inference kapasitesini bir araya getirecek. Başlangıçta her istek tek bir cihazda çalışacak. Cihazlar arasında model bölme, bellek birleştirme ve uzaktan genel amaçlı kod çalıştırma ilk MVP kapsamı dışında.

## Karar sınırları

İlk odak Mac istemcisi ve doğrudan API erişimi. Merkezi altyapı, ödeme, diğer işletim sistemleri ve çok cihazlı paralel işlem sonraki aşamalara ait. Ağ erişiminin ilk kapsamı, API uyumluluk düzeyi, UI tasarımı, teknoloji tercihleri ve sürüm takvimi ayrıca kararlaştırılacak. Ürün sahibi tasarımı görüp onaylamadan UI uygulanmayacak.
