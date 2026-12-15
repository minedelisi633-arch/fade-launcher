use tauri::State;

use crate::error::AppError;
use crate::minecraft::{self, VersionList};
use crate::state::AppState;

/// Mojang surum listesini getirir.
/// Bu komut ag erisimi yapar, bu yuzden async'dir ve UI'yi kilitlemez.
#[tauri::command]
pub async fn minecraft_versions(state: State<'_, AppState>) -> Result<VersionList, AppError> {
    let http = state.http.clone();
    minecraft::fetch_version_list(http).await
}
