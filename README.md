# Fade Launcher

![Sürüm](https://img.shields.io/badge/sürüm-0.2.2%20beta-5da032)
![Platform](https://img.shields.io/badge/platform-Windows%2010%2F11%20(x64)-0078d4)
![Tauri](https://img.shields.io/badge/Tauri-2-24c8db)
![React](https://img.shields.io/badge/React-19-61dafb)

Modern, hızlı ve sade bir Minecraft launcher'ı. Windows için Rust (Tauri) ve React ile yazıldı.

> Beta sürümü: şu an 0.2.2. Hataları bildirirseniz düzeltmeye devam ediyorum.

## İndir

En son sürümü indir ve çalıştır:

**[Fade Launcher 0.2.2 (Windows)](https://github.com/minedelisi633-arch/fade-launcher/releases/latest/download/Fade-Launcher_0.2.2_x64-setup.exe)**

Kurulum dosyası, uygulamayı bu sürümden sonra kendiliğinden günceller. Yeni sürüm çıktığında
uygulama açılırken arka planda indirir ve kurar; tekrar setup indirmene gerek kalmaz.

## Ekran görüntüleri

| Ana Sayfa | Profiller |
| --- | --- |
| ![Ana Sayfa](docs/screenshots/home.png) | ![Profiller](docs/screenshots/profiles.png) |
| **Modlar (Modrinth)** | **Hesaplar** |
| ![Modlar](docs/screenshots/mods.png) | ![Hesaplar](docs/screenshots/accounts.png) |
| **Yeni profil** | **Ayarlar** |
| ![Yeni profil](docs/screenshots/profile-new.png) | ![Ayarlar](docs/screenshots/settings.png) |

**Temalar**

![Temalar](docs/screenshots/settings-themes.png)

## Özellikler

### Profiller
- Her profil kendi klasöründe saklanır; profiller birbirini etkilemez.
- İstediğin Minecraft sürümünü seçebilirsin.
- **Vanilla, Fabric, Forge ve NeoForge** desteklenir.
- Profil oluşturma, düzenleme, kopyalama ve silme.
- Kurulum ilerlemesini hız, kalan süre ve dosya sayısıyla canlı izleme.
- Kurulumu istediğin an iptal etme; yarım kalan dosyalar sonraki denemede onarılır.
- Oyun dosyalarını doğrulama ve eksik dosyaları yeniden indirme.
- Profil klasörünü tek tıkla açma ve dosyalara göz atma.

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
- Not: CurseForge modpack kurulumu henüz yok. CurseForge'da mod, shader ve resource pack kurulabilir.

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

## Virüs taraması

Kurulum dosyası VirusTotal'da **65 antivirüs motorundan 1'i** tarafından işaretleniyor
(SecureAge, Static ML → "Malicious", 0.2.1 taraması). Diğer 64 motor temiz sonuç veriyor.

Bu bir yanlış alarmdır. İmzasız NSIS kurulum dosyalarında SecureAge'ın bu tür yanlış alarmları
bilinen bir sorundur. Dosya kendi kaynak kodumuzdan yerelde derlenir; kurulum dosyasına
ek bir bileşen eklenmez.

İndirdiğin dosyanın doğru olduğunu SHA-256 ile kontrol edebilirsin (0.2.2):

```
49b6bcbed945e71bf1e485f5b384d2b4bf43d3bb394bfc8bd24f17cc5879eac4
```

PowerShell'de kontrol:

```powershell
Get-FileHash "Fade Launcher_0.2.2_x64-setup.exe" -Algorithm SHA256
```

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
