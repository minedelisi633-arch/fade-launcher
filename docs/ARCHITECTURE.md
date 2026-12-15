# Fade Launcher — Mimari (Aşama 1: Altyapı)

## 1. Genel bakış

Fade Launcher, Prism Launcher mantığını izler: her oyun profili (instance) kendi klasöründe durur,
indirme ve başlatma işleri çekirdek bir kütüphaneye devredilir, kullanıcı arayüzü sadece durumu gösterir.

```
┌──────────────────────────────────────────────┐
│  React + TypeScript + Tailwind (frontend)    │
│  Sadece görüntü ve kullanıcı girdisi         │
└───────────────┬──────────────────────────────┘
                │ Tauri IPC (invoke)
┌───────────────▼──────────────────────────────┐
│  Rust backend (src-tauri)                    │
│  commands → servisler → veritabanı / dosya   │
│                    ↓                         │
│              crust_core (Minecraft)          │
└──────────────────────────────────────────────┘
```

Kurallar:

- Tüm dosya, ağ ve veritabanı işleri Rust tarafında yapılır.
- Frontend hiçbir API anahtarı veya hesap tokenı tutmaz.
- Frontend `crust_core` tiplerini görmez; backend onları sade JSON modellerine çevirir.

## 2. Klasör yapısı

```
Fade Launcher/
├─ index.html
├─ package.json / vite.config.ts / tsconfig.json
├─ src/                          # React uygulaması
│  ├─ main.tsx, App.tsx, index.css
│  ├─ types.ts                   # Backend ile paylaşılan veri tipleri
│  ├─ lib/api.ts                 # IPC komutlarının tek giriş noktası
│  ├─ lib/format.ts              # Sayı/isim biçimleme yardımcıları
│  ├─ components/icons.tsx       # Ortak çizgi ikonlar
│  ├─ components/ui/             # Button, Card, Badge, Modal, Field, EmptyState
│  ├─ components/                # Sidebar, PageShell
│  └─ views/                     # Home, Profiles, Mods, Accounts, Settings
└─ src-tauri/
   ├─ Cargo.toml, build.rs, tauri.conf.json
   ├─ capabilities/default.json  # Pencere izinleri
   ├─ icons/
   └─ src/
      ├─ main.rs                 # Uygulama girişi
      ├─ lib.rs                  # Tauri builder, komut kaydı, açılış
      ├─ error.rs                # Tek hata tipi (AppError)
      ├─ state.rs                # Paylaşılan durum (paths, db, http)
      ├─ paths.rs                # Veri klasörleri
      ├─ db/                     # SQLite katmanı
      │  ├─ mod.rs               # Bağlantı + mutex + göç çalıştırma
      │  ├─ migrations.rs        # Sürümlü göçler (PRAGMA user_version)
      │  ├─ migrations/*.sql
      │  ├─ settings.rs          # Ayar deposu
      │  └─ instances.rs         # Instance sorguları
      ├─ minecraft/mod.rs        # crust_core sarmalayıcı
      ├─ modrinth/mod.rs         # Modrinth arama API'si (salt okuma)
      ├─ settings/mod.rs         # LauncherSettings modeli + doğrulama
      └─ commands/               # Tauri komutları (IPC uçları)
         ├─ system.rs            # ping, app_info, health_report
         ├─ settings.rs          # settings_all, settings_get, settings_save
         ├─ instances.rs         # list, get, create, update, delete
         ├─ minecraft.rs         # minecraft_versions
         └─ modrinth.rs          # modrinth_search
```

## 3. Katman sorumlulukları

| Katman | Sorumluluk | Bilmemesi gereken |
| --- | --- | --- |
| `commands/` | Parametre doğrulama, IPC sözleşmesi | SQL, HTTP detayı |
| `minecraft/` | Minecraft iş akışları, `crust_core` çağrıları | UI, veritabanı |
| `db/` | Şema, göçler, sorgular | Ağ, UI |
| `state.rs` | Paylaşılan örnekler | İş kuralları |
| `paths.rs` | Klasör düzeni | İş kuralları |
| `src/lib/api.ts` | Komut adları ve tipleri | İş kuralları |

## 4. Veri akışı (örnek)

`minecraft_versions` komutu:

1. Frontend `invoke("minecraft_versions")` çağırır.
2. `commands/minecraft.rs` paylaşılan `HttpClient` örneğini klonlar.
3. `minecraft::fetch_version_list` → `crust_core::providers::launchermeta::LauncherMeta::version_manifest()`.
4. Sonuç `VersionList` modeline çevrilip JSON olarak döner.

## 5. Bağımlılıklar (doğrulanmış sürümler)

| Paket | Sürüm | Not |
| --- | --- | --- |
| tauri | 2.13.0 | Masaüstü çatısı |
| tauri-build | 2.8.0 | Derleme betiği |
| crust_core | 1.0.3 | Minecraft indirme/kurulum/başlatma çekirdeği |
| mc-launcher-core | 0.1.2 | Yedek kütüphane (derleme testi geçti, şimdilik kullanılmıyor) |
| rusqlite | 0.44 (bundled) | SQLite |
| tokio | 1.x | crust_core ile aynı async çalışma zamanı |
| serde / serde_json | 1.x | JSON |
| reqwest | 0.13 (json, query, rustls) | Modrinth araması |
| uuid | 1.x (v4) | Profil kimlikleri |
| thiserror | 2.x | Hata tipleri |
| tracing / tracing-subscriber | 0.1 / 0.3 | Günlük |
| React / Vite / Tailwind | 19 / 8 / 4.3 | Arayüz |

## 6. Veritabanı

- Konum: `%APPDATA%\dev.fade.launcher\launcher.db`
- Mod: WAL, foreign keys açık.
- Göçler `PRAGMA user_version` ile sırayla uygulanır; her göç tek işlemde çalışır.
- Tablolar: `settings` (anahtar/değer), `instances` (profil kaydı).
- Tokenlar ileride ayrı bir tabloda ve şifreli saklanacak; `settings` tablosuna yazılmayacak.

## 7. Aşama 2: arayüz

- Beş sayfa: Ana Sayfa, Profiller, Modlar, Hesaplar, Ayarlar.
- Profiller gerçek SQLite kaydıdır (`instances` tablosu). Oluşturma, düzenleme, silme ve etkin profil seçimi çalışır. Oyun dosyaları indirilmez.
- Ayarlar tek JSON kaydı olarak `settings` tablosunda tutulur (RAM, Java yolu, indirme klasörü, tema, etkin profil).
- Modlar sayfası gerçek Modrinth araması yapar. `Kur` düğmesi henüz pasif.
- Hesaplar sayfası boş durum gösterir; giriş yok.

## 8. Aşama 3: gerçek kurulum

### Sürüm listesi

- `versions_minecraft()` resmi Mojang manifestini (`piston-meta`) indirir ve `release` / `snapshot` olarak ayırır.
- Profil formunda varsayılan olarak yalnızca release sürümleri listelenir.

### Dosya düzeni

Paylaşılan kök: `%APPDATA%\dev.fade.launcher\minecraft` — `assets/`, `libraries/`, `versions/`,
`loader/`, `runtime/` burada tutulur, profiller arasında paylaşılır.
Her profilin kendi oyun klasörü vardır: varsayılan `instances/<uuid>`, kullanıcı değiştirebilir.
Böylece kayıtlar, ayarlar ve modlar profiller arasında karışmaz.

### Kurulum akışı

- `install::InstallManager` profil kimliği başına bir tokio görevi tutar.
- Görev: profil/ayarlar okunur → `crust_core` `Launch::prepare()` çağrılır (sürüm çözümleme, SHA-1
  doğrulamalı dosya kontrolü, indirme, Mojang Java runtime, loader kurulumu, natives çıkarma).
- Loader seçimi `LoaderOptions { path: <root>/loader/<tür>-<sürüm>, kind, build, enable }` ile yapılır;
  `build = "latest"` verildiğinde crust_core en son loader sürümünü çözer (testte Fabric 0.20.1).
- İlerleme `install://progress` olayıyla yayınlanır: `phase`, `percent`, `downloaded`, `total`, `speed`,
  `etaSeconds`, `filesChecked`, `filesTotal`, `message`.
- Fazlar: `preparing` → `checking` → `downloading` → `finalizing` → `done` (veya `error` / `cancelled`).

### İptal, hata ve yarım dosyalar

- `instances_install_cancel` görevi `JoinHandle::abort()` ile durdurur ve `cancelled` olayı yayınlar.
  Frontend iptali yerel olarak da uygular; iptal sonrası gelen gecikmiş ilerleme olayları yok sayılır.
