# D — Rust güvenli oturum denemesi

Durum (2026-12-28): dar D denemesinin gerçek macOS testleri geçti. Beş entegrasyon testi içinde iki ayrı 10 döngü vardır. Bu sonuç tam ürün güvenlik sözleşmesinin tamamlandığı veya ürün API'sinin açılabileceği anlamına gelmez; aşağıdaki entegrasyon eksikleri korunur. Yayın yapılmadı. Sentetik model listesi ve sabit JSON yanıtı kullanılır; model/GPU/UI testi değildir.

## Güncel doğrulama — 2026-12-28

macOS arm64 27.3.1 üzerinde mevcut kaynaklar derlendi ve ayrı istemci dahil gerçek süreçler çalıştırıldı. `brew-test-results.txt` beş testin tamamının geçtiğini gösterir. `ten_cycles_and_negative_cases` içinde 10 aç/kapat ve GET/POST döngüsü; `ten_cycles_zero_http_to_wrong_receiver` içinde 10 dinleyici değiştirme/yönlendirme döngüsü geçti. Yanlış sertifika ve GET sonrası değişen alıcıda, ayrıca 307 hedefinde çözülen HTTP baytı sıfırdır. Eksik/yanlış/eski Bearer, Origin, dolu port, close/Drop, ayrı anonim boru ve bozuk/büyük boru girdisi kontrolleri geçti. Fmt ve Clippy `--all-targets -- -D warnings` geçti (`brew-fmt-results.txt`, `brew-clippy-results.txt`). Aşağıdaki 2026-12-27 kayıtları tarihsel denemelerdir; çalışmayan test durumlarını bu güncel sonuç geçersiz kılar.

Önceki `-liconv` engeli, Homebrew resmi formula API'sinin arm64_sequoia libiconv 1.19.1 bottle paketiyle çözüldü. URL: https://ghcr.io/v2/homebrew/core/libiconv/blobs/sha256:5ca919781f43941f0f3c625abd01f858a0e7e381c0f369a60f564391083d5aa2 . İndirilen arşivin SHA-256 değeri bu özetle eşleşti; bağımsız imza doğrulaması yapılmadı. Yalnız arşivdeki gerçek statik `libiconv.a` çalışma alanındaki `.tools/darwin-libs/` içine kopyalandı. Stub, eksik sembolü yok sayma veya sistem ayarı değişikliği kullanılmadı. Formula metadata `.tools/libiconv-formula.json` içinde. Paket lisans dosyaları çıkarılan bottle içinde korunur; test çıktısına üçüncü taraf kitaplık gömülüdür ve yayın yapılmaz.

Yeniden üretim: mevcut Rust/Zig araçlarını hazırla, doğrulanmış bottle'ı `.tools/libiconv-bottle/` içine aç, `libiconv/1.19.1/lib/libiconv.a` dosyasını `.tools/darwin-libs/libiconv.a` konumuna kopyala. Sonra görev kökünde `source secure/tooling/lld-env.sh` ve yukarıdaki fmt/clippy/test komutlarını `--offline` ile çalıştır. Normal SDK'lı makinede bu alternatif bağlama ortamı gerekmez. xcrun SDK bulma uyarısı sürer; bu deneyin çalışmasına engel olmadı. Tam Apple SDK masaüstü derlemesi, Windows ve Linux doğrulanmadı.

D sonucu yalnız bu sentetik oturum denemesini doğrular. Açık SPKI özeti, canlı oturum iptali/yenileme yarışları, olgun ürün HTTP katmanı ve gizlilik/ağ denetimi aşağıdaki gibi açık kalır. Ürün API'si başlatılmadı. Bu eksikler tamamlanmadan ürün güvenlik kapısı açılmamalıdır.

## Çalıştırma
Rust ve platformun C derleyicisi/SDK/bağlayıcısı gerekir. Bu macOS arm64 çalışma alanında resmi static.rust-lang.org dağıtımından Rust stable 1.101.0, rustfmt ve Clippy yalnız `.tools` içine kuruldu. Sistem ayarları değiştirilmedi.

