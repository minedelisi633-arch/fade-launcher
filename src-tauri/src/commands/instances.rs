use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};

use tauri::State;

use crate::db;
use crate::db::instances::{InstanceCopyInput, InstanceInput, InstanceSummary};
use crate::error::AppError;
use crate::install;
use crate::state::AppState;

#[tauri::command]
pub fn instances_list(state: State<'_, AppState>) -> Result<Vec<InstanceSummary>, AppError> {
    let mut list = state.db.with_conn(db::instances::list)?;
    for item in &mut list {
        item.icon_url = latest_world_icon(&item.game_directory);
    }
    Ok(list)
}

#[tauri::command]
pub fn instances_get(
    state: State<'_, AppState>,
    id: String,
) -> Result<Option<InstanceSummary>, AppError> {
    let mut result = state.db.with_conn(|conn| db::instances::find(conn, &id))?;
    if let Some(item) = &mut result {
        item.icon_url = latest_world_icon(&item.game_directory);
    }
    Ok(result)
}

static ICON_CACHE: LazyLock<Mutex<HashMap<String, Option<String>>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

/// Profilde en son oynanan dunyanin simgesini (varsa) data URL olarak dondurur.
fn latest_world_icon(game_directory: &str) -> Option<String> {
    // Once dunyayi ve simge dosyasini bul.
    let saves = std::path::Path::new(game_directory).join("saves");
    if !saves.is_dir() {
        return None;
    }
    let mut best: Option<(std::time::SystemTime, std::path::PathBuf)> = None;
    for entry in std::fs::read_dir(&saves).ok()?.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let level = path.join("level.dat");
        let mtime = if level.is_file() {
            level.metadata().and_then(|m| m.modified()).ok()
        } else {
            path.metadata().and_then(|m| m.modified()).ok()
        };
        let Some(mtime) = mtime else {
            continue;
        };
        if best.as_ref().map(|(t, _)| mtime > *t).unwrap_or(true) {
            best = Some((mtime, path));
        }
    }
    let world = best?.1;
    let icon = world.join("icon.png");
    if !icon.is_file() {
        return None;
    }
    let icon_mtime = icon
        .metadata()
        .ok()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let cache_key = format!("{}:{}:{}", game_directory, world.display(), icon_mtime);
    // Basit onbellek.
    if let Ok(cache) = ICON_CACHE.lock() {
        if let Some(cached) = cache.get(&cache_key) {
            return cached.clone();
        }
    }
    let result = crate::commands::files::local_image_data_url(&icon);
    if let Ok(mut cache) = ICON_CACHE.lock() {
        cache.insert(cache_key, result.clone());
    }
    result
}

/// Yeni profil kaydi olusturur. Oyun dosyalari ancak `instances_install` ile iner.
#[tauri::command]
pub fn instances_create(
    state: State<'_, AppState>,
    input: InstanceInput,
) -> Result<InstanceSummary, AppError> {
    input.validate()?;

    let id = uuid::Uuid::new_v4().to_string();

    let game_dir: PathBuf = match input
        .game_directory
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        Some(custom) => {
            let path = PathBuf::from(custom);
            if !path.is_absolute() {
                return Err(AppError::Other(
                    "Profil klasoru tam bir yol olmali".to_string(),
                ));
            }
            // Baska bir profilin klasorune kurma (Windows'ta yol karsilastirmasi
            // buyuk/kucuk harf duyarsizdir).
            let clash = state.db.with_conn(|conn| db::instances::list(conn))
                .map(|list| {
                    list.iter()
                        .any(|item| same_path(Path::new(&item.game_directory), &path))
                })
                .unwrap_or(false);
            if clash {
                return Err(AppError::Other("Bu klasor baska bir profilde kullaniliyor".to_string()));
            }
            std::fs::create_dir_all(&path)?;
            path
        }
        None => state.paths.instance_dir(&input.name)?,
    };

    let game_dir = game_dir.display().to_string();
    match state
        .db
        .with_conn(|conn| db::instances::create(conn, &id, &game_dir, &input))
    {
        Ok(mut summary) => {
            summary.icon_url = latest_world_icon(&summary.game_directory);
            Ok(summary)
        }
        Err(error) => {
            // Yetim klasor birakma: olusturulan klasoru geri al.
            let _ = std::fs::remove_dir_all(&game_dir);
            Err(error)
        }
    }
}

#[tauri::command]
pub fn instances_update(
    state: State<'_, AppState>,
    id: String,
    input: InstanceInput,
) -> Result<InstanceSummary, AppError> {
    let mut summary = state
        .db
        .with_conn(|conn| db::instances::update(conn, &id, &input))?;
    summary.icon_url = latest_world_icon(&summary.game_directory);
    Ok(summary)
}

