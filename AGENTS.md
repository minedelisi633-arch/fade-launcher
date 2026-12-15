# Fade Launcher — Proje Kuralları

Bu kurallar her aşamada geçerlidir. Kullanıcı profesyonel geliştirici değildir; teknik kararları asistan verir.

## Çalışma biçimi

- Kod parçası verme. Dosyaları doğrudan projeye uygula.
- Her aşamada projeyi derle ve test et.
- Yeni özellik eklerken çalışan özellikleri bozma.
- Mevcut dosyaları incelemeden üzerine yazma.
- Gereksiz yere mimari değiştirme.
- Kodun tamamını sürdürülebilir ve okunabilir tut.
- Bir sonraki aşamaya geçmeden önce mevcut aşamanın çalıştığından emin ol.

## Dürüstlük

- Gerçek API ve kütüphaneleri kullan. Var olmayan fonksiyon uydurma.
- Sahte veriyle gerçek özellik yapılmış gibi gösterme.
- Bir özellik tamamlanmadıysa tamamlandı deme.
- Hata aldığında geçici çözümlerle hatayı gizleme. Nedeni düzelt.

## Raporlama

Her aşama sonunda şunları bildir:
1. Değiştirilen ve eklenen dosyalar.
2. Test sonuçları: ne çalıştı, ne çalışmadı, ne test edilemedi.
3. Eksikler ve bir sonraki adım.

## Öncelik

Çalışan uygulama > görsel gösteriş.

## Sabit teknik kararlar

- Backend: Rust. Masaüstü çatısı: Tauri v2. Arayüz: React + TypeScript + Tailwind CSS. Veritabanı: SQLite.
- Hedef: Windows 10/11 (64-bit).
- Minecraft işleri: `crust_core` (öncelik). Yedek: `mc-launcher-core`.
- Tüm dosya, ağ ve veritabanı işleri Rust backend'de. Frontend ile iletişim Tauri IPC ile.
- API anahtarları ve hesap tokenları frontend'e yazılmaz.
- Mantık Prism Launcher gibi: her instance kendi klasöründe.
