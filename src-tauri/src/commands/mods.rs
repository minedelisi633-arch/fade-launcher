use std::path::PathBuf;

use tauri::{AppHandle, Manager, State};

use crate::content::{self, DependencyPreviewItem, InstallReport, ModpackReport};
use crate::db;
use crate::db::mods::InstalledContent;
use crate::error::AppError;
use crate::modrinth::{self, Project, SearchQuery, SearchResult, Tag, Version};
use crate::state::AppState;

fn client(state: &AppState) -> reqwest::Client {
    state.modrinth.clone()
}

/// Modrinth aramasi: proje turu, kategori, surum ve yukleyici filtreleri.
#[tauri::command]
pub async fn modrinth_search(
    state: State<'_, AppState>,
    query: SearchQuery,
) -> Result<SearchResult, AppError> {
    modrinth::search(&client(&state), &query).await
}

#[tauri::command]
pub async fn modrinth_project(
    state: State<'_, AppState>,
    id: String,
) -> Result<Project, AppError> {
    modrinth::project(&client(&state), &id).await
}

/// Profil surumune/yukleyicisine gore filtrelenmis surum listesi.
#[tauri::command]
pub async fn modrinth_versions(
    state: State<'_, AppState>,
    id: String,
    game_version: Option<String>,
    loader: Option<String>,
) -> Result<Vec<Version>, AppError> {
    modrinth::versions(
        &client(&state),
        &id,
        game_version.as_deref(),
        loader.as_deref(),
    )
    .await
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Tags {
    pub categories: Vec<Tag>,
    pub loaders: Vec<Tag>,
    pub game_versions: Vec<modrinth::GameVersionTag>,
}

#[tauri::command]
pub async fn modrinth_tags(state: State<'_, AppState>) -> Result<Tags, AppError> {
    let client = client(&state);
    let (categories, loaders, game_versions) = tokio::join!(
        modrinth::categories(&client),
        modrinth::loaders(&client),
        modrinth::game_versions(&client)
    );

    Ok(Tags {
        categories: categories?,
        loaders: loaders?,
        game_versions: game_versions?,
    })
}

#[tauri::command]
pub fn mods_list(
    state: State<'_, AppState>,
    instance_id: String,
) -> Result<Vec<InstalledContent>, AppError> {
    state
        .db
        .with_conn(|conn| db::mods::list(conn, &instance_id))
}

fn game_dir(state: &AppState, instance_id: &str) -> Result<PathBuf, AppError> {
    let instance = state
        .db
        .with_conn(|conn| db::instances::find(conn, instance_id))?
        .ok_or_else(|| AppError::Other("Profil bulunamadi".to_string()))?;
    Ok(PathBuf::from(instance.game_directory))
}

/// Modrinth projesini (ve zorunlu bagimliliklarini) profile kurar.
#[tauri::command]
pub async fn mods_install(
    app: AppHandle,
    instance_id: String,
    project_id: String,
    version_id: Option<String>,
) -> Result<InstallReport, AppError> {
    content::install_project(&app, &instance_id, &project_id, version_id).await
}

/// Kurulum oncesi zorunlu bagimlilik listesini dondurur; dosya indirmez.
#[tauri::command]
pub async fn mods_dependency_preview(
    app: AppHandle,
    instance_id: String,
    project_id: String,
    version_id: Option<String>,
) -> Result<Vec<DependencyPreviewItem>, AppError> {
    content::dependency_preview(&app, &instance_id, &project_id, version_id).await
}

#[tauri::command]
pub async fn mods_update(app: AppHandle, id: String) -> Result<InstallReport, AppError> {
    content::update_content(&app, &id).await
}

/// Dosyayi `.disabled` uzantisiyla pasiflestirir veya geri acar.
#[tauri::command]
pub fn mods_toggle(
    state: State<'_, AppState>,
    id: String,
    enabled: bool,
) -> Result<InstalledContent, AppError> {
    let record = state
        .db
        .with_conn(|conn| db::mods::find(conn, &id))?
        .ok_or_else(|| AppError::Other("Icerik bulunamadi".to_string()))?;

    let dir = game_dir(&state, &record.instance_id)?;
    let current = dir.join(&record.relative_path);
    let disabled = dir.join(format!("{}.disabled", record.relative_path));

    if enabled {
        if disabled.is_file() && !current.is_file() {
            std::fs::rename(&disabled, &current)?;
        }
    } else if current.is_file() {
        std::fs::rename(&current, &disabled)?;
    }

    state
        .db
        .with_conn(|conn| db::mods::set_enabled(conn, &id, enabled))?;

    state
        .db
        .with_conn(|conn| db::mods::find(conn, &id))?
        .ok_or_else(|| AppError::Other("Icerik bulunamadi".to_string()))
}

#[tauri::command]
pub fn mods_delete(
    state: State<'_, AppState>,
    id: String,
    remove_file: Option<bool>,
) -> Result<(), AppError> {
    let record = state.db.with_conn(|conn| db::mods::delete(conn, &id))?;

    if remove_file.unwrap_or(true) {
        if let Ok(dir) = game_dir(&state, &record.instance_id) {
            for path in [
                dir.join(&record.relative_path),
                dir.join(format!("{}.disabled", record.relative_path)),
            ] {
                if path.is_file() {
                    let _ = std::fs::remove_file(path);
                }
            }
        }
    }

    Ok(())
}

/// .mrpack modpack kurar; override dosyalarini ve bagimliliklari isler.
#[tauri::command]
pub async fn modpack_install(
    app: AppHandle,
    instance_id: String,
    version_id: String,
) -> Result<ModpackReport, AppError> {
    content::install_modpack(&app, &instance_id, &version_id).await
}

/// Profildeki dosyalari dogrular; eksik dosyalari raporlar.
#[tauri::command(async)]
pub fn mods_verify(
    app: AppHandle,
    instance_id: String,
) -> Result<Vec<String>, AppError> {
    let state = app.state::<AppState>();
    let items = state
        .db
        .with_conn(|conn| db::mods::list(conn, &instance_id))?;
    let dir = game_dir(&state, &instance_id)?;

    let mut missing = Vec::new();
    for item in items {
        let active = dir.join(&item.relative_path);
        let disabled = dir.join(format!("{}.disabled", item.relative_path));
        if !active.is_file() && !disabled.is_file() {
            missing.push(item.name);
        }
    }
    Ok(missing)
}