Görev kökünden:
```sh
export RUSTUP_HOME="$PWD/.tools/rustup"
export CARGO_HOME="$PWD/.tools/cargo"
.tools/cargo/bin/cargo fmt --manifest-path secure/Cargo.toml --check
.tools/cargo/bin/cargo clippy --locked --manifest-path secure/Cargo.toml --all-targets -- -D warnings
.tools/cargo/bin/cargo test --locked --manifest-path secure/Cargo.toml
```
Başka makinede standart Rust kurulumu ile aynı komutların `cargo` bölümünü kullan. Cargo.lock korunmalı. İlk bağımlılık ediniminden sonra `--offline` eklenebilir. Testler loopback üzerinde geçici dinleyiciler açar; ürün dinleyicisi başlatılmaz.

## Bileşenler ve entegrasyon sınırı
- `src/lib.rs`: tekrar kullanılabilir sentetik Session/Grant, IPv4 loopback portunu önce bağlar; sonra oturuma özel rcgen sertifikası ve 256 bit rastgele Bearer üretir. rustls HTTPS, 3 saniyelik bağlantı süresi, 8192 bayt başlık sınırı, Host/Origin kontrolü. Drop ve close dinleyiciyi kapatır.
- `src/bin/client.rs`: güvenilir ebeveynin anonim stdin borusundan en fazla 16384 bayt Grant alır. GET/POST durumlarını yazar; hatalar genel mesajdır. Sırlar argv/env/pano veya diske konmaz. Süreç seçimi ve boru güvenilir ebeveynin sorumluluğudur.
- İstemci yalnız Grant sertifikasına güvenir; sistem kökleri, proxy, yönlendirme, erken veri, otomatik tekrar ve boş bağlantı havuzu kapalıdır. Sayısal IPv4 hedef kullanılır. Her call yeni istemci/TLS bağlantısı kurar.
- İstemciyi seçen süreç Grant'i yalnız mevcut canlı oturum için vermeli. D başarısı kanıtlanmadan ürün koduna bağlanmamalı.

## Hazırlanan kontroller
| Test | Beklenen sonuç | Gerçek çalıştırma |
|---|---|---|
| session: 10 aç/kapat döngüsü | Her döngü GET/POST 200 | Geçti (2026-12-28) |
| Eksik/yanlış Bearer, Origin, dolu port | 401/403, ikinci bind başarısız | Geçti (2026-12-28) |
| Eski sertifika / eski Bearer | TLS reddi / 401 | Geçti (2026-12-28) |
| receiver: 10 döngü GET sonrası dinleyici değişimi | Eski Grant GET/POST başarısız, alıcıda 0 çözülen HTTP baytı | Geçti (2026-12-28) |
| receiver: yanlış sertifika | İstek başarısız, alıcıda 0 çözülen HTTP baytı | Geçti (2026-12-28) |
| receiver: GET/POST 307 yönlendirmesi | 307 döner, hedefte 0 HTTP baytı | Geçti (2026-12-28) |
| Ayrı istemci anonim borusu | Yalnız iki 200 satırı | Geçti (2026-12-28) |
| close / Drop | Eski hedef GET/POST başarısız | Geçti (2026-12-28) |
| Bozuk / aşırı büyük boru girdisi | Genel hata, içerik çıktısı yok | Geçti (2026-12-28) |

Alıcı testi TLS sonrası okunan uygulama baytlarını sayar; sıfır değer anahtar ve gövdenin de sıfır olduğunu sınar. TLS el sıkışma trafiğini sıfır saymaz. Test kaynaklarının varlığı, çalışmış kanıt değildir.