/// Akilli profil kopyalama.
///
/// Yeni profil temiz oyun klasoruyle baslar. Minecraft JAR, kutuphaneler,
/// yukleyici ve Java calisma zamani ortak `minecraft` klasorunden kullanilir;
/// bu yuzden ayni surum tekrar indirilmez. Kaynak profilde kurulu surum dosyasi
/// SHA-1 ile dogrulanirsa yeni profil kurulu isaretlenir; aksi halde kurulu
/// isaretlenmez ve kurulum sirasinda yalnizca eksik dosyalar iner.
///
/// Kopyalananlar: profil kaydi, surum/yukleyici bilgisi, RAM ve Java tercihi
/// (sececekler aciksa), `config` klasoru. Kopyalanmayanlar: mods, shaderpacks,
/// resourcepacks, saves, screenshots, logs, crash-reports, options.txt ve
/// diger kisisel/oyun gecici dosyalari.
///
/// Hata olursa yarim profil klasoru ve veritabani kaydi geri alinir.
#[tauri::command(async)]
pub fn instances_copy(
    state: State<'_, AppState>,
    input: InstanceCopyInput,
) -> Result<InstanceSummary, AppError> {
    let name = input.name.trim();
    if name.is_empty() {
        return Err(AppError::Other("Yeni profil adi bos olamaz".to_string()));
    }
    if name.chars().count() > 48 {
        return Err(AppError::Other(
            "Profil adi en fazla 48 karakter olabilir".to_string(),
        ));
    }

    let source = state
        .db
        .with_conn(|conn| db::instances::find(conn, &input.source_id))?
        .ok_or_else(|| AppError::Other("Kaynak profil bulunamadi".to_string()))?;

    if state.installs.is_running(&source.id) {
        return Err(AppError::Other(
            "Kaynak profil kuruluyor. Once kurulumun bitmesini bekleyin.".to_string(),
        ));
    }
    if state.game.is_running(&source.id) {
        return Err(AppError::Other(
            "Kaynak profille oyun calisiyor. Once oyunu durdurun.".to_string(),
        ));
    }

    let defaults = crate::settings::load(&state.db, &state.paths.downloads_display())?;
    let default_java_path = defaults
        .java_path
        .trim()
        .is_empty()
        .then_some(String::new())
        .unwrap_or_else(|| defaults.java_path.clone());
    let default_java_path = (!default_java_path.is_empty()).then_some(default_java_path);

    let new_id = uuid::Uuid::new_v4().to_string();
    let new_dir = state.paths.instance_dir(name)?;
    let installed = shared_files_ready(&state.paths.minecraft, &source);

    // Once veritabani kaydi; hata olursa klasor geri alinir.
    let created = state.db.with_conn(|conn| {
        db::instances::duplicate(
            conn,
            &source,
            &new_id,
            name,
            &new_dir.display().to_string(),
            input.copy_memory,
            input.copy_settings,
            defaults.memory_min_mb,
            defaults.memory_max_mb,
            default_java_path,
            installed,
        )
    });

    let created = match created {
        Ok(value) => value,
        Err(error) => {
            let _ = std::fs::remove_dir_all(&new_dir);
            return Err(error);
        }
    };

    // Sonra yalnizca config (varsa) kopyalanir; basarisiz olursa her sey geri alinir.
    if input.copy_settings {
        if let Err(error) = copy_instance_config(Path::new(&source.game_directory), &new_dir) {
            state
                .db
                .with_conn(|conn| db::instances::delete(conn, &new_id))
                .ok();
            let _ = std::fs::remove_dir_all(&new_dir);
            return Err(error);
        }
    }

    let mut created = created;
    created.icon_url = latest_world_icon(&created.game_directory);
    Ok(created)
}

