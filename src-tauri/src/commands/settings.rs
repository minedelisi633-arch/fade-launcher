use tauri::State;

use crate::error::AppError;
use crate::settings::{self, LauncherSettings};
use crate::state::AppState;
// Not: Ham ayar kaydi IPC'ye acilmaz; sifreli anahtar alani da dahil.

#[tauri::command]
pub fn settings_get(state: State<'_, AppState>) -> Result<LauncherSettings, AppError> {
    let default_dir = state.paths.downloads_display();
    let mut value = settings::load(&state.db, &default_dir)?;
    // API anahtari arayuze gitmez; yalnizca backend kullanir.
    value.curseforge_api_key.clear();
    value.curseforge_api_key_sealed.clear();
    Ok(value)
}

/// Ayarlarin tamamini kaydeder ve kaydedilmis halini dondurur.
#[tauri::command]
pub fn settings_save(
    state: State<'_, AppState>,
    settings: LauncherSettings,
) -> Result<LauncherSettings, AppError> {
    settings::save(&state.db, &settings)
}

/// Tek bir ayari kaydeder. Yalnizca `theme` desteklenir; diger alanlar
/// `settings_save` ile kaydedilir. Ham anahtarlar IPC'ye acilmaz.
#[tauri::command]
pub fn settings_set(
    state: State<'_, AppState>,
    key: String,
    value: String,
) -> Result<(), AppError> {
    let key = key.trim();
    if key != "theme" {
        return Err(AppError::Other(
            "settings_set yalnizca tema icin kullanilir".to_string(),
        ));
    }
    if !matches!(
        value.trim(),
        "minecraft" | "midnight" | "violet" | "emerald" | "daylight"
    ) {
        return Err(AppError::Other("Gecersiz tema".to_string()));
    }

    let default_dir = state.paths.downloads_display();
    let mut current = settings::load(&state.db, &default_dir)?;
    current.theme = value.trim().to_string();
    settings::save(&state.db, &current)?;
    Ok(())
}
