# OIN Node · Teknik denetim

28 Aralık 2026 · Onay bekleyen inceleme ve plan

**Kararım** — Yerel CPU prototipi geliştirmeye temel olabilir. Ürün kabulü için engeller var. Özellikle API ekranı çalışmayan bir hizmeti sunuyor, indirme iptali UI’dan erişilemiyor ve hata sonrası ekran gerçek durumdan kopabiliyor.

## İnceleme sınırı

İncelenen belge [PROJECT_HANDOFF.md](paper-clip-exports/PROJECT_HANDOFF.md). Aşağıdaki kod yollarının kökü [Local-Inference-Client](paper-clip-exports/Local-Inference-Client/). Yeni kanıtlar [audit-evidence](audit-evidence/) altında. Kaynaktaki evidence/ önceki çalışmalara ait.

- Git üst dizini yok. Dal, HEAD, uzak depo ve değişiklik geçmişi belirlenemedi. .gitignore dahil 87 dosya saydım. [Dosya özetleri](audit-evidence/source.sha256) bu kesiti tanımlar. İki TES-23 arşiv girdisi bulunmadığından §3’teki arşiv özetleriyle eşitlik kurulamaz. Paperclip görev durumları, durdurma zamanı, kota, son ekler ve canlı klasörle eşitlik koddan çıkarılamaz.
- §1 ve §5–9’daki ürün hedefleri ve platformlar onaya açık. Bu kesitte yerel istemci var. Ağ katılımı, dağıtık iş, ödeme veya eğitim için uygulama görmedim. Bunları eksik MVP işi olarak saymadım.
- TES-1–18 için bağlantı dizini var, araştırma belgeleri ve pilot sonuçları bu teslimde yok. TES-19/23/24 durumları bağımsız doğrulanamadı. docs/qa-handoff.md ve docs/received-acceptance.md birer plan. qa/ ve bağımsız ürün kabul raporu yok.

## Yeni build ve test kanıtları

**P0 · src-tauri/icons/icon.png eksik.** macOS 27.3.1 arm64 üzerinde Command Line Tools SDK erişilebilir. Önceki SDK hatası tekrarlanmadı. Yardımcı hazırken [teslim derlemesi](audit-evidence/desktop.txt) src-tauri/src/main.rs:209 generate_context! içinde durdu. Yalnız geçici kopyada ico 0.6.0 testlerinden litexl32x32.png beklenen adla eklenince [tanısal debug build](audit-evidence/diagnostic.txt) geçti. Simge projeye eklenmedi. Uygulama açılmadı, WebView ve paket denenmedi.

Node 24.22.3 varsayılan OpenSSL ile çalıştı. Cargo başlangıçta yoktu. Rust 1.101.0 minimal + Clippy, CARGO_HOME, RUSTUP_HOME ve target geçici dizinde hazırlandı. Kaynak kopyasında çalıştım. Son kontrolde 87/87 kaynak özeti aynı. [Çıkış kodları](audit-evidence/results.txt) ve günlüklerde geçici yollar kısaltıldı.

