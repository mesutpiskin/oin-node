
# Model kaynağı ve dağıtım kontrolü
Tarih: 2026-12-27. TES-19 sözleşmesi esas alınmıştır. Yayın yapılmaz.

| Alan | Doğrulanan yayıncı metadatası |
|---|---|
| Resmî yayıncı/depo | Qwen/Qwen2.5-1.5B-Instruct-GGUF |
| Sabit revizyon | 91cad51170dc346986eccefdc2dd33a9da36ead9 |
| Dosya / nicemleme | qwen2.5-1.5b-instruct-q4_k_m.gguf / Q4_K_M |
| Boyut | 1117320736 bayt |
| LFS SHA-256 | 6a1a2eb6d15622bf3c96857206351ba97e1af16c30d7a74ee38970e434e9407e |
| Lisans | Apache-2.0; sabit revizyondaki LICENSE HTTP 200 ile alındı |
| Bildirim | Copyright 2024 Alibaba Cloud; depo listesinde ayrı NOTICE bulunmuyor |

İndirme: https://huggingface.co/Qwen/Qwen2.5-1.5B-Instruct-GGUF/resolve/91cad51170dc346986eccefdc2dd33a9da36ead9/qwen2.5-1.5b-instruct-q4_k_m.gguf

Kanıtlar: evidence/qwen-source.json (resmî API yanıtı), evidence/LICENSE ve evidence/README.md (aynı sabit revizyon). API: https://huggingface.co/api/models/Qwen/Qwen2.5-1.5B-Instruct-GGUF?blobs=true
Model indirilmedi; yayıncı SHA değeri yerel dosya bütünlüğü veya gerçek çıkarım kanıtı değildir.

| Kontrol | Kabul / kanıt | Durum / sorumlu |
|---|---|---|
| Kaynak kartı | Yayıncı, revizyon, lisans, boyut, nicemleme, SHA ve sabit URL | Metadata doğrulandı / TES-22 |
| Dosya bütünlüğü | Tam indirme sonrası bayt ve SHA eşleşmesi; GGUF biçim kontrolü | Yapılmadı / TES-23 ve TES-24 |
| Edinim güvenliği | Geçici dosya, atomik kayıt; yanlış özet/biçim, kesinti, dolu diskte sıfır hatalı etkinleştirme; sağlam kopya korunur | Yapılmadı / TES-23 ve TES-24 |
| Yerel dosya | Referanssız dosyada uyarı ve açık onay; depo kodu çalıştırılmaz | Yapılmadı / TES-23 ve TES-24 |
| Model lisans paketi | Apache 2.0 metni ve mevcut telif/bildirimleri koru; değişiklik varsa belirt; modelin uygulamaya dahil edilmesi ile kullanıcı indirmesini kaydet | Kaynak incelendi; paket kontrol edilmedi |
| Diğer bileşenler | Tauri, llama.cpp, WebView ve bağımlılık sürümleri, lisansları ve üçüncü taraf bildirim envanteri | Paket oluşunca mimar ve QA |
| Windows | Çevrimdışı WebView2/MSI, paket bütünlüğü ve temiz kurulum | Yapılmadı |
| macOS | İmza, noter onayı, WKWebView, paket bütünlüğü | Yapılmadı |
| Ubuntu | WebKitGTK/deb bağımlılıkları, bütünlük ve çevrimdışı kurulum | Yapılmadı |
| Yayın | Bu görevde yayın yetkisi yok | Yayın yapılmadı |

Açık kararlar: minimum bellek/hız eşikleri ilk gerçek cihaz verisinden sonra belirlenecek. Denenmemiş satırlar destek beyanı oluşturmaz. Paket lisans envanteri tamamlanmadan dağıtım uygunluğu tamamlanmış sayılmaz.


# Cihaz kabul matrisi
TES-19 sözleşmesi, 2026-12-27. Bütün fiziksel cihaz testleri henüz yapılmadı. Aşağıdaki tablo test planıdır; sonuç veya destek iddiası değildir.

| Kimlik | Sistem | Bellek | İşlemci yolu | Kurulum | Sonuç |
|---|---|---|---|---|---|
| W8 | Windows 11 x64 | 8 GB | CPU | WebView2 çevrimdışı / MSI | Yapılmadı |
| W16 | Windows 11 x64 | 16 GB | CPU | WebView2 çevrimdışı / MSI | Yapılmadı |
| MC8 | macOS arm64 | 8 GB birleşik | CPU | WKWebView / imzalı noter onaylı paket | Yapılmadı |
| MC16 | macOS arm64 | 16 GB birleşik | CPU | WKWebView / imzalı noter onaylı paket | Yapılmadı |
| MM8 | macOS arm64 | 8 GB birleşik | Metal | Metal hatasında görünür CPU dönüşü | Yapılmadı |
| MM16 | macOS arm64 | 16 GB birleşik | Metal | Metal hatasında görünür CPU dönüşü | Yapılmadı |
| U8 | Ubuntu 24.04 x64 | 8 GB | CPU | WebKitGTK / deb | Yapılmadı |
| U16 | Ubuntu 24.04 x64 | 16 GB | CPU | WebKitGTK / deb | Yapılmadı |