## Gerçek sonuçlar — 2026-12-27, macOS arm64
- Resmi çalışma alanı rustfmt/Clippy kurulumu tamamlandı (`tooling-results.txt`).
- `cargo fmt --check`: geçti; boş `fmt-results.txt`, çıkış 0. Rust sözdizimi/biçimi kontrolüdür; tip doğrulaması değildir.
- `cargo metadata --locked --offline --no-deps`: geçti; manifest hedefleri okunabildi.
- `cargo clippy --locked --offline --all-targets -- -D warnings`: ortam engeli; uygulama için statik analiz sonucu yok (`clippy-results.txt`).
- `cargo test --locked --offline`: ortam engeli; testler başlamadı (`test-results.txt`).
- Engel: `xcrun: invalid active developer path (/Library/Developer/CommandLineTools)`; bağımlılık build script'i cc ile bağlanamıyor. Sistem bileşeni kurulmadı.
- Windows ve Linux çalıştırılmadı. Yanlış hedefe sıfır sır/gövde henüz kanıtlanmadı.

## Kalan güvenlik işleri ve kararlar
Olgun rustls/reqwest/rcgen kullanılır; özel kriptografi yok. Bu dar deneyde manuel HTTP başlık ayrıştırıcısı yalnız sentetik uçlar içindir. POST gövdesi okunmaz/şeması doğrulanmaz. Ürün entegrasyonundan önce olgun HTTP ayrıştırıcısı, gövde/eşzamanlılık sınırları ve sabit zamanlı Bearer karşılaştırması gerekir.

Tek sertifika güven kökü olarak kullanılır; sözleşmedeki ayrıca açık SPKI özeti eşlemesi henüz yok. Grant, iptal edilebilir canlı oturum tanıtıcısı değildir. Anahtar yenileme, eşzamanlı iptal/çökme yarışları, günlük/önbellek ve ağ kaydı denetimi tamamlanmalı. HTTP yanıtının başlık/gövde ayrıntıları için ürün sözleşmesi D'den geniştir.

Sonraki adım: ürün entegrasyonunda açık SPKI ve canlı iptal sözleşmesini tamamla; ürün güvenlik kapısı bu ek koşullar doğrulanana kadar kapalı kalır. Araç kurulumu sorusu kullanıcı tarafından yanıtlanmıştır; dar D testleri için bağlama engeli artık yoktur. Süreç ayrımı ele geçirilmiş işletim sistemine karşı koruma sağlamaz; genel harici istemciler güven sözleşmesini kendiliğinden karşılamaz.

## Zig denemesi — 2026-12-27
Resmi https://ziglang.org/download/index.json içindeki 0.15.2 aarch64-macos dağıtımı
https://ziglang.org/download/0.15.2/zig-aarch64-macos-0.15.2.tar.xz adresinden çalışma alanına alındı.
SHA-256: 3cc2bab367e185cdfb27501c4b30b1b0653c28d9f73df8dc91488e66ece5fa6b.
Arşivin özeti resmi HTTPS diziniyle karşılaştırıldı ve eşleşti; ayrı imza doğrulaması yapılmadı.
Zig version: 0.15.2. Sistem ayarı değiştirilmedi.

CC ve Rust hedef bağlayıcısı .tools/zig-cc, AR .tools/zig-ar olarak seçildi.
Sarmalayıcı arm64-apple-macosx hedefini aarch64-macos olarak çevirir;
Rust -arch arm64 girdisini Zig'in yerel arm64 hedefi için kaldırır.
TMPDIR ve Zig önbellekleri çalışma alanındadır.
Sarmalayıcı kopyaları tooling/ altında; çalıştırmak için Zig diziniyle aynı .tools dizinine koy.

İlk mimari adı ve geçici dizin hataları giderildi. ring C/assembly nesneleri ve
libring_core arşivi Zig ile üretildi; Apple SDK bu adımda gerekmedi.
Clippy ve cargo test bağımlılık proc-macro bağlamasında durdu:
error: unsupported linker arg: -exported_symbols_list.
Sembol görünürlüğü seçeneği kaldırılmadı. Tam çıktılar zig-clippy-results.txt
ve zig-test-results.txt içinde. Her iki komutun çıkışı 101; uygulama analizi
ve 10 döngülük testler başlamadı. Bu sonuç güvenlik testi başarısızlığı değil,
araç uyumluluğu nedeniyle çalıştırılamamadır.

