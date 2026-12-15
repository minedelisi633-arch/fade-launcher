use std::path::PathBuf;

use tauri::{Manager, State};

use crate::db;
use crate::error::AppError;
use crate::java::{self, JavaDecision, JavaInfo};
use crate::state::AppState;

fn bundled_roots(state: &AppState) -> Vec<PathBuf> {
    let runtime = state.paths.minecraft.join("runtime");
    let Ok(entries) = std::fs::read_dir(&runtime) else {
        return Vec::new();
    };
    entries.flatten().map(|entry| entry.path()).collect()
}

/// Bilgisayardaki Java calisma zamanlari (Mojang runtime dahil).
/// Ayri is parcaciginda calisir: surum yoklamalari arayuzu kilitlemez.
#[tauri::command(async)]
pub fn java_list(state: State<'_, AppState>) -> Result<Vec<JavaInfo>, AppError> {
    Ok(java::detect(&bundled_roots(&state)))
}

/// Minecraft surumunun istedigi Java ana surumu.
#[tauri::command]
pub async fn java_required(
    state: State<'_, AppState>,
    minecraft_version: String,
) -> Result<u32, AppError> {
    java::required_major(&state.modrinth, &minecraft_version).await
}

/// Profil icin secilecek Java'yi belirler.
#[tauri::command]
pub async fn java_resolve(
    state: State<'_, AppState>,
    instance_id: String,
) -> Result<JavaDecision, AppError> {
    let instance = state
        .db
        .with_conn(|conn| db::instances::find(conn, &instance_id))?
        .ok_or_else(|| AppError::Other("Profil bulunamadi".to_string()))?;

    let required = java::required_major(&state.modrinth, &instance.minecraft_version).await?;
    let list = java::detect(&bundled_roots(&state));

    if let Some(path) = instance
        .java_path
        .as_deref()
        .filter(|value| !value.trim().is_empty())
    {
        match java::choose(&list, required, Some(path)) {
            Some(info) => {
                return Ok(JavaDecision {
                    path: info.path,
                    major: info.major,
                    required,
                    compatible: info.major == required,
                    source: "profile".to_string(),
                    message: if info.major == required {
                        format!("Profil Java {} kullaniyor", info.major)
                    } else {
                        format!(
                            "Profil Java {} kullaniyor; bu surum Java {} ister",
                            info.major, required
                        )
                    },
                });
            }
            None => {
                return Ok(JavaDecision {
                    path: path.to_string(),
                    major: 0,
                    required,
                    compatible: false,
                    source: "profile".to_string(),
                    message: "Profildeki Java yolu bulunamadi".to_string(),
                });
            }
        }
    }

    match java::choose(&list, required, None) {
        Some(info) => {
            let source = if info.bundled { "bundled" } else { "auto" };
            Ok(JavaDecision {
                path: info.path,
                major: info.major,
                required,
                compatible: info.major == required,
                source: source.to_string(),
                message: format!(
                    "Otomatik secildi: Java {} ({}){}",
                    info.major,
                    info.vendor,
                    if info.major == required {
                        ""
                    } else {
                        " - surum uyumsuz olabilir"
                    }
                ),
            })
        }
        None => Ok(JavaDecision {
            path: String::new(),
            major: 0,
            required,
            compatible: false,
            source: "missing".to_string(),
            message: format!(
                "Uygun Java bulunamadi. Kurulum sirasinda Mojang Java {} runtime'i indirilecek.",
                required
            ),
        }),
    }
}

/// Eksik Java runtime'ini Mojang'dan indirir ve listeyi yeniler.
#[tauri::command]
pub async fn java_prepare_runtime(
    app: tauri::AppHandle,
    instance_id: String,
) -> Result<Vec<JavaInfo>, AppError> {
    crate::install::ensure_runtime(&app, &instance_id).await?;

    let state = app.state::<AppState>();
    Ok(java::detect(&bundled_roots(&state)))
}

/// Tek bir java.exe dosyasini dogrular.
#[tauri::command(async)]
pub fn java_inspect(state: State<'_, AppState>, path: String) -> Result<Option<JavaInfo>, AppError> {
    let list = java::detect(&bundled_roots(&state));
    Ok(list
        .into_iter()
        .find(|info| info.path.eq_ignore_ascii_case(path.trim())))
}