| Komut veya deney | Sonuç |
|---|---|
| node --test ui/*.test.mjs | [10 geçti](audit-evidence/ui.txt) |
| cargo test --locked --manifest-path native/Cargo.toml | [8 geçti, 4 ignored](audit-evidence/native.txt) |
| cargo clippy --locked --manifest-path native/Cargo.toml --all-targets -- -D warnings | [Geçti](audit-evidence/lint.txt) |
| cargo test --locked --manifest-path secure/Cargo.toml | [5 geçti](audit-evidence/secure.txt) |
| bash scripts/prepare-helper-macos.sh | [İlk denemede dylib yok](audit-evidence/helper.txt). §3 kaynak commit’i 7b923e60af99239b876f33c192b736623ab573cf ve [b13368](audit-evidence/asset.txt) hazırlandıktan sonra çıkış 0. |
| real_acquisition --ignored | [1 geçti](audit-evidence/download.txt), gerçek indirme ve kayıt. Önceden iptal varsayılan 8’e dahil. |
| real_engine --ignored --nocapture --test-threads=1 | [2 geçti](audit-evidence/real_engine.txt). [Qwen](audit-evidence/model.txt) 1117320736 bayt. Sıra ve boş olmayan UTF-8 kontrol ediliyor. Yanıt doğruluğu ölçülmüyor. 10 döngü ilk parçadan sonra terminate çağırıyor. |
| real_backend --ignored --nocapture --test-threads=1 | [1 geçti](audit-evidence/real_backend.txt). native/tests/real_backend.rs:44–58 tek iptal sonrası 300 ms sayaç ve API bayrağı kontrolü. |
| cargo build --locked --manifest-path src-tauri/Cargo.toml | Teslim 101, geçici simgeli tanı 0. |

Dört ignored testi Cargo’nun oluşturduğu test ikililerinden doğrudan çalıştırdım. Model ve llama.cpp ikili arşivinin özetleri §3 ile eşleşti. LIC_TEST_HELPER dist/engine/inference-helper yoluna ayarlandı. Diğer iki motor testi için dist/engine içeriğini geçici .tools dizinine de kopyaladım. engine.rs:87–91 kill/wait sonuçlarını yok sayıyor. next:175–178 sonlandırma bayrağıyla erken dönüyor. Günlükteki cancel_reaped=true bağımsız OS süreç sayımı değil. API bayrağı da port ölçümü sağlamaz.

Toplam 27 farklı test geçti. Önceki evidence/native-tests.txt, acquisition-tests.txt, real-native-final.txt ve relocated-helper-test.txt sayılarıyla uyumlu. Eski koşular ve tekrarlar eklenmedi.

## Kod ve devir karşılaştırması

| İddia | İnceleme sonucu ve dayanak |
|---|---|
| §2,6 Tauri ve IPC | src-tauri/src/main.rs:17–109,134–209 pencere, dosya seçici ve gerçek Backend çağrılarını içeriyor. tauri.conf.json, capabilities/main.json ve permissions/client.toml CSP ve izinleri tanımlıyor. Komut adları build.rs, izinler ve handler listesinde tekrar ediyor. Çalışma anı izolasyonu ölçülmedi. |
| TES-21 ekranları | ui/app.js:14–25 tek DOM görünümünde akışları kuruyor. 01–04 köprüye bağlı, 05–06 kısmen erişilemeyen arayüz, 07 açıklama, 08 kısmi ölçüm. ui/*.test.mjs durum ve kontrol yardımcılarını sınar. Gerçek WebView, diyalog ve IPC kabulü eksik. |
| TES-22 kaynak ve kapasite | native/src/acquisition.rs:9–16 tek sabit Qwen girdisi içeriyor. Yayıncı, lisans ve revizyon metadatası var. Lisans hakları ayrıca doğrulanmadı. docs/received-acceptance.md:41–48 sekiz cihaz satırını yapılmadı olarak işaretliyor. |
| TES-23 edinim | acquisition.rs:22–122 HTTPS hedef listesi, boyut ve SHA kontrolü uygular. registry.rs:36–120 geçici dosya, sync ve aynı dizinde hard link ile mevcut dosyayı ezmeden kayıt yapar. 24 bayt, GGUF imzası ve v3 yeterli. native/tests/lifecycle.rs:40–58 içindeki sahte başlık kayıt olabiliyor. Motor ayrıştırması yüklemede. |
| TES-23 motor | native/src/engine.rs:87–155,175–204 salt okunur açılan dosyayı fd 3 ile taşır, borular ve sınırlı kuyruk kullanır. engine/helper.cpp:32–69 CPU, dört iş parçacığı, greedy ve 64 token. backend.rs:340–389 Qwen ChatML, 256 mesaj ve 60000 bayt kontrolü. Başka GGUF şablonları için uyumluluk kanıtı yok. Süreç ayrımı OS düzeyinde dosya/ağ kısıtı sağlamıyor. |
| §6 oturum | native/src/session.rs:40–114 ve backend.rs:391–521 tek bilet, sıra kontrolü, iptal ve kapanış uyguluyor. İptal motoru öldürüp bekliyor ve modeli error yapıyor. Tekrar yükleme gerekiyor. native/tests/backend.rs yalnız birkaç eski komutu, lifecycle.rs modellenmiş sırayı sınar. Tüm komutlarda gerçek bekleme yarışları ve sıfır yan etki kanıtlanmadı. |
| TES-20 HTTPS | secure/src/lib.rs:22–130 ayrı loopback TLS deneyi. GET synthetic, POST synthetic response, istemci synthetic input kullanıyor. secure/tests/receiver.rs:91 ve session.rs:3 iki ayrı 10 döngü içeriyor. §4’teki evidence/secure-recheck.txt yok. secure/brew-test-results.txt:31,41 ve docs/received-d-evidence.md eski kanıtlar. |
| §7 platform | src-tauri/src/main.rs:2–5 Unix dışında derlemeyi durduruyor. engine.rs:102 Unix fd kullanıyor. scripts/prepare-helper-macos.sh macOS dylib adlarına bağlı. Metal kitaplığı kopyalanıyor ama CPU seçili. Linux teslim betiği yok. bundle.active kapalı. evidence/tauri-check.txt:409 eski Foundation hatası. |

### Bağımlılıklar

Üç bağımsız Cargo.toml ve kilit dosyası var. native serde/JSON, sha2, libc, macOS mach2 ve blocking reqwest 0.12.28 kullanıyor. src-tauri Tauri 2.13.1, rfd 0.15.4 ve yerel native paketine bağlı. Kilidinde reqwest 0.13.5 de var. secure bağımsız Tokio 1.55.0, rustls 0.23.49, rcgen, rand ve async reqwest deneyi. Üründe secure bağımlılığı yok. UI doğrudan HTML/CSS/ES modülleri. C++17 ve llama.cpp Cargo dışında hazırlanıyor. Betik özetleri kendi doğrulamıyor. Sürüm ve lisans envanteri eksik. Bu denetim bir bağımlılık güvenlik taraması içermiyor.

## Bulgular ve tekrar koşulları

**P0 · İndirme iptali kullanıcıya kapalı.** ui/app.js:8,10,16 içindeki ortak pending, model_download tamamlanana kadar bütün yardımcı düğmeleri kapatıyor. İptal de aynı action üzerinden geçiyor ve erken dönüyor. main.rs:144–157 indirmeyi bekliyor. Native tarafta ayrıca acquisition.rs:56–94 içindeki bloklayan okuma sırasında bayrak kontrol edilemiyor. Toplam zaman aşımı 600 saniye. real_acquisition.rs:7–16 ağdan önce iptali test ediyor. Canlı kesinti kapsam dışı kalmış.

**P0 · Hata sonrası iki kalıcı UI tutarsızlığı.** ui/state.mjs:2–8 eşit revizyonu yok sayıyor. [Durum deneyi](audit-evidence/probe.txt) gerçek snapshot fonksiyonunu sentetik girdilerle çalıştırdı.

1. ui/app.js:18 gönderimden önce busy ve boş asistan mesajı ekliyor. Örneğin kullanıcı metni `<|` içerirse backend.rs:348–375 bileti başlatmadan reddediyor. Yenileme aynı revizyonla geliyor. Ekranda busy=true ve sunucuda bulunmayan istek kalıyor. İptal de bu kimliği bulamaz.
2. backend.rs:263–305 yükleme başında set_ready ile revizyon artırıyor. Hata dalında artırmadan error yayımlıyor. Önce loading alan ekran error ve yenileme sonucunu atlıyor. Yükleme öncesi önceki motor da bırakılmış oluyor.

**P0 · Ürün API’si eksik.** main.rs:111–133 açma, deneme ve istemci seçmeye UNAVAILABLE döndürüyor. Kapatma yalnız nesli kontrol edip başarı dönüyor. backend.rs:103–108 enabled=false. ui/app.js:19 düğmesi mevcut, maske sabit. Gerçek modele bağlı GET/POST, doğrulanmış dış istemci aktarımı, canlı oturum iptali, SSE, hata sözleşmesi ve ortak üretim kilidiyle API entegrasyonu yok. Deneydeki elle HTTP ayrıştırma ve sabit yanıtlar kabul yerine kullanılamaz.

**P1 · Hata ayrımı ve yeniden deneme.** engine/helper.cpp:41,48 bellek ve bağlam hatalarını ayırıyor. engine.rs:149–155 ve backend.rs:279–284,441–468 yükleme hatalarını ENGINE_CRASH, üretimde op 6’yı UNAVAILABLE yapıyor. ui/state.mjs:11 kullanıcıyı köprü hatasına yönlendiriyor. ui/app.js:17–18 düzenlenen bağlamı etkin modelden ayrı tutmuyor. Yeniden dene metni taslağa alıyor, eski turu tutuyor. Yeniden gönderince kesilmiş tur da geçmişe giriyor.

**P1 · Disk ve eşzamanlılık.** acquisition.rs:85–122 indirilen dosyayı registry.rs:36–94 ile yeniden kopyalıyor. 1.117.320.736 baytlık model için ilk edinimde iki geçici kopya yaklaşık 2,08 GiB tutabilir. backend.rs:279–285 her yüklemede tekrar tam kopya alıyor. Evreleme hatalarının tamamını HASH_MISMATCH yapıyor. registry.rs:97–120 mevcut hedefi yeniden özetlerken backend.rs:165–189,222–242 ana kilidi tutuyor. Büyük dosyada diğer komutlar ve token teslimi bekleyebilir. Drop normal dönüşü temizliyor. Zorla kapanış sonrası .partial temizliği görünmüyor.

**P1 · Durum ve ölçüm doğruluğu.** backend.rs:62–74,103–135,200–207,291–320,454–460 dizindeki dosyaları adına göre listeliyor. Adlar Yerel GGUF, durum registered, seçimde trustedDigest daima false. Yerel onay gerçek, UI’daki otomatik güven dalı erişilemez. Bellek tahmini dosya + bağlam × 32768 + 512 MiB. capacity.rs macOS dışında None. Boşaltmada önceki CPU ve ölçümler temizlenmiyor. peakMemoryBytes ve fallbackReason üretilmiyor. ui/app.js:20 gizlilik beyanı için trafik, günlük ve disk gözlemi yok.

**P1 · Bakım ve test boşlukları.** ui/app.js:13–25 ekran kurma, olay ve iş kuralları aynı uzun satırlarda. Her token tüm mesaj ağacını yeniliyor. backend.rs:466–474 ve ui/app.js:25 hata olayında nesil veya istek filtresi yok. Testler eski hata teslimini dışlamıyor. README.md:39–47 betiğin çıktısını iki testin sabit .tools yoluna taşımıyor. Üç ayrı kilit ve elle tekrarlanan IPC adlarının tutarlılığını sürekli sınayan CI dosyası yok.

**Ek deney.** [JSDOM 31.3.0 senaryosu](audit-evidence/dom.mjs.txt) gerçek ui/app.js ve index.html ile sahte IPC kullanıyor. Geçici kopyada dosyayı dom.mjs olarak çalıştırdım. [Çağrı kaydı](audit-evidence/dom.txt) iptalin disabled olduğunu, download_cancel gönderilmediğini ve ret sonrası sunucu boşken Gönder’in kapalı kaldığını gösteriyor. Bu bağımsız deney mevcut test toplamına dahil değil.

## Onaya sunulan aşamalar

Bu sıra öneridir. §8’deki API ve cihaz kapsamını karar verilene kadar koşullu tutuyorum. Önce kullanıcıyı kilitleyen hataları gidermek ve mevcut testleri yeniden üretilebilir kılmak daha az bağımlılık gerektiriyor.

| Sıra | Kapsam ve bağımlılık | Geçiş ölçütü |
|---|---|---|
| P0 M0 | Kaynağı ve ilk hedefi kesinleştir | Esas alınan kesit veya Git revizyonu kayıtlı. Temiz dizinde sabit girdilerle tek yardımcı yolu üzerinden build ve mevcut testler geçiyor. |
| P0 M1 | M0 sonrası sohbet ve oturum | İki revizyon deneyi doğru duruma dönüyor. Retten sonra mesaj düzeltip göndermek mümkün. Eski komutlar bekleme öncesi/sonrası STALE_SESSION döndürüyor ve yeni oturum değişmiyor. 10 gerçek döngüde geç token ve OS düzeyinde yetim süreç sayısı sıfır. |
| P0 M2 | M0 sonrası edinim ve kurtarma, M1 ile paralel yapılabilir | UI üzerinden canlı iptal native komuta ulaşıyor. Durmuş bağlantı, kesinti, disk doluluğu, bozuk GGUF ve yanlış özette hatalı etkinleştirme yok. Sağlam kopya korunuyor, geçici dosya kalmıyor. Bellek ve bağlam hatasından yeniden başlatmadan dönülüyor. |
| P0 M3 | M1 + M2 sonrası ilk masaüstü | Seçilen hedefte temiz kurulum ve gerçek WebView ile edin, yükle, sor, boş olmayan yanıt al, durdur, yeniden dene ve boşalt. Çevrimdışı açılışta tekrar çalışır. Yardımcı çökünce pencere açık kalır. API kapalıyken uygulamaya ait dinleyici yok. |
| Koşullu P0 M4 | API ilk kapsamdaysa M1 sonrası, M3 ile birlikte kabul | Panel ve ayrı istemcide aynı gerçek modelle GET/POST 200. Boşta boş liste. Yanlış kimlik, değişen dinleyici ve yönlendirmede yanlış hedefe sıfır sır/gövde. Dolu portta açılmaz. §6’daki 400/401/404/429/503 ve JSON/SSE sırası, tek normal [DONE], kopma/kapama iptali, port ve eski yetki testleri geçer. |
| P0 M5 | M3 ve seçilmişse M4 sonrası bağımsız kabul | Onaylı platformlarda çevrimdışı paket, klavye/odak/zoom, lisans ve bütünlük raporu. Edinim harici dış trafik sıfır. Sentetik içerik ve sır taramasında sıfır kalıcı eşleşme. §8 önerisine göre cihaz başına 3 soğuk ve 5 sıcak ölçüm, medyan ve aralık. Eşikler kararlaştırılmadan performans desteği ilan edilmez. |

### Açık kararlar

1. Bu dışa aktarım esas kaynak mı, daha güncel Git kopyası var mı?
2. İlk kabul macOS arm64 CPU masaüstü mü, Terminal ara teslimi veya başka platformlar ilk aşamada gerekli mi?
3. İlk MVP çevrimdışı sohbetle kabul edilebilir mi, yoksa panel ve dış istemcili HTTPS API zorunlu mu?
4. İlk model desteği sabit Qwen ile mi sınırlı, başka GGUF aileleri de kabul kapsamında mı? Bellek ve hız için belirlenmiş eşikler var mı?
