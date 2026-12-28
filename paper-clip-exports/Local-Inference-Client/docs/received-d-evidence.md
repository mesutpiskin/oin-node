
2026-12-28 macOS arm64 27.3.1: Homebrew resmi formula API arm64_sequoia libiconv 1.19.1 bottle SHA-256 5ca919781f43941f0f3c625abd01f858a0e7e381c0f369a60f564391083d5aa2 doğrulandı. Gerçek statik libiconv.a çalışma alanı .tools/darwin-libs içine kondu; rust-lld/Zig ortamıyla önceki -liconv engeli aşıldı. Sistem ayarı değişmedi. xcrun SDK uyarısı sürse de testler gerçek süreçlerde çalıştı.

cargo fmt --check ve cargo clippy --locked --offline --all-targets -- -D warnings çıkış 0. cargo test --locked --offline: 5 entegrasyon testi geçti. ten_cycles_and_negative_cases: 10 aç/kapat GET/POST, yanlış/eksik/eski Bearer, Origin ve dolu port. ten_cycles_zero_http_to_wrong_receiver: 10 döngüde yanlış sertifika, GET sonrası alıcı değişimi ve 307 yönlendirme hedefinde 0 çözülen HTTP baytı. close/Drop, ayrı istemci borusu, bozuk/aşırı büyük boru girdisi geçti. Kanıtlar secure/brew-test-results.txt, brew-clippy-results.txt, brew-fmt-results.txt. README güncellendi.

Dar D kabul senaryoları geçti; bu tam ürün güvenlik onayı değildir. Açık SPKI özeti, canlı oturum iptali/yenileme yarışları, ürün HTTP katmanı ve gizlilik/ağ denetimi mevcut README'de açık iş olarak korunur. Windows/Linux ve tam Apple SDK masaüstü kontrolleri yapılmadı. Sentetik model kullanıldı. Ürün API açılmadı, yayın yapılmadı. Önceki derleme engeli dar D açısından geçersizdir.

Kaynaklar bu oturumun TES-20 çalışma alanında erişilebilir olduğundan mevcut kaynaklar üzerinde ilerlenmiştir. Göreli secure/ kaynak ve kanıt arşivi teslim edilir; diğer görevin dosyaları doğrudan değiştirilmez.

