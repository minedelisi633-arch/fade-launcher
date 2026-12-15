use tauri::State;

use crate::announcements::{self, Announcement, AnnouncementFeed, AnnouncementsStatus};
use crate::error::AppError;
use crate::state::AppState;

/// Paylasilan duyurulari getirir. Arayuz herkes tarafindan okunabilir.
#[tauri::command]
pub async fn announcements_list(
    state: State<'_, AppState>,
) -> Result<AnnouncementFeed, AppError> {
    announcements::list(&state).await
}

/// Duyuru servisi ve admin durumu.
#[tauri::command]
pub fn announcements_status(
    state: State<'_, AppState>,
) -> Result<AnnouncementsStatus, AppError> {
    announcements::status(&state)
}

/// Yeni duyuru yayinlar. Backend admin hesabini ve servis anahtarini denetler.
#[tauri::command]
pub async fn admin_announcement_create(
    state: State<'_, AppState>,
    title: String,
    body: String,
) -> Result<Announcement, AppError> {
    announcements::create(&state, &title, &body).await
}

/// Duyuruyu siler. Backend admin hesabini ve servis anahtarini denetler.
#[tauri::command]
pub async fn admin_announcement_delete(
    state: State<'_, AppState>,
    id: i64,
) -> Result<(), AppError> {
    announcements::delete(&state, id).await
}

/// Duyuru servisi adresini ve anahtarlarini kaydeder (yalnizca admin).
#[tauri::command]
pub fn announcements_configure(
    state: State<'_, AppState>,
    url: String,
    anon_key: String,
    admin_key: Option<String>,
) -> Result<(), AppError> {
    announcements::configure(&state, &url, &anon_key, admin_key.as_deref())
}
