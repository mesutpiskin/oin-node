# Local Inference Client — TES-23

2026-12-28: Çalışan Rust yerel çekirdek ve ayrı C++ CPU yardımcı prototipi. Qwen ile gerçek akış, iptal ve edinim testleri geçti. **MVP tamamlanmadı.** Tauri kaynak köprüsü mevcut; masaüstü derlemesi ve gerçek WebView testi Apple SDK eksikliği yüzünden doğrulanmadı. Ürün API her zaman kapalıdır. Yayın yapılmadı.

## Dizinler

- `native/`: oturum nesli/üretim kilidi, anonim boru protokolü, yardımcı yaşam döngüsü, model kopyalama ve katalog edinimi; kaynak ve testler.
- `engine/helper.cpp`: llama.cpp C ABI kullanan ayrı C++ süreç; salt okunur model fd 3, anonim stdin/stdout; CPU ve greedy örnekleme.
- `src-tauri/`: adlandırılmış komutlar, camelCase argümanlar, dar capability, paket içi CSP ve ephemeral WebView yapılandırması. Tam derleme henüz doğrulanmadı.
- `ui/`: TES-21 kaynakları ve 10 sentetik test.
- `secure/`: TES-20 dar, sentetik HTTPS denemesi. Ürün sunucusu değildir; ürün köprüsüne bağlanmaz.
- `docs/`: alınan kabul/D belgeleri, güncel QA teslim notları.
- `evidence/`: bu görevde alınan sonuçlar. `secure/` içindeki eski çıktılar kendi README kronolojisine aittir.

## Doğrulanan sürümler ve model

Model: `Qwen/Qwen2.5-1.5B-Instruct-GGUF`, revizyon `91cad51170dc346986eccefdc2dd33a9da36ead9`, dosya `qwen2.5-1.5b-instruct-q4_k_m.gguf`, 1117320736 bayt, SHA-256 `6a1a2eb6d15622bf3c96857206351ba97e1af16c30d7a74ee38970e434e9407e`, Apache-2.0. Sabit HTTPS URL ve katalog kodu `native/src/acquisition.rs` içinde. Model kaynak teslimine dahil edilmez; kullanıcı başlatmalı edinim gerekir. Yayıncı lisansı/bildirimleri paket kabulünde korunmalıdır.

Motor: llama.cpp `7b923e60af99239b876f33c192b736623ab573cf` / b13368. Resmî macOS arm64 varlığı:
`https://github.com/ggml-org/llama.cpp/releases/download/b13368/llama-b13368-bin-macos-arm64.tar.gz`
SHA-256 `615d610946ca893197d29d6fe4fced29db4a65aafc06c6883617902cdf8b066c` GitHub yayın metadatasıyla eşleşti. Kaynak: `https://codeload.github.com/ggml-org/llama.cpp/tar.gz/7b923e60af99239b876f33c192b736623ab573cf`. MIT lisansı yardımcı hazırlama betiğiyle taşınır. Bağımlılık lisans envanteri henüz tamamlanmadı; paket dağıtım uygunluğu iddiası yok.

## Araçlar ve çalıştırma

Normal macOS geliştirme makinesinde Rust ve Apple Command Line Tools/SDK gerekir. Bu ortamda resmî Rust 1.101.0 ve Zig 0.15.2 yalnız `.tools/` içine kuruldu. Rust arşivi SHA-256 `c0fdffa51b000e7f7a4bb80d3d230a83cf2da4d7161793093d379fe8c1ec2a9e`; Zig arşivi SHA-256 `3cc2bab367e185cdfb27501c4b30b1b0653c28d9f73df8dc91488e66ece5fa6b`. `tooling-env.sh` mevcut görev araçlarına yöneliktir; başka makinede standart Rust ortamını kullanın. SDK'sız alternatif bağlantı tam masaüstü SDK'sının yerine geçmez.

```sh
OPENSSL_CONF=/dev/null node --test ui/*.test.mjs
cargo test --locked --manifest-path native/Cargo.toml
cargo clippy --locked --manifest-path native/Cargo.toml --all-targets -- -D warnings
cargo test --locked --manifest-path secure/Cargo.toml
```

Node override yalnız bu ortamın okunamayan sistem OpenSSL yapılandırması içindir. `Cargo.lock` dosyalarını koruyun. `native/` gerçek model testleri varsayılan testte ignore edilir; ayrıca çalıştırılması gerekir. Bu, test geçtiği iddiası değildir; gerçek çalıştırmalar aşağıdadır.

