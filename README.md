# Fade Launcher

Modern, hızlı ve sade bir Minecraft launcher'ı. Windows için Rust (Tauri) ve React ile yazıldı.

> Beta sürümü: şu an 0.2.1. Hataları bildirirseniz düzeltmeye devam ediyorum.

## İndir

En son sürümü indir ve çalıştır:

**[Fade Launcher 0.2.1 (Windows)](https://github.com/minedelisi633-arch/fade-launcher/releases/latest/download/Fade-Launcher_0.2.1_x64-setup.exe)**

Kurulum dosyası, uygulamayı bu sürümden sonra kendiliğinden günceller. Yeni sürüm çıktığında
uygulama açılırken arka planda indirir ve kurar; tekrar setup indirmene gerek kalmaz.

## Özellikler

### Profiller
- Her profil kendi klasöründe saklanır; profiller birbirini etkilemez.
- İstediğin Minecraft sürümünü seçebilirsin.
- **Vanilla, Fabric, Forge, NeoForge ve Quilt** desteklenir.
- Profil oluşturma, düzenleme, kopyalama ve silme.
- Kurulum ilerlemesini hız, kalan süre ve dosya sayısıyla canlı izleme.
- Kurulumu istediğin an iptal etme; yarım kalan dosyalar sonraki denemede onarılır.
- Oyun dosyalarını doğrulama ve eksik dosyaları yeniden indirme.

### Hesaplar
- **Microsoft** hesabı ile giriş (cihaz kodu akışı).
- **Ely.by** hesabı desteği.
- Çevrimdışı (offline) hesap ekleme.
- Hesap avatarını ve etkin hesabı gösterme; hesaplar arasında hızlı geçiş.
- Hesap tokenları bilgisayarda Windows DPAPI ile şifreli saklanır.

### Modlar ve içerik
- **Modrinth** ve **CurseForge** üzerinden arama.
- Mod, modpack, shader ve resource pack indirme ve kurma.
- Zorunlu bağımlılıkları kurulumdan önce gösterme ve birlikte kurma.
- **Modrinth modpack** (`.mrpack`) kurulumu; override dosyaları ve bağımlılıklar otomatik işlenir.
- Kurulu içerik: aktif/pasif yapma, tek tek güncelleme, **tümünü güncelleme** ve silme (onaylı).
- Hata mesajlarını tek tıkla kopyalama.

### Oyun
- Java'yı otomatik seçme; uygun sürüm yoksa Mojang Java çalışma zamanını indirme.
- Oyun RAM'ini (minimum ve maksimum) ayarlama.
- Oyun konsolu ve çökme raporları.
- Oyun hata ile kapanınca konsolu otomatik açma.
- Hata mesajlarını panoya kopyalama.

### Arayüz
- Beş tema: Minecraft, Gece, Mor, Zümrüt ve Gündüz.
- Türkçe arayüz.
- Ana sayfada etkin profil, son profiller, indirmeler ve duyurular.
- Duruma göre değişen durum rozeti (oyuna hazır / kurulum gerekli).
- Hoş, sade ve akıcı tasarım.

### Duyurular
- Yönetici hesabıyla duyuru yayınlama ve silme.
- Duyurular ana sayfadaki kartta görünür.

### Otomatik güncelleme
- Uygulama açılırken yeni sürüm kontrol edilir.
- Yeni sürüm varsa arka planda indirilir ve kurulur.
- Güncelleme paketleri dijital imza ile doğrulanır.

## Kurulum notları

- Windows 10/11 (x64) gerekir.
- Kurulum dosyası kod imzalı olmadığı için Windows "bilinmeyen yayıncı" uyarısı gösterebilir.
  Bu durumda **Ek bilgi** → **Yine de çalıştır** seçeneğini kullan.
- Launcher verileri `%APPDATA%\.fadelauncher` klasöründe tutulur.

## Geliştirme

Gereksinimler: Node.js 20+, Rust 1.90+ ve Windows'ta Visual Studio C++ derleme araçları.

```bash
npm install
npm run dev          # Arayüz geliştirme sunucusu
npm run tauri dev    # Uygulamayı geliştirme modunda çalıştır
npm run build        # Arayüzü derle (tip kontrolü dahil)
npm run tauri build  # Kurulum dosyası (.exe) üret
```

Rust kontrolleri:

```bash
cd src-tauri
cargo check
cargo test --lib
```

## Teknolojiler

| Katman | Teknoloji |
| --- | --- |
| Masaüstü | Tauri 2 |
| Arayüz | React 19, TypeScript, Tailwind CSS 4, Vite |
| Arka uç | Rust, Tokio |
| Minecraft çekirdeği | crust_core |
| Veritabanı | SQLite (rusqlite) |
| Ağ | reqwest (rustls) |
| Güncelleme | tauri-plugin-updater |

Mimari ayrıntılar için [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) dosyasına bakabilirsin.

## Katkı

Hata bildirimi ve öneriler için GitHub'da **Issues** bölümünü kullanabilirsin.

## Lisans

Bu proje beta aşamasındadır. Tüm hakları saklıdır.
