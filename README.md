# OIN Node

Apple Silicon üzerinde yerel metin modelleri çalıştırmak ve seçilen modeli yetkili uygulamalara HTTP API üzerinden sunmak için geliştirilen masaüstü istemcisi.

**İlk kaynak teslimi bir prototiptir.** Qwen ile CPU akışı sınandı. Metal, ürün API’si ve kurulabilir Mac paketi henüz doğrulanmadı. Masaüstü derlemesinde simge eksik. secure/ yalnızca sentetik bir deneydir.

## Başlangıç

[Ürün vizyonu](VISION.md) · [PRD](PRD.md) · [Özellikler](FEATURES.md) · [Yol haritası](ROADMAP.md) · [Denetim](AUDIT.md)

[Kaynak dizininde](paper-clip-exports/Local-Inference-Client/) Node.js ve Rust ile temel testler çalıştırılabilir.

~~~sh
cd paper-clip-exports/Local-Inference-Client
node --test ui/*.test.mjs
cargo test --locked --manifest-path native/Cargo.toml
cargo test --locked --manifest-path secure/Cargo.toml
~~~

Gerçek model testleri ayrı girdiler gerektirir. Denetim raporundaki yollar ve özetler ilk yerel kesite aittir. Model dosyaları, eski ortam betikleri, ham görev günlükleri ve özel devir belgesi bu depoya dahil edilmedi.