- İptal veya hata profil kaydını bozmaz: `installed` ancak kurulum başarıyla bitince `1` olur.
- crust_core indirme sırasında hata alırsa dosyayı siler ve 3 kez kendi kendine yeniden dener;
  yarım dosya sonraki denemede SHA-1 kontrolünden geçemez ve yeniden indirilir.
- Kopyalama oyun klasörünü kopyalar; silme isteğe bağlı olarak oyun klasörünü siler ve yalnızca
  `instances/` altındaki yolları kabul eder.

### Doğrulanan gerçek testler

- Vanilla 1.21.1: 4.387 dosya kontrolü, 960,7 MB indirme, ~3 dk; `assets/` 801 MB, `libraries/` 64 MB,
  `versions/1.21.1/{1.21.1.jar,1.21.1.json}`, `runtime/java-runtime-delta` indi; profil "Kurulu" oldu.
- Fabric 1.21.1 (latest → 0.20.1): paylaşılan kökten dolayı 6 sn sürdü, `loader/fabric-latest/versions/
  fabric-loader-0.20.1-1.21.1` oluştu.
- İptal, iptalden sonra yeniden kurulum, kopyalama, yeniden adlandırma ve dosyalarla silme arayüzden denendi.
- Forge ve NeoForge kurulum yolu aynı `LoaderOptions` ile yazıldı ancak gerçek ağ testi henüz yapılmadı.

## 9. Aşama 4: hesaplar ve oyun başlatma

### Hesap türleri

| Tür | Akış |
| --- | --- |
| Microsoft | OAuth 2.0 cihaz kodu (`crust_core::authenticator`), ardından Xbox Live → XSTS → Minecraft Services → profil ve sahiplik kontrolü. Token yenileme `refresh` ile. |
| Çevrimdışı | `OfflinePlayer:<ad>` MD5'inden sürüm 3 UUID; sunucu doğrulaması yok. |
| Ely.by | Yggdrasil girişi (`https://authserver.ely.by/auth`), oturum profilinden skin adresi. |

- İstemci kimliği Ayarlar sayfasından değiştirilebilir; boşsa crust_core'un yerleşik kimliği kullanılır.
- Aynı anda çok sayıda hesap tutulur; biri varsayılandır. `accounts_set_default` ile hesap değiştirilir,
  `accounts_assign_to_instance` ile bir profil belirli hesaba bağlanabilir.
- Hesap başına kayıt `accounts` tablosundadır (göç `003_accounts`). Profil tablosuna `account_id` eklendi.

### Token güvenliği

- Hesabın tamamı (access/refresh token dahil) JSON'a çevrilir, **Windows DPAPI** (`CryptProtectData`,
  kullanıcı kapsamı) ile şifrelenir ve base64 olarak `accounts.secret` alanına yazılır.
- Arayüze dönen `AccountSummary` yalnızca ad, UUID, tür ve skin adresi taşır; token içermez.
- Şifreler saklanmaz (Ely.by şifresi yalnızca giriş isteğinde kullanılır). Loglara token yazılmaz.
- Veritabanı kopyası başka bir Windows kullanıcısında çözülemez.

### Oyun başlatma (`instances_launch`)

- Profil kurulu değilse hata döner. Hesap: profilin `account_id` değeri, yoksa varsayılan hesap.
- Microsoft token'ının süresi dolmuşsa başlatmadan önce yenilenir.
- `Launch::prepare()` + `plan()` + `spawn()`; oyun ayrı süreçte (`detached`) çalışır, PID döner.
- **Ely.by**: authlib-injector jar'ı (sürüm `latest.json`, SHA-256 doğrulamalı) `authlib/` altına indirilir ve
  JVM argümanlarına şunlar eklenir:
  - `-javaagent:<jar>=https://account.ely.by/api/authlib-injector`
  - `-Dauthlibinjector.yggdrasil.prefetched=<base64 meta>`
- `authlib_injector_status` komutu jar hazır mı ve hangi argümanın ekleneceğini bildirir.

### Doğrulanan testler

- Çevrimdışı hesap eklendi; UUID `bb77495a…` üretildi; **Vanilla 1.21.1 gerçekten başlatıldı**
  (`javaw.exe` PID 19692, hesap TestPlayer) ve kapatıldı.
