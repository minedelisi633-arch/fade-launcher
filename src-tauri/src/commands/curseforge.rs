use tauri::{AppHandle, Manager, State};

use crate::content::InstallReport;
use crate::curseforge;
use crate::error::AppError;
use crate::state::AppState;

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CurseForgeStatus {
    pub has_key: bool,
}

/// Ayarlarda CurseForge API anahtari var mi?
#[tauri::command]
pub fn curseforge_status(
    state: State<'_, AppState>,
) -> Result<CurseForgeStatus, AppError> {
    let value = crate::settings::load(&state.db, &state.paths.downloads_display())?;
    Ok(CurseForgeStatus {
        has_key: !value.curseforge_api_key.trim().is_empty(),
    })
}

/// CurseForge API anahtarini dogrular ve DPAPI ile sifreli olarak kaydeder.
/// Anahtar arayuze geri donmez.
#[tauri::command]
pub fn curseforge_set_key(
    state: State<'_, AppState>,
    key: String,
) -> Result<(), AppError> {
    let key = key.trim();
    if key.len() < 16 || key.len() > 200 || key.chars().any(char::is_whitespace) {
        return Err(AppError::Other(
            "CurseForge API anahtari gecersiz gorunuyor".to_string(),
        ));
    }

    let default_dir = state.paths.downloads_display();
    let mut value = crate::settings::load(&state.db, &default_dir)?;
    value.curseforge_api_key = key.to_string();
    crate::settings::save(&state.db, &value)?;
    Ok(())
}

#[tauri::command]
pub async fn curseforge_search(
    app: AppHandle,
    query: curseforge::CfQuery,
) -> Result<curseforge::CfSearchResult, AppError> {
    let key = curseforge::api_key(&app)?;
    let client = {
        let state = app.state::<AppState>();
        state.modrinth.clone()
    };
    curseforge::search(&client, &key, &query).await
}

#[tauri::command]
pub async fn curseforge_files(
    app: AppHandle,
    mod_id: String,
    game_version: Option<String>,
    loader: Option<String>,
) -> Result<Vec<curseforge::CfFileView>, AppError> {
    let key = curseforge::api_key(&app)?;
    let client = {
        let state = app.state::<AppState>();
        state.modrinth.clone()
    };
    let mod_id = mod_id
        .trim()
        .parse::<u64>()
        .map_err(|_| AppError::Other("Gecersiz CurseForge proje kimligi".to_string()))?;

    curseforge::files(
        &client,
        &key,
        mod_id,
        game_version.as_deref(),
        loader.as_deref(),
    )
    .await
}

#[tauri::command]
pub async fn curseforge_install(
    app: AppHandle,
    instance_id: String,
    mod_id: String,
    file_id: String,
) -> Result<InstallReport, AppError> {
    let mod_id = mod_id
        .trim()
        .parse::<u64>()
        .map_err(|_| AppError::Other("Gecersiz CurseForge proje kimligi".to_string()))?;
    let file_id = file_id
        .trim()
        .parse::<u64>()
        .map_err(|_| AppError::Other("Gecersiz CurseForge dosya kimligi".to_string()))?;

    curseforge::install(&app, &instance_id, mod_id, file_id).await
}