## Her satırın zorunlu kabul kanıtı
- Temiz çevrimdışı kurulum ve yeniden açılış; model seç, yükle, akışlı sohbet, durdur, tekrar üret ve dosyayı koruyarak boşalt. API varsayılan kapalı; sohbet çalışırken dinleyici sayısı sıfır.
- 10 yükle/üret/iptal/boşalt döngüsünde sıfır geç parça ve yetim süreç. Yardımcı çökünce ana uygulama açık kalır; yeniden yükleme ve yetersiz bellekten kısa bağlam/küçük modelle dönüş çalışır.
- Edinim dışında sıfır dış DNS/bağlantı girişimi. Başarı, hata, iptal ve yeniden açılışta sentetik içerik/sır günlük, tanı, geçmiş ve kalıcı önbellekte sıfır eşleşme.
- Güvenli API denemesi TES-20 kapısına bağlıdır. Panel ve ayrı istemci gerçek modelle doğrulanmış GET 200, POST 200 ve boş olmayan choices[0].message.content alır. Sahte yanıt kanıtları ayrı tutulur.
- Eksik/yanlış/eski anahtar her iki uçta 401 ve sıfır model bilgisi; LAN/izinsiz Origin reddi; kapatınca üretim durur ve port bırakılır.
- GET boşta boş liste, hazır/meşgulken tek etkin kimlik. JSON ve SSE; sıralı delta.content, bitiş nedeni ve normal bitişte tek [DONE]. Kopma iptal; hata başarı olarak kapanmaz.
- Geçersiz alan/bağlam 400, yanlış model 404, ikinci üretim 429, motor hazır değil 503. Sessiz kırpma/otomatik indirme yok.
- Paket bütünlüğü, üçüncü taraf bildirimleri ve model dağıtım hakları kaydı satıra bağlanır.

## Ölçüm protokolü
Qwen dosya SHA ve motor revizyonu sabitlenir. Her raporda OS sürümü, cihaz/CPU/GPU, sürücü, toplam ve boş bellek, iş parçacığı, gerçek backend ve dönüş nedeni kaydedilir. Bağlam 2048; istem ve örnekleme ayarları önceden sabitlenip rapora eklenir. İstem/sır tanı günlüklerine yazılmaz.

Üç ayrı soğuk süreç açılışı ve beş sıcak istek ayrı örneklerle tutulur. Soğuk süreç açılışı işletim sistemi dosya önbelleğinin temizlendiği anlamına gelmez; önbellek koşulu kaydedilir. Yükleme başlangıcından hazır olana yükleme süresi; kabulden ilk içerik tokenına süre; ilk tokendan sonra üretilen token sayısı / süre; uygulama ve yardımcı tepe RAM/VRAM ölçülür. Birleşik bellek bir kez sayılır. Sayaç kapsamı ve örnekleme aralığı raporlanır.

| Satır/koşu | Yükleme ms | İlk token ms | Sonraki token/s | Tepe RAM/VRAM | Sonuç/hata |
|---|---|---|---|---|---|
| Her cihaz: C1–C3 (ayrı süreç) | Ölçülmedi | Ölçülmedi | Ölçülmedi | Ölçülmedi | Yapılmadı |
| Her cihaz: H1–H5 (sıcak) | Uygulanmaz | Ölçülmedi | Ölçülmedi | Ölçülmedi | Yapılmadı |

Her metrik için soğuk ve sıcak gruplarda medyan ve min–maks aralığı ayrı verilir. Başarısız koşular paydada kalır; hata ve eksik ölçüm açıkça işaretlenir. Minimum bellek ve hız eşikleri ilk cihaz verisine kadar açıktır; şu anda performans geçti/kaldı kararı verilmez.

TES-23 uygulama/motor ve paket kanıtını, TES-24 bağımsız QA gerçek model/platform ölçümlerini üretir. Bu belge testlerin yerine geçmez. CUDA ve Vulkan kapsam dışı adaylardır. Yayın yapılmaz.




# Entegrasyon teslimi

2026-12-27. Son yönlendirme 1b133080-c278-46fc-8639-9a6e3ee10f1a ile ortak klasöre kopyalama şartı kaldırıldı. Mevcut görev alanı ve görev belgesi teslim için kullanılır. Yayın yapılmadı.

Arşivi proje köküne açın; aşağıdaki göreli yolları koruyun. Kaynak kartındaki evidence/ yolları docs/ dizinine göredir.

| Göreli yol | Bayt | Yerel dosya SHA-256 |
|---|---|---|
| docs/model-source-and-distribution.md | 2670 | 7093d43947c02766b3520938b5636c7b18746adc864b788a125a5b4b212a862d |
| docs/device-acceptance-matrix.md | 4169 | ea3adbf9ea6efb7a5b86f36a2d02abafad7367db6ee5c92bbc2bdeba8e75c020 |
| docs/evidence/qwen-source.json | 8996 | ec315ffd6c90f089ec47c4033ff7d3bd7480cd5f6d8612898e828d072d637d4c |
| docs/evidence/LICENSE | 11343 | 832dd9e00a68dd83b3c3fb9f5588dad7dcf337a0db50f7d9483f310cd292e92e |
| docs/evidence/README.md | 4856 | 57c72d4010fb11a98fc8e62dc8ef112b23a7a7525b71e571ca978d35cb3b2eec |

Saklanan resmi API kanıtındaki sabit revizyon, dosya, boyut ve LFS SHA-256 kaynak kartıyla eşleşti. Apache 2.0 lisans metni mevcut. Sekiz cihaz satırı ve ölçüm protokolü TES-19 ile karşılaştırıldı. Önceki kaynak doğrulaması kullanıldı; yeniden indirme yapılmadı. Resmi kaynak URL’leri kaynak kartında ve evidence/README.md içinde bulunur.

Model indirilmedi; model bütünlüğü, gerçek çıkarım, fiziksel cihaz testleri ve paket dağıtım uygunluğu doğrulanmadı. Envanter özetleri dokümantasyon dosyalarına aittir. TES-23 motor/edinim/paket kanıtını, TES-24 bağımsız QA ölçümlerini üretir. API çalışmaları TES-20 kapısına bağlıdır. Minimum hız/bellek eşikleri ilk cihaz verisine kadar açıktır.

