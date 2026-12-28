# TES-24 taşınabilir kaynak teslimi

2026-12-28. Ortak çalışma alanı geçiş döngüsü bırakıldı; kaynaklar TES-23 görev klasörüne belgelerden doğrulanarak açıldı. Orijinal secure gzip: 220575 bayt, SHA-256 809bb31f9e28818e6242591d003192340c1170b5554434bc8ca25c3bad23c8ef. Kaynakların açıldığı ve ilk 10 UI testinin geçtiği TES-23 yorumuna kaydedildi. Yeniden kaynak aktarımı gerekmez.

Yeni Rust/C++/Tauri kaynaklarını, kilit dosyalarını, README'yi ve güncel evidence çıktılarını birlikte alın. `.tools`, `target`, `models`, derlenmiş ikililer ve eski probe ikilileri kaynak teslimine dahil değildir. Model ve motor edinimi README'deki sabit kaynaklarla yapılır. Hiçbir paket yayımlanmaz.

## Ayrı kanıt grupları

1. UI sentetik: 10 test. Gerçek WebView odak/klavye/zoom/ekran okuyucu kanıtı değildir.
2. Native sentetik: nesil değişimi, sıra, tek üretim, bozuk protokol, geçici dosya/özet/onay/iptal kontrolleri.
3. Gerçek GGUF: CPU akışı; iptal sonrası yeni token olayı yok; 10 yardımcı yükleme/üretim/iptal/sonlandırma döngüsü. API kapalı snapshot doğrulanır. İşletim sistemi dinleyici/ağ kaydı ayrıca denetlenmedi.
4. Gerçek edinim: sabit HTTPS URL, yayıncı özeti ve boyutu, atomik kayıt. Önceden iptal ve temizleme ayrı testtir; canlı bağlantı kopması, gerçek dolu disk ve durmuş ağ iptali testleri tamamlanmadı.
5. D: beş sentetik HTTPS entegrasyon testi yeniden geçti; ürün API kabulü değildir.
6. Tauri: yapılandırma ve komut köprüsü kaynak düzeyinde mevcut; Apple SDK/Objective-C bağlama engelinde derleme durdu. Kaynakların tip/izin/runtime uyumluluğu tam doğrulanmadı.

## Kalan kabul işleri

- Apple SDK sağlandığında Tauri derleme hatalarını gider, gerçek WKWebView ve model seç/yükle/sohbet/iptal/yeniden açılış akışını doğrula.
- API için ayrı SPKI özeti eşlemesi, güvenilir canlı oturum iptali/yenileme, olgun HTTP katmanı, sabit zamanlı Bearer karşılaştırması, gövde/başlık/eşzamanlılık sınırları; JSON/SSE 400/401/404/429/503 sözleşmesi ve gerçek model probe. Bu işler bitmeden ürün dinleyicisi açılmaz.
- Helper yazma deadline'ı ve platform dosya/ağ sandbox kuralları; gizlilik günlük/önbellek taraması ve edinim dışındaki ağ kayıtları.
- Yerel/indirme bozuk biçim, disk dolması, bağlantı kopması ve eşzamanlı reset için hata enjeksiyonlarını genişlet; eldeki başarılı testler eksik senaryoların yerine geçmez.
- Windows inherited handle aktarımı; MSI/WebView2; Ubuntu WebKitGTK/deb; Mac imza/noter/paket bütünlüğü. Denenmeyen satır destekleniyor sayılmaz.
- Üç soğuk süreç/beş sıcak istek ölçümü, RAM/VRAM kapsamı, donanım bilgisi ve üçüncü taraf lisans envanteri. Mevcut test zamanları performans kabulü yerine kullanılmaz.

Kaynak arşivini dosya özetleriyle doğrulayın, güvenli göreli yollara çıkarın. Çalıştırma öncesi arşiv SHA-256 kontrolü zorunludur. API'nin kapalı kalması test başlangıç koşuludur. TES-23 tamamlanmış kabul edilmedi.
