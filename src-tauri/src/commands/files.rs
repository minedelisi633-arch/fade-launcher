use std::path::{Path, PathBuf};

use serde::Serialize;
use tauri::State;

use crate::db;
use crate::error::AppError;
use crate::state::AppState;

const FOLDER_KINDS: &[&str] = &[
    "game",
    "mods",
    "resourcepacks",
    "shaderpacks",
    "saves",
    "screenshots",
    "config",
    "logs",
    "crash-reports",
    "datapacks",
];

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstanceFolders {
    pub game: String,
    pub mods: String,
    pub resourcepacks: String,
    pub shaderpacks: String,
    pub saves: String,
    pub screenshots: String,
    pub config: String,
    pub logs: String,
    pub crash_reports: String,
    pub datapacks: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderEntry {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub size: u64,
    pub modified: Option<String>,
    /// Launcher kaydi olan dosyada projenin kendi resmi (indirme adresi).
    pub icon_url: Option<String>,
    /// Kayitli icerigin adi (dosya adindan daha okunabilir).
    pub display_name: Option<String>,
}

pub(crate) fn local_image_data_url(path: &Path) -> Option<String> {
    use base64::Engine;

    let extension = path.extension()?.to_str()?.to_ascii_lowercase();
    let mime = match extension.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        _ => return None,
    };
    let bytes = std::fs::read(path).ok()?;
    if bytes.is_empty() || bytes.len() > 2_000_000 {
        return None;
    }
    Some(format!(
        "data:{mime};base64,{}",
        base64::engine::general_purpose::STANDARD.encode(bytes)
    ))
}

fn instance(state: &AppState, id: &str) -> Result<db::instances::InstanceSummary, AppError> {
    state
        .db
        .with_conn(|conn| db::instances::find(conn, id))?
        .ok_or_else(|| AppError::Other("Profil bulunamadi".to_string()))
}

fn folder_root(base: &Path, kind: &str) -> Result<PathBuf, AppError> {
    if !FOLDER_KINDS.contains(&kind) {
        return Err(AppError::Other("Bilinmeyen klasor turu".to_string()));
    }
    if kind == "game" {
        return Ok(base.to_path_buf());
    }
    Ok(base.join(kind))
}

#[tauri::command]
pub fn instance_folders(
    state: State<'_, AppState>,
    instance_id: String,
) -> Result<InstanceFolders, AppError> {
    let record = instance(&state, &instance_id)?;
    let base = Path::new(&record.game_directory);

    let display = |kind: &str| base.join(kind).display().to_string();

    Ok(InstanceFolders {
        game: base.display().to_string(),
        mods: display("mods"),
        resourcepacks: display("resourcepacks"),
        shaderpacks: display("shaderpacks"),
        saves: display("saves"),
        screenshots: display("screenshots"),
        config: display("config"),
        logs: display("logs"),
        crash_reports: display("crash-reports"),
        datapacks: display("datapacks"),
    })
}

/// Launcher'in izin verdigi yollari denetler: veri klasoru, minecraft kok klasoru
/// veya kayitli bir profilin oyun klasoru.
fn allowed_roots(state: &AppState) -> Vec<PathBuf> {
    let mut roots = vec![
        state.paths.root.clone(),
        state.paths.minecraft.clone(),
        state.paths.logs.clone(),
    ];
    if let Ok(list) = state.db.with_conn(db::instances::list) {
        for entry in list {
            roots.push(PathBuf::from(entry.game_directory));
        }
    }
    roots
}

fn allowed_path(state: &AppState, path: &Path) -> Result<PathBuf, AppError> {
    let canonical = path
        .canonicalize()
        .map_err(|_| AppError::Other("Klasor bulunamadi".to_string()))?;

    for root in allowed_roots(state) {
        if let Ok(root) = root.canonicalize() {
            if canonical.starts_with(&root) {
                return Ok(canonical);
            }
        }
    }

    Err(AppError::Other(
        "Bu klasor launcher yonetimi altinda degil".to_string(),
    ))
}

/// Klasoru Windows Explorer'da acar. Klasor henuz yoksa izinli kok altinda olusturulur
/// (ornegin oyun hic calismadiysa `screenshots` klasoru yoktur).
#[tauri::command]
pub fn open_folder(state: State<'_, AppState>, path: String) -> Result<(), AppError> {
    let path = Path::new(path.trim());

    if !path.is_absolute() {
        return Err(AppError::Other("Klasor yolu tam bir yol olmali".to_string()));
    }

    let target = if path.is_dir() {
        allowed_path(&state, path)?
    } else {
        let allowed = allowed_roots(&state)
            .into_iter()
            .find(|root| path.starts_with(root));

        match allowed {
            Some(root) => {
                std::fs::create_dir_all(path)?;
                if path.is_dir() {
                    allowed_path(&state, path)?
                } else {
                    root
                }
            }
            None => {
                return Err(AppError::Other(
                    "Bu klasor launcher yonetimi altinda degil".to_string(),
                ))
            }
        }
    };

    #[cfg(windows)]
    {
        std::process::Command::new("explorer.exe")
            .arg(&target)
            .spawn()
            .map_err(|err| AppError::Other(format!("Explorer acilamadi: {err}")))?;
    }
    #[cfg(not(windows))]
    {
        let _ = target;
    }

    Ok(())
}

