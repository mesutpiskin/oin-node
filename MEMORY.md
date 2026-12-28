# OIN Node · Yeni oturum başlangıcı

**28 Aralık 2026 · M0 · PRD incelemesi**  
[Hedef GitHub deposu](https://github.com/mesutpiskin/oin-node) · İlk kaynak Git geçmişi olmayan bir dışa aktarımdan alındı.

## Mesut’un belirlediği yön

Önce Apple Silicon Mac’te çalışan bağımsız bir uygulama. Kullanıcı Hugging Face modelini yükler, ayrıntılı inference ayarlarını değiştirir, sonuçları yerelde karşılaştırır ve yetkili bir web sunucusuna API üzerinden hizmet verir. Tüketicinin OIN kurması gerekmez. Yerel sohbet paylaşım kapalıyken de sürer.

İleride merkezi reverse proxy ve middleware bağımsız node’lara yönlendirme yapacak. Ücretli ve gönüllü kapasiteyle araştırmacılara, akademisyenlere ve topluluklara hizmet verme hedefi var. İlk MVP’de model paralelliği, merkezi servis ve ödeme yok.

## Kaldığımız yer

- [VISION.md](VISION.md) ürün yönünü, [PRD.md](PRD.md) tartışılacak gereksinimleri, [FEATURES.md](FEATURES.md) 20 P0 ve 5 P1 önerisini, [ROADMAP.md](ROADMAP.md) M0–M7 sırasını içeriyor. Özellikler ve arayüz henüz onaylanmadı.
- [AUDIT.md](AUDIT.md) önceki denetimi anlatır. 27 test geçmişti. Gerçek CPU akışı var. Teslimde Tauri simgesi eksik, Metal etkin değil, API sentetik, UI iptal ve hata durumları sorunlu. Kanıtlar audit-evidence/ altında. Bu sonuçlar yeni oturumda tekrar ölçülmüş sayılmaz.
- Kaynak kesiti paper-clip-exports/Local-Inference-Client/ altında. Paperclip devir notu tek başına doğrulama sayılmaz. Uygulama kodu değiştirilmedi.

## İlk görüşme

PRD §10’daki D1–D4 ile devam et. Özel ağ mı farklı ağlar mı? OpenAI biçimi yeterli mi, Anthropic Messages da gerekli mi? KV cache, batch, Flash Attention ve preset’ler ilk sürüme girsin mi? Sabit model ve yerel içe aktarma mı, Hugging Face araması da mı?

Son görüşmede kapsamı genişletme önerileri sunuldu. Mesut henüz seçim yapmadı. D5–D7 pencere kapatma, eşzamanlılık ve pilot cihazlarla ilgili. Kapsamdan sonra ekranları birlikte gözden geçir. Mesut sürece katılıp inference öğrenmek istiyor. Teknik seçimleri açıklayıp ölçülebilir deneyler öner.

**Güncel görev** — Çalışan Mac MVP’sini tasarla, geliştir, bağımsız test et ve GitHub’a gönder. GitHub Actions ile indirilebilir macOS artifact üret ve proje hafızasını güncelle. Görsel tasarımı uygulamadan önce Mesut’un onayına sun.

## Bellek düzeni

Bu dosya herhangi bir geliştirme aracında elle açılabilir. 2. Beyin’deki OIN Node notu ve ekleri tarihli bir kopyadır. Otomatik eşitleme yok. Sonraki oturumda değişen kararları tarihleriyle güncelle ve yeni kullanıcı kararlarına öncelik ver.
