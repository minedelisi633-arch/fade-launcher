pub mod announcements;
pub mod auth;
pub mod commands;
pub mod content;
pub mod crypto;
pub mod curseforge;
pub mod db;
pub mod error;
pub mod game;
pub mod install;
pub mod java;
pub mod launch;
pub mod minecraft;
pub mod modrinth;
pub mod paths;
pub mod settings;
pub mod state;

use tauri::Manager;
use tracing_subscriber::EnvFilter;

/// Launcher veri klasoru: `%APPDATA%\.fadelauncher`.
/// Eski surumler `dev.fade.launcher` klasorunu kullaniyordu; veri kaybolmasin diye
/// yeni klasor yoksa bir kez tasinir (tasinamazsa kopyalanir).
fn prepare_data_root(app: &tauri::App) -> Result<std::path::PathBuf, Box<dyn std::error::Error>> {
    let roaming = app.path().data_dir()?;
    let root = roaming.join(".fadelauncher");
    let legacy = roaming.join("dev.fade.launcher");

    if !root.exists() && legacy.exists() {
        match std::fs::rename(&legacy, &root) {
            Ok(()) => tracing::info!(
                from = %legacy.display(),
                to = %root.display(),
                "veri klasoru tasindi"
            ),
            Err(error) => {
                tracing::warn!(%error, "veri klasoru tasinamadi, kopyalanacak");
                if let Err(copy_error) = copy_tree(&legacy, &root) {
                    tracing::warn!(%copy_error, "veri klasoru kopyalanamadi");
                }
            }
        }
    }

    Ok(root)
}

/// Eski veri klasorunu gosteren kayitli yollari yeni klasore cevirir.
/// Veritabani tasindiginda profil klasorleri ve indirme klasoru eski yolu tutabilir.
fn repair_legacy_paths(state: &state::AppState, legacy: &std::path::Path, root: &std::path::Path) {
    if legacy.exists() {
        return;
    }

    let old = legacy.display().to_string();
    let new = root.display().to_string();
    let prefix = format!("{old}%");
    let offset = old.len() as i64 + 1;

    let updated = state.db.with_conn(|conn| {
        let changed = conn.execute(
            "UPDATE instances SET game_directory = ?1 || substr(game_directory, ?2) \
             WHERE game_directory LIKE ?3",
            rusqlite::params![new, offset, prefix],
        )?;
        Ok(changed)
    });

    match updated {
        Ok(0) => {}
        Ok(count) => tracing::info!(count, "profil yollari yeni klasore cevrildi"),
        Err(error) => tracing::warn!(%error, "profil yollari guncellenemedi"),
    }

    let default_downloads = state.paths.downloads_display();
    if let Ok(mut value) = crate::settings::load(&state.db, &default_downloads) {
        if value.download_dir.starts_with(&old) {
            value.download_dir = value.download_dir.replacen(&old, &new, 1);
            if let Err(error) = crate::settings::save(&state.db, &value) {
                tracing::warn!(%error, "indirme klasoru guncellenemedi");
            }
        }
    }
}

fn copy_tree(source: &std::path::Path, target: &std::path::Path) -> std::io::Result<()> {
    std::fs::create_dir_all(target)?;
    for entry in std::fs::read_dir(source)? {
        let entry = entry?;
        let path = entry.path();
        let destination = target.join(entry.file_name());
        if path.is_dir() {
            copy_tree(&path, &destination)?;
        } else {
            std::fs::copy(&path, &destination)?;
        }
    }
    Ok(())
}

fn init_tracing() {
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("fade_launcher_lib=info,warn"));

    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(false)
        .try_init();
}