#[tauri::command(async)]
pub fn folder_entries(
    state: State<'_, AppState>,
    instance_id: String,
    kind: String,
) -> Result<Vec<FolderEntry>, AppError> {
    let record = instance(&state, &instance_id)?;
    let root = folder_root(Path::new(&record.game_directory), kind.trim())?;

    if !root.exists() {
        return Ok(Vec::new());
    }

    let recorded = state
        .db
        .with_conn(|conn| db::mods::list(conn, &instance_id))
        .unwrap_or_default();
    let by_file_name: std::collections::HashMap<String, (Option<String>, String)> = recorded
        .into_iter()
        .map(|item| {
            (
                item.filename.to_lowercase(),
                (item.icon_url.clone(), item.name.clone()),
            )
        })
        .collect();

    let mut items = Vec::new();
    for entry in std::fs::read_dir(&root)?.flatten().take(500) {
        let path = entry.path();
        let metadata = entry.metadata().ok();
        let modified = metadata
            .as_ref()
            .and_then(|meta| meta.modified().ok())
            .and_then(|time| {
                time.duration_since(std::time::UNIX_EPOCH)
                    .ok()
                    .map(|elapsed| {
                        let secs = elapsed.as_secs() as i64;
                        format_timestamp(secs)
                    })
            });

        let file_name = entry.file_name().to_string_lossy().to_string();
        let lower_name = file_name.to_lowercase();
        // Pasif dosya `mods/foo.jar.disabled` olarak durur; kayit `foo.jar` adiyla eslesir.
        let lookup = lower_name.strip_suffix(".disabled").unwrap_or(&lower_name);
        let (mut icon_url, display_name) = by_file_name
            .get(lookup)
            .map(|(icon, name)| (icon.clone(), Some(name.clone())))
            .unwrap_or((None, None));

        if icon_url.is_none() {
            let kind_trimmed = kind.trim();
            if kind_trimmed == "saves" && path.is_dir() {
                icon_url = local_image_data_url(&path.join("icon.png"));
            } else if kind_trimmed == "screenshots" {
                icon_url = local_image_data_url(&path);
            }
        }

        items.push(FolderEntry {
            name: file_name,
            path: path.display().to_string(),
            is_dir: path.is_dir(),
            size: metadata.map(|meta| meta.len()).unwrap_or(0),
            modified,
            icon_url,
            display_name,
        });
    }

    items.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });

    Ok(items)
}

fn format_timestamp(secs: i64) -> String {
    // Basit tarih bicimi: 2024-05-01 12:30 (yerel saat dilimi yok).
    let days = secs / 86_400;
    let rem = secs % 86_400;
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02}",
        rem / 3600,
        (rem % 3600) / 60
    )
}

/// Howard Hinnant takvim algoritmasi.
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// Klasor icindeki tek bir dosya/klasoru siler.
/// Buyuk klasorler arayuzu kilitlemesin diye ayri is parcaciginda calisir.
#[tauri::command(async)]
pub fn folder_delete(
    state: State<'_, AppState>,
    instance_id: String,
    kind: String,
    name: String,
) -> Result<(), AppError> {
    let record = instance(&state, &instance_id)?;
    let root = folder_root(Path::new(&record.game_directory), kind.trim())?;

    if name.contains(['/', '\\']) || name == "." || name == ".." {
        return Err(AppError::Other("Gecersiz dosya adi".to_string()));
    }

    let target = root.join(&name);
    let is_symlink = target.symlink_metadata().map(|m| m.file_type().is_symlink()).unwrap_or(false);
    if is_symlink {
        if target.is_dir() {
            std::fs::remove_dir(&target)?;
        } else {
            std::fs::remove_file(&target)?;
        }
        return Ok(());
    }
    if target.is_dir() {
        std::fs::remove_dir_all(&target)?;
    } else if target.is_file() {
        std::fs::remove_file(&target)?;
    } else {
        return Err(AppError::Other("Dosya bulunamadi".to_string()));
    }

    // Silinen mod/resource pack/shader kaydi da kaldirilir; Modlar sayfasinda
    // olmayan dosya "kurulu" gorunmesin.
    let relative = format!("{}/{}", kind.trim(), name);
    let _ = state.db.with_conn(|conn| {
        db::mods::delete_by_path(conn, &instance_id, &relative)
    });

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calendar_conversion_matches_unix_epoch() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(19_723), (2024, 1, 1));
    }
}