Yeniden üretim: önce yukarıdaki Rust ortam değişkenlerine ek olarak
TMPDIR=$PWD/.tools/tmp, ZIG_GLOBAL_CACHE_DIR=$PWD/.tools/zig-cache,
ZIG_LOCAL_CACHE_DIR=$PWD/.tools/zig-cache/local, CC=$PWD/.tools/zig-cc,
AR=$PWD/.tools/zig-ar ve CARGO_TARGET_AARCH64_APPLE_DARWIN_LINKER=$PWD/.tools/zig-cc
değerlerini export et; aynı Clippy/test komutlarını --offline ile çalıştır.

Apple SDK kullanan ürün masaüstü entegrasyonu ve standart Apple bağlayıcısıyla
testler ayrıca doğrulanmadı. Zig, mevcut derleyici/SDK erişim engelini tamamen
çözmedi. Kullanılabilir ve uyumlu macOS bağlama ortamı gerekir; yeniden kurulum
istenmedi. Eski kaynak arşivi korunur. API kapısı kapalı, yayın yok.

## rust-lld inceleme devamı — 2026-12-27
Önceki `-exported_symbols_list` engeli dar proc-macro denemesinde aşıldı.
Rust dağıtımındaki rust-lld `-flavor darwin -help` bu seçeneği destekliyor.
Stable rustc için `-C linker-flavor=ld64.lld` kullanıldı (`darwin-lld` adı unstable).
Zig dağıtımının libSystem.tbd dosyası ve yalnız çalışma alanındaki libc.tbd/libm.tbd
sembolik takma adlarıyla proc-macro bağlandı; consumer.rs bunu yükleyip metadata
üretti (çıkış 0). Bunlar tam Apple SDK yerine geçmez.

Uygulama ilk kez tip kontrolüne ulaştı. ServerConfig açık ring provider ile kuruldu;
ring'in PQ desteği uyarısı bu deney için yerel ve açıklamalı allow ile sınırlandı.
Reqwest'in yalnız HTTP/3 için sunduğu tls_early_data çağrısı kaldırıldı; HTTP/3
özelliği kapalı ve kullanılan rustls yolunda early data varsayılan kapalı.
`cargo clippy --locked --offline --all-targets -- -D warnings` geçti.

Test bağlaması önce Zig'in UBSan runtime sembollerinde durdu. Normal,
sanitizer içermeyen C derlemesi için CFLAGS=-fno-sanitize=undefined ile tekrarlandı;
sanitizer doğrulaması iddia edilmez. Son somut engel:
`rust-lld: error: library not found for -liconv`.
10 döngü ve negatif senaryolar başlamadı; güvenlik sonucu yok.
Apple xcrun/SDK erişim sorunu sürüyor; yeniden kurulum gerekliliği çıkarılmadı.
libiconv için sahte stub veya sembol çözümünü atlayan seçenek kullanılmadı.

Yeniden üretim: .tools/darwin-libs içinde libc.tbd ve libm.tbd dosyalarını
../zig-aarch64-macos-0.15.2/lib/libc/darwin/libSystem.tbd hedefine symlink yap;
görev kökünde `source secure/tooling/lld-env.sh`, sonra yukarıdaki cargo komutları.
Kanıtlar: lld-help.txt, lld-probe-results.txt, lld-probe-load-results.txt,
lld-clippy-results.txt ve lld-test-results.txt. Proc-macro kaynakları tooling/lld-probe/.
Windows/Linux ve Apple SDK masaüstü kontrolleri çalışmadı. Ürün API kapalı; yayın yok.
Önceki kaynak arşivi tarihsel sürümdür; yeni arşiv ayrıca teslim edilir.