/// Ortak klasorde bu surumun dosyalari eksiksiz mi?
/// Surum JSON'i icindeki her dosyanin SHA-1 ozeti kontrol edilir.
/// Herhangi bir hata bu kontrolu `false` yapar; kopyalama yine de devam eder
/// ve kurulum sirasinda eksik dosyalar indirilir.
fn shared_files_ready(shared_root: &Path, source: &InstanceSummary) -> bool {
    let version_dir = shared_root.join("versions").join(&source.minecraft_version);
    let version_json = version_dir.join(format!("{}.json", source.minecraft_version));
    let Ok(text) = std::fs::read_to_string(&version_json) else {
        return false;
    };
    let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
        return false;
    };

    // Ana oyun dosyasi: downloads.client.sha1
    if let Some(expected) = value
        .get("downloads")
        .and_then(|d| d.get("client"))
        .and_then(|c| c.get("sha1"))
        .and_then(|s| s.as_str())
    {
        let jar = version_dir.join(format!("{}.jar", source.minecraft_version));
        if !sha1_matches(&jar, expected) {
            return false;
        }
    } else {
        return false;
    }

    // Kutuphaneler: her girdinin artifacts.classifiers veya artifacts.path + sha1'i.
    // OS kurallari Windows disina ait girdileri dislar; onlar eksik sayilmaz.
    let lib_root = shared_root.join("libraries");
    if let Some(libraries) = value.get("libraries").and_then(|v| v.as_array()) {
        for library in libraries {
            if !library_applies_to_windows(library) {
                continue;
            }
            // artifact + classifier'lar (natives dahil) denetlenir.
            let downloads = library.get("downloads");
            let artifact_ok = |entry: &serde_json::Value| -> bool {
                let Some(path) = entry.get("path").and_then(|p| p.as_str()) else {
                    return true;
                };
                let file = lib_root.join(path);
                match entry.get("sha1").and_then(|s| s.as_str()) {
                    Some(hash) => sha1_matches(&file, hash),
                    None => file.is_file(),
                }
            };
            if let Some(artifacts) = downloads.and_then(|d| d.get("artifact")) {
                if !artifact_ok(artifacts) {
                    return false;
                }
            }
            if let Some(classifiers) = downloads.and_then(|d| d.get("classifiers")).and_then(|c| c.as_object()) {
                for (name, entry) in classifiers {
                    if !classifier_applies_to_windows(name, library) {
                        continue;
                    }
                    if !artifact_ok(entry) {
                        return false;
                    }
                }
            }
        }
    }

    // Yukleyici dosyalari da kurulu sayilmadan once dogrulanir.
    if !loader_files_ready(shared_root, source) {
        return false;
    }

    true
}

/// Kutuphane girdisi bu isletim sisteminde gecerli mi?
/// Kural yoksa gecerli. rules varsa son eslesen kural belirler;
/// kuralda isletim sistemi belirtilmisse Windows ile karsilastirilir.
fn library_applies_to_windows(library: &serde_json::Value) -> bool {
    let Some(rules) = library.get("rules").and_then(|r| r.as_array()) else {
        return true;
    };
    let mut applies = false;
    for rule in rules {
        let action = rule.get("action").and_then(|a| a.as_str()).unwrap_or("");
        let os_name = rule
            .get("os")
            .and_then(|o| o.get("name"))
            .and_then(|n| n.as_str());
        let os_arch = rule
            .get("os")
            .and_then(|o| o.get("arch"))
            .and_then(|a| a.as_str());
        let features = rule.get("features").and_then(|f| f.as_object());
        let features_match = features.map(|map| {
            map.iter().all(|(key, value)| {
                // Bilinmeyen feature'larda guvenli taraf: eslesmiyor say.
                let wanted = value.as_bool().unwrap_or(false);
                let _ = key;
                !wanted
            })
        }).unwrap_or(true);
        let arch_matches = match os_arch {
            None => true,
            Some("x86-64") | Some("x86_64") => true,
            Some(_) => false,
        };
        let matches = match os_name {
            None => true,
            Some("windows") => true,
            Some(_) => false,
        } && arch_matches && features_match;
        if matches {
            applies = action == "allow";
        }
    }
    applies
}

fn classifier_applies_to_windows(name: &str, library: &serde_json::Value) -> bool {
    let lower = name.to_ascii_lowercase();
    // natives-windows / natives-windows-x86_64 vb. Windows disindakiler atlanir.
    if lower.contains("natives-") && !lower.contains("windows") {
        return false;
    }
    let _ = library;
    true
}

fn loader_files_ready(shared_root: &Path, source: &InstanceSummary) -> bool {
    let loader = source.loader.trim().to_ascii_lowercase();
    if loader.is_empty() || loader == "vanilla" {
        return true; // Kaynak profilde yukleyici yoksa denetim yok.
    }
    let Some(build) = source.loader_version.as_deref().map(str::trim).filter(|v| !v.is_empty()) else {
        return false; // Kayitli yukleyici surumu yoksa kurulu sayilamaz.
    };
    let sanitized: String = build.chars().map(|ch| {
        if ch.is_ascii_alphanumeric() || ch == '.' || ch == '-' || ch == '_' { ch } else { '_' }
    }).collect();
    let loader_dir = shared_root.join("loader").join(format!("{}-{}", loader, sanitized));
    // En az bir yukleyici dosyasi (version json / jar) olmali.
    let has_file = ["version.json", "version_manifest.json"]
        .iter()
        .any(|name| loader_dir.join(name).is_file())
        || [".jar", ".json"]
            .iter()
            .any(|suffix| {
                std::fs::read_dir(&loader_dir).map(|mut entries| {
                    entries.any(|e| e.map(|en| en.path().to_string_lossy().ends_with(suffix)).unwrap_or(false))
                }).unwrap_or(false)
            });
    has_file
}