- İkinci hesap eklendi, varsayılan yapıldı, silindi; varsayılan hesap otomatik olarak diğerine geçti.
- Microsoft cihaz kodu gerçek Microsoft uç noktasından alındı (kod `WJ9E2VWM`), akış onay bekledi.
  Tam giriş kullanıcı onayı gerektirir.
- Ely.by uç noktası gerçek hata döndürdü (`ForbiddenOperationException: Invalid credentials`);
  gerçek hesapla giriş henüz denenmedi.
- authlib-injector 1.2.8 indirildi ve SHA-256 ile doğrulandı.

## 10. Aşama 5: Modrinth ve içerik kurulumu

### Arama

- Uç nokta: `GET https://api.modrinth.com/v2/search`.
- `facets` grupları: proje türü (`mod`, `modpack`, `shader`, `resourcepack`), `versions:<minecraft>`,
  yükleyici (`categories:fabric` vb.) ve kategori.
- Sıralama: ilgi, indirme, takipçi, yeni, güncel. Sayfalama `offset`/`limit` (24’lük).
- Etiketler `tag/category`, `tag/loader`, `tag/game_version` uç noktalarından bir kez yüklenir.
- Hata yönetimi: HTTP 429'da `Retry-After` kadar (en çok 5 sn) beklenir, istek bir kez tekrarlanır;
  sunucu hatası (5xx) de bir kez tekrarlanır. Hata gövdesindeki `description` kullanıcıya gösterilir.

### Kurulum

- Proje detayı ve sürümler `project/{id}` ve `project/{id}/version?game_versions=[...]&loaders=[...]`.
- Uyum denetimi: sürümün `game_versions` listesi profilin Minecraft sürümünü içermeli; mod için
  `loaders` profilin yükleyicisiyle eşleşmeli. Vanilla profile mod/modpack kurulamaz (net hata mesajı).
- Dosya `primary` (yoksa ilk dosya), SHA-1 doğrulamalı olarak `.part` sonra gerçek ada yazılır.
- Hedef klasörler: `mods/`, `resourcepacks/`, `shaderpacks/`, `datapacks/` (profil oyun klasörü altında).
- Zorunlu bağımlılıklar (`required`) otomatik kurulur (en çok 4 seviye). `incompatible` ve `optional`
  bağımlılıklar raporlanır; kurulum raporu arayüzde gösterilir.
- Kurulan içerik `content` tablosunda tutulur (göç `004_content`).

### Mod yönetimi

- `mods_list`, `mods_toggle` (dosya `.disabled` uzantısı alır), `mods_update` (en yeni uyumlu sürüm),
  `mods_delete` (kayıt + dosya), `mods_verify` (eksik dosya raporu).

### Modpack (.mrpack)

- Sürümdeki `.mrpack` dosyası indirilir, zip açılır, `modrinth.index.json` okunur.
- `dependencies.minecraft` profil sürümüyle birebir eşleşmeli; `fabric-loader`/`quilt-loader`/`forge`/
  `neoforge` anahtarı profilin yükleyicisiyle uyuşmalı, yoksa hata.
- `files[]`: `env.client = unsupported` atlanır ve raporlanır; indirme adresi güvenilir alan adlarında
  (`cdn.modrinth.com`, GitHub) değilse harici olarak raporlanır ve indirilmez.
- `overrides/` ve `client-overrides/` içeriği profil klasörüne çıkarılır; `mods/` altındaki jar'lar
  içerik tablosuna yazılır.

### Doğrulanan gerçek testler

- Arama: `sodium` + 1.21.1 + fabric → 51 sonuç; shader ve resourcepack (16x filtresi) aramaları çalıştı.
- Sodium (0.8.15) Fabric Test profiline kuruldu; Iris kurulumu Sodium bağımlılığını otomatik getirdi
  (2 dosya). Dosyalar `instances/<id>/mods/` altında göründü.
- Vanilla Test profiline Sodium kurulumu reddedildi ("profil Vanilla" mesajı).
- Pasife alma dosyayı `.jar.disabled` yaptı; aktifleştirme geri aldı; silme dosyayı kaldırdı.
- Shader `Complementary Reimagined` → `shaderpacks/`.
- `Fabulously Optimized` 6.5.0 `.mrpack`: 50 dosya + 63 override kuruldu, harici/desteklenmeyen dosya yok;
  48 mod kaydı oluştu; aynı pack Vanilla profile reddedildi; `mods_verify` eksik dosya bulmadı.