/// Acilista guncelleme kontrol eder; varsa arka planda indirip kurar.
/// Hata uygulamanin acilmasini engellemez, yalnizca loga yazilir.
fn spawn_auto_update(app: tauri::AppHandle) {
    tauri::async_runtime::spawn(async move {
        use tauri_plugin_updater::UpdaterExt;

        let updater = match app.updater() {
            Ok(updater) => updater,
            Err(error) => {
                tracing::warn!(%error, "guncelleme denetleyicisi baslatilamadi");
                return;
            }
        };

        match updater.check().await {
            Ok(Some(update)) => {
                tracing::info!(version = %update.version, "guncelleme bulundu, indiriliyor");
                if let Err(error) = update.download_and_install(|_, _| {}, || {}).await {
                    tracing::warn!(%error, "guncelleme kurulamadi");
                }
            }
            Ok(None) => tracing::info!("guncelleme yok"),
            Err(error) => tracing::warn!(%error, "guncelleme kontrol edilemedi"),
        }
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    init_tracing();

    tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let data_dir = prepare_data_root(app)?;
            let legacy_dir = app.path().data_dir()?.join("dev.fade.launcher");
            let state = state::AppState::init(data_dir.clone())?;
            repair_legacy_paths(&state, &legacy_dir, &data_dir);

            tracing::info!(
                root = %state.paths.root.display(),
                "Fade Launcher baslatildi"
            );

            app.manage(state);
            spawn_auto_update(app.handle().clone());

            // Sistem tepsisi: pencere gizlendiginde geri getirmek icin.
            let tray_handle = app.handle().clone();
            if let Some(icon) = app.default_window_icon().cloned() {
                let _ = tauri::tray::TrayIconBuilder::new()
                    .icon(icon)
                    .on_tray_icon_event(move |_tray, event| {
                        if let tauri::tray::TrayIconEvent::Click { .. } = event {
                            if let Some(window) = tray_handle.get_webview_window("main") {
                                let _ = window.show();
                                let _ = window.unminimize();
                                let _ = window.set_focus();
                            }
                        }
                    })
                    .build(app);
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::system::ping,
            commands::system::app_info,
            commands::system::health_report,
            commands::system::open_url,
            commands::settings::settings_get,
            commands::settings::settings_save,
            commands::settings::settings_set,
            commands::instances::instances_list,
            commands::instances::instances_get,
            commands::instances::instances_create,
            commands::instances::instances_update,
            commands::instances::instances_copy,
            commands::instances::instances_delete,
            commands::instances::instances_install,
            commands::instances::instances_install_cancel,
            commands::instances::instances_launch,
            commands::accounts::accounts_list,
            commands::accounts::accounts_offline_add,
            commands::accounts::accounts_elyby_login,
            commands::accounts::accounts_microsoft_begin,
            commands::accounts::accounts_microsoft_cancel,
            commands::accounts::auth_open_window,
            commands::accounts::auth_close_window,
            commands::accounts::accounts_refresh,
            commands::accounts::accounts_set_default,
            commands::accounts::accounts_delete,
            commands::accounts::authlib_injector_status,
            commands::java::java_list,
            commands::java::java_required,
            commands::java::java_resolve,
            commands::java::java_prepare_runtime,
            commands::java::java_inspect,
            commands::system::system_memory,
            commands::files::instance_folders,
            commands::files::open_folder,
            commands::files::folder_entries,
            commands::files::folder_delete,
            commands::game::game_state,
            commands::game::game_exit,
            commands::game::game_log,
            commands::game::game_stop,
            commands::game::game_log_save,
            commands::game::crash_reports,
            commands::game::crash_read,
            commands::game::game_running_any,
            commands::minecraft::minecraft_versions,
            commands::mods::modrinth_search,
            commands::mods::modrinth_project,
            commands::mods::modrinth_versions,
            commands::mods::modrinth_tags,
            commands::mods::mods_list,
            commands::mods::mods_install,
            commands::mods::mods_dependency_preview,
            commands::mods::mods_update,
            commands::mods::mods_toggle,
            commands::mods::mods_delete,
            commands::mods::modpack_install,
            commands::mods::mods_verify,
            commands::curseforge::curseforge_status,
            commands::curseforge::curseforge_set_key,
            commands::curseforge::curseforge_search,
            commands::curseforge::curseforge_files,
            commands::curseforge::curseforge_install,
            commands::announcements::announcements_list,
            commands::announcements::announcements_status,
            commands::announcements::admin_announcement_create,
            commands::announcements::admin_announcement_delete,
            commands::announcements::announcements_configure,
        ])
        .run(tauri::generate_context!())
        .expect("Fade Launcher baslatilamadi");
}