/// Iki yol ayni klasoru gosteriyor mu? Windows'ta harf ve ayrac farki olmaz.
fn same_path(a: &Path, b: &Path) -> bool {
    let normalize = |path: &Path| {
        let resolved = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
        resolved
            .display()
            .to_string()
            .replace('/', "\\")
            .trim_end_matches('\\')
            .to_ascii_lowercase()
    };
    normalize(a) == normalize(b)
}

fn sha1_matches(path: &Path, expected: &str) -> bool {
    use sha1::{Digest, Sha1};
    let Ok(bytes) = std::fs::read(path) else {
        return false;
    };
    let digest = Sha1::digest(&bytes);
    let actual: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
    actual.eq_ignore_ascii_case(expected.trim())
}

/// Kaynak profildeki `config` klasorunu yeni profile kopyalar.
/// Yoksa hicbir sey yapilmaz. Kaynak hic degistirilmez.
fn copy_instance_config(source_game_dir: &Path, target_game_dir: &Path) -> Result<(), AppError> {
    let source = source_game_dir.join("config");
    if !source.is_dir() {
        return Ok(());
    }
    let target = target_game_dir.join("config");
    copy_dir_all(&source, &target)
}

/// Profili siler ve oyun klasorunu de siler.
/// Guvenlik: yalnizca launcher'in instances klasoru icindeki yollar silinir.
#[tauri::command(async)]
pub fn instances_delete(state: State<'_, AppState>, id: String) -> Result<(), AppError> {
    if state.installs.is_running(&id) {
        return Err(AppError::Other(
            "Profil kuruluyor. Once kurulumu iptal edin.".to_string(),
        ));
    }
    if state.game.is_running(&id) {
        return Err(AppError::Other(
            "Oyun calisiyor. Once oyunu durdurun.".to_string(),
        ));
    }

    let instance = state
        .db
        .with_conn(|conn| db::instances::find(conn, &id))?
        .ok_or_else(|| AppError::Other("Profil bulunamadi".to_string()))?;

    // Profil ve icerik kayitlari tek islemde silinir; yarim kayit kalmaz.
    state.db.with_conn(|conn| {
        let tx = conn.unchecked_transaction()?;
        db::instances::delete(&tx, &id)?;
        db::mods::delete_for_instance(&tx, &id)?;
        tx.commit()?;
        Ok(())
    })?;

    let dir = PathBuf::from(&instance.game_directory);
    let instances_root = &state.paths.instances;

    if dir.starts_with(instances_root) && dir != *instances_root && dir.exists() {
        if let Err(error) = std::fs::remove_dir_all(&dir) {
            tracing::warn!(%error, path = %dir.display(), "profil klasoru silinemedi");
            return Err(AppError::Other(format!(
                "Profil islendi ancak klasor silinemedi ({}). Klasoru el ile silebilirsiniz.",
                dir.display()
            )));
        }
    } else if dir.exists() {
        tracing::warn!(
            path = %dir.display(),
            "profil klasoru launcher alaninda degil, silinmedi"
        );
    }

    Ok(())
}

/// Kurulumu arka planda baslatir. Ilerleme `install://progress` olayi ile gelir.
#[tauri::command]
pub async fn instances_install(
    app: tauri::AppHandle,
    id: String,
) -> Result<(), AppError> {
    install::start(app, id)
}

#[tauri::command]
pub fn instances_install_cancel(app: tauri::AppHandle, id: String) -> Result<bool, AppError> {
    Ok(install::cancel(&app, &id))
}

/// Profili secili hesap ile baslatir. Grunda hata doner, oyun ayri surecte calisir.
#[tauri::command]
pub async fn instances_launch(
    app: tauri::AppHandle,
    id: String,
) -> Result<crate::launch::LaunchResult, AppError> {
    crate::launch::start(app, &id).await
}

fn copy_dir_all(source: &Path, target: &Path) -> Result<(), AppError> {
    if !source.exists() {
        return Ok(());
    }

    std::fs::create_dir_all(target)?;
    for entry in std::fs::read_dir(source)? {
        let entry = entry?;
        let path = entry.path();
        let destination = target.join(entry.file_name());

        if path.is_dir() {
            copy_dir_all(&path, &destination)?;
        } else {
            if let Some(parent) = destination.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::copy(&path, &destination)?;
        }
    }

    Ok(())
}