## 11. Aşama 6: Java, RAM, dosyalar ve konsol

### Java

- `java.rs`: `Program Files` altındaki Java/Adoptium/Microsoft/Zulu/Corretto/GraalVM/Semeru,
  `%LOCALAPPDATA%\Programs`, `JAVA_HOME`, `PATH` ve launcher'ın `minecraft/runtime` klasörü taranır.
- Sürüm `release` dosyasındaki `JAVA_VERSION` satırından, yoksa `java -version` çıktısından okunur.
- `java_required(mc)`: Mojang manifestinden `javaVersion.majorVersion` (sonuç bellekte önbelleklenir).
- `java_resolve(instance)`: profilin java yolu → tam eşleşen sürüm → gerekli sürümden büyük en küçük sürüm.
  Uygun sürüm yoksa `missing` döner; kurulum/başlatma sırasında Mojang runtime indirilir.
- `java_prepare_runtime(instance)`: `Launch::prepare` ile yalnızca runtime indirir.

### RAM

- `system_memory`: `GlobalMemoryStatusEx` (toplam, kullanılabilir, doluluk).
- Profil formunda ve Ayarlar'da kullanılabilir bellek gösterilir; maksimum RAM kullanılabilir
  belleğe çok yakınsa uyarı çıkar.

### Dosyalar (`commands/files.rs`)

- `instance_folders`, `folder_entries`, `folder_delete` (mods, resourcepacks, shaderpacks, saves,
  screenshots, config, logs, crash-reports, datapacks).
- `open_folder` yalnızca launcher veri klasörü, `minecraft` kökü, log klasörü veya kayıtlı bir profilin
  oyun klasörü altındaki yolları kabul eder (canonicalize + starts_with).

### Konsol ve oyun takibi (`game/mod.rs`)

- Başlatma artık kendi sürecimizle yapılır: `LaunchPlan` (java + args + çalışma klasörü) alınır,
  stdout/stderr borulanır, satırlar `game://log` olayıyla yayınlanır ve `logs/<profil>-<zaman>.log`'a yazılır.
- Seviye: `ERROR/SEVERE/FATAL` → hata, `WARN/WARNING` veya stderr → uyarı, diğerleri bilgi.
- `game://exit`: çıkış kodu, süre, log yolu ve varsa en yeni crash raporu. Çıkıştan sonra launcher
  listeleri yeniler; `showConsoleOnExit` açıksa Konsol sayfası açılır.
- Komutlar: `game_state`, `game_exit`, `game_log` (bellek yoksa son log dosyasının son 800 satırı),
  `game_stop`, `game_log_save`, `crash_reports`, `crash_read`.
- Konsol sayfası: canlı akış, hata/uyarı renkleri, metin arama, seviye filtresi, otomatik kaydırma,
  log kaydetme ve crash raporu görüntüleme.

### Doğrulanan testler

- Java taraması: Mojang runtime Java 21 + sistemdeki Java 8'ler bulundu; 1.21.1 için “Java 21 (Mojang runtime)” seçildi.
- RAM: 16163 MB toplam, 7769 MB kullanılabilir okundu.
- Vanilla Test oyunu konsoldan başlatıldı (PID 21696); 78 log satırı canlı geldi; durdurulunca çıkış kodu 1,
  süre 53 sn, “hata ile kapandı” durumu ve log dosyası oluştu; `game_log_save` Downloads'a kopya yazdı.
- `folder_entries` mods klasöründe Sodium jar'ını listeledi; screenshots'a konan test dosyası silindi;
  `open_folder` mods klasörünü açtı, `C:/Windows` reddedildi.
- `cargo test --lib` 8/8.

## 12. Sonraki aşamalar

1. Forge/NeoForge kurulumunun gerçek ağ testi.
2. Microsoft ve Ely.by girişinin gerçek hesaplarla uçtan uca testi.
3. Modpack kurulumunda ilerleme çubuğu ve iptal; pack güncelleme.
4. Profil başına hesap seçiminin arayüze eklenmesi (komut hazır).
5. Oyun loglarının dosya boyutu sınırı ve arşivleme.