Resmî motor kaynaklarını `.tools/llama-source/`, doğrulanmış macOS varlığını `.tools/llama/llama-b13368/` içine açın. Önce arşiv özetini doğrulayın. Sonra:

```sh
bash scripts/prepare-helper-macos.sh
```

Bu betik `dist/engine/` içinde yardımcı, gerekli dylib aileleri ve MIT lisansını hazırlar. Sistem kurulumu/yayın yapmaz. Tauri kaynak eşlemesi bu dizini `engine/` olarak bekler. Modeli yukarıdaki sabit URL'den geçici dosyaya indirin, tam boyut/özeti doğrulayın, ardından `models/qwen.gguf` olarak atomik adlandırın. Test için:

```sh
cargo test --locked --manifest-path native/Cargo.toml --test real_engine --test real_backend -- --ignored
LIC_TEST_HELPER="$PWD/dist/engine/inference-helper" cargo test --locked --manifest-path native/Cargo.toml --test real_engine real_cpu_stream_and_reap -- --ignored
cargo test --locked --manifest-path native/Cargo.toml --test real_acquisition -- --include-ignored
```

Son komut tekrar 1.1 GB indirir. Geçici test dosyaları başarılı test sonunda temizlenir. Model/istem/yanıt ve sırlar kaynak arşivine konmaz. `evidence/real-model-smoke.txt` yalnız açık sentetik matematik isteminin bağımsız CLI denemesidir; ürün sohbet kaydı değildir.

SDK'lı makinede `cargo build --locked --manifest-path src-tauri/Cargo.toml` ile masaüstünü doğrulayın. Henüz doğrulanmış paket veya destekli cihaz satırı yoktur. Windows tanıtıcı aktarımı bilinçli olarak uygulanmamış ve derleme engeliyle işaretlenmiştir. Linux masaüstü bağımlılıkları/WebView de doğrulanmadı.

## Sonuçlar ve sınırlar

`evidence/ui-tests.txt`: 10 UI testi. `evidence/native-tests.txt`: yerel birim/entegrasyon testleri; gerçek model testleri ayrı. `evidence/real-native-final.txt`: gerçek native sohbet/iptal, gerçek boru akışı ve 10 gerçek yükle/üret/iptal/boşalt döngüsü. `evidence/relocated-helper-test.txt`: dist yerleşiminden gerçek model akışı. `evidence/acquisition-tests.txt`: önceden iptal temizliği ve gerçek indirme/özet/atomik kayıt. `evidence/secure-recheck.txt`: D sentetik testlerinin yeniden çalıştırılması. Fmt/Clippy güncel sonuçları ayrıca tutulur.

Bu sonuçlar üç soğuk/beş sıcak cihaz performans protokolü, tam ağ/gizlilik denetimi veya platform paketi kabulü değildir. Tepe RAM/VRAM ölçülmedi. Kapasite göstergesi macOS reclaimable VM sayfaları ve kaba model+KV+scratch tahminidir; kesin bellek garantisi değildir. Başka platformlarda kullanılabilir bellek henüz ölçülmez. API, SPKI ve canlı oturum iptal/yenileme doğrulamaları tamamlanmadan açılmaz; `api_open`, `api_probe`, `api_client_select` güvenli biçimde UNAVAILABLE döndürür. JSON/SSE ürün HTTP katmanı henüz uygulanmadı.

Yerel dosyada açık onay, geçici kopya, SHA ve temel GGUF v3 başlığı kontrol edilir; tam GGUF ayrıştırma motor yüklemesindedir. Varsayılan sohbet adaptörü Qwen ChatML ve 64 çıktı tokenıyla sınırlıdır; genel model şablonu uyumluluğu kabul edilmedi. Dolu disk/yazma hataları sağlam modeli değiştirmez; gerçek dolu disk hata enjeksiyonu henüz yapılmadı. Edinim iptali akış okuma aralarında kontrol edilir; durmuş ağ okumalarında 600 saniyelik toplam zaman aşımı nedeniyle gecikebilir. P1 devam ettirme yoktur.

İptal native çıktı kapısını önce kapatır, sonra yardımcıyı öldürüp bekler; yeniden yükleme gerekir. Yardımcı ağ/dosya sandbox kuralları henüz uygulanmadı/doğrulanmadı. Süreç ayrımı tek başına işletim sistemi yalıtımı değildir. Tam ürün kabulünden önce bu açık işleri tamamlayın; `docs/qa-handoff.md` kalan işleri ayırır.
