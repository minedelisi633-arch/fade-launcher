use std::path::{Path, PathBuf};

use serde::Serialize;
use tauri::{State};

use crate::db;
use crate::error::AppError;
use crate::game::{ExitInfo, LogLine, RunningGame};
use crate::state::AppState;

#[tauri::command]
pub fn game_state(
    state: State<'_, AppState>,
    instance_id: String,
) -> Result<Option<RunningGame>, AppError> {
    Ok(state.game.running(&instance_id))
}

#[tauri::command]
pub fn game_exit(
    state: State<'_, AppState>,
    instance_id: String,
) -> Result<Option<ExitInfo>, AppError> {
    Ok(state.game.last_exit(&instance_id))
}

/// Bellekteki log tamponu; bos ise en son log dosyasinin son satirlari okunur.
#[tauri::command]
pub fn game_log(
    state: State<'_, AppState>,
    instance_id: String,
) -> Result<Vec<LogLine>, AppError> {
    let buffer = state.game.buffer(&instance_id);
    if !buffer.is_empty() {
        return Ok(buffer);
    }

    let Some(path) = newest_log(&state, &instance_id)? else {
        return Ok(Vec::new());
    };

    // Tum dosyayi belleğe almak yerine yalnizca son ~256 KB okunur.
    let text = tail_text(&path, 256 * 1024)?;
    let lines: Vec<&str> = text.lines().rev().take(800).collect();

    Ok(lines
        .into_iter()
        .rev()
        .map(|line| LogLine {
            instance_id: instance_id.clone(),
            stream: "log".to_string(),
            level: if line.contains("ERROR") || line.contains("SEVERE") {
                "error".to_string()
            } else if line.contains("WARN") {
                "warn".to_string()
            } else {
                "info".to_string()
            },
            line: line.to_string(),
        })
        .collect())
}

/// Dosyanin son `max_bytes` baytini metin olarak okur. Kesik ilk satir atilir.
fn tail_text(path: &Path, max_bytes: u64) -> Result<String, AppError> {
    use std::io::{Read, Seek, SeekFrom};

    let mut file = std::fs::File::open(path)?;
    let len = file.metadata()?.len();
    let start = len.saturating_sub(max_bytes);
    file.seek(SeekFrom::Start(start))?;

    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    let text = String::from_utf8_lossy(&bytes).to_string();

    if start > 0 {
        if let Some(position) = text.find('\n') {
            return Ok(text[position + 1..].to_string());
        }
    }

    Ok(text)
}

fn newest_log(state: &AppState, instance_id: &str) -> Result<Option<PathBuf>, AppError> {
    let Ok(entries) = std::fs::read_dir(&state.paths.logs) else {
        return Ok(None);
    };

    let mut newest: Option<(std::time::SystemTime, PathBuf)> = None;
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_lowercase();
        if !name.starts_with(&instance_id.to_lowercase()) || !name.ends_with(".log") {
            continue;
        }
        let modified = entry
            .metadata()
            .and_then(|meta| meta.modified())
            .unwrap_or(std::time::SystemTime::UNIX_EPOCH);
        if newest.as_ref().map(|(t, _)| modified > *t).unwrap_or(true) {
            newest = Some((modified, entry.path()));
        }
    }
    Ok(newest.map(|(_, path)| path))
}

#[tauri::command]
pub fn game_stop(state: State<'_, AppState>, instance_id: String) -> Result<bool, AppError> {
    state.game.stop(&instance_id)
}

/// Canli log'u Downloads klasorune kopyalar (kaydet).
#[tauri::command]
pub fn game_log_save(
    state: State<'_, AppState>,
    instance_id: String,
) -> Result<String, AppError> {
    let path = state
        .game
        .log_path(&instance_id)
        .or(newest_log(&state, &instance_id)?);

    let source = path.ok_or_else(|| AppError::Other("Kaydedilecek log yok".to_string()))?;

    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|value| value.as_secs())
        .unwrap_or(0);
    let target = state
        .paths
        .downloads
        .join(format!("fade-log-{instance_id}-{stamp}.log"));

    std::fs::copy(&source, &target)?;
    Ok(target.display().to_string())
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CrashReport {
    pub name: String,
    pub path: String,
    pub size: u64,
    pub modified: Option<String>,
}

fn crash_dir(state: &AppState, instance_id: &str) -> Result<PathBuf, AppError> {
    let instance = state
        .db
        .with_conn(|conn| db::instances::find(conn, instance_id))?
        .ok_or_else(|| AppError::Other("Profil bulunamadi".to_string()))?;
    Ok(Path::new(&instance.game_directory).join("crash-reports"))
}

#[tauri::command]
pub fn crash_reports(
    state: State<'_, AppState>,
    instance_id: String,
) -> Result<Vec<CrashReport>, AppError> {
    let dir = crash_dir(&state, &instance_id)?;
    if !dir.exists() {
        return Ok(Vec::new());
    }

    let mut items = Vec::new();
    for entry in std::fs::read_dir(dir)?.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let metadata = entry.metadata().ok();
        let modified = metadata
            .as_ref()
            .and_then(|meta| meta.modified().ok())
            .and_then(|time| {
                time.duration_since(std::time::UNIX_EPOCH)
                    .ok()
                    .map(|elapsed| elapsed.as_secs().to_string())
            });

        items.push(CrashReport {
            name: entry.file_name().to_string_lossy().to_string(),
            path: path.display().to_string(),
            size: metadata.map(|meta| meta.len()).unwrap_or(0),
            modified,
        });
    }

    items.sort_by(|a, b| b.name.cmp(&a.name));
    Ok(items)
}

/// Crash raporunun ilk 20.000 karakteri.
#[tauri::command]
pub fn crash_read(
    state: State<'_, AppState>,
    instance_id: String,
    name: String,
) -> Result<String, AppError> {
    if name.contains(['/', '\\']) || name == "." || name == ".." {
        return Err(AppError::Other("Gecersiz rapor adi".to_string()));
    }
    let path = crash_dir(&state, &instance_id)?.join(&name);
    if !path.is_file() {
        return Err(AppError::Other("Rapor bulunamadi".to_string()));
    }
    let text = std::fs::read_to_string(path)?;
    Ok(text.chars().take(20_000).collect())
}

/// Aktif oyunun konsolu acilsin mi? (Ayarlar: showConsoleOnExit)
#[tauri::command]
pub fn game_running_any(state: State<'_, AppState>) -> Result<Option<RunningGame>, AppError> {
    Ok(state.game.running_list().into_iter().next())
}
