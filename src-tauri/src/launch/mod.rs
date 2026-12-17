//! Oyun baslatma: secili profil ve hesap ile Minecraft JVM'ini calistirir.
//!
//! Ely.by hesabinda `authlib-injector` javaagent olarak JVM argumanlarina eklenir.
//! Boylece oyun, Ely.by oturum sunucusunu kullanir.

use std::path::PathBuf;

use crust_core::authenticator::Account;
use crust_core::launcher::{Launch, LaunchOptions, LoaderKind, LoaderOptions, MemoryOptions};
use tauri::{AppHandle, Manager};

use crate::auth;
use crate::db;
use crate::error::AppError;
use crate::settings;
use crate::state::AppState;

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchResult {
    pub pid: u32,
    pub instance: String,
    pub account: String,
    pub kind: String,
    /// Ely.by icin eklenen javaagent argumanlari (gizli deger icermez).
    pub agent: Option<String>,
}

pub async fn start(app: AppHandle, instance_id: &str) -> Result<LaunchResult, AppError> {
    let (state_root, http, instance, settings_value, account_id) = {
        let state = app.state::<AppState>();
        let instance = state
            .db
            .with_conn(|conn| db::instances::find(conn, instance_id))?
            .ok_or_else(|| AppError::Other("Profil bulunamadi".to_string()))?;

        if !instance.installed {
            return Err(AppError::Other(
                "Profil henuz kurulmadi. Once kurulumu tamamlayin.".to_string(),
            ));
        }

        let settings_value = settings::load(&state.db, &state.paths.downloads_display())?;
        let account_id = state
            .db
            .with_conn(db::accounts::default_account)?
            .ok_or_else(|| AppError::Other("Hesap eklenmedi. Hesaplar sayfasindan ekleyin.".to_string()))?
            .id;

        (
            state.paths.minecraft.clone(),
            state.http.clone(),
            instance,
            settings_value,
            account_id,
        )
    };
    // Token gerekirse yenile (Microsoft).
    let mut account = {
        let state = app.state::<AppState>();
        let (_, account) = auth::load(&state, &account_id)?;
        account
    };
    let summary = {
        let state = app.state::<AppState>();
        state
            .db
            .with_conn(|conn| db::accounts::find(conn, &account_id))?
            .ok_or_else(|| AppError::Other("Hesap bulunamadi".to_string()))?
    };

    if summary.kind == auth::KIND_MICROSOFT && account.is_expired() {
        let client_id = {
            let state = app.state::<AppState>();
            state.db.with_conn(|conn| db::accounts::client_id(conn, &account_id))?
        };
        let refreshed = {
            let state = app.state::<AppState>();
            auth::refresh_microsoft(&state, &account_id, client_id).await?
        };
        account = refreshed;
    }

    let mut options = LaunchOptions::new(state_root, instance.minecraft_version.clone());
    options.instance = Some(instance.game_directory.clone());
    options.detached = false;
    options.download_concurrency = 8;
    options.memory = MemoryOptions {
        min: format!("{}M", instance.memory_min_mb),
        max: format!("{}M", instance.memory_max_mb),
    };

    let java = instance
        .java_path
        .clone()
        .filter(|value| !value.trim().is_empty())
        .or_else(|| {
            let global = settings_value.java_path.trim().to_string();
            (!global.is_empty()).then_some(global)
        })
        .map(PathBuf::from)
        .filter(|path| path.is_file());
    options.java.path = java;

    if let Some(kind) = LoaderKind::parse(&instance.loader) {
        let build = instance
            .loader_version
            .clone()
            .unwrap_or_else(|| "latest".to_string());
        options.loader = LoaderOptions {
            path: format!("loader/{}-{}", kind.name(), sanitize(&build)),
            kind: Some(kind),
            build,
            enable: true,
        };
    }

    let mut agent = None;
    if summary.kind == auth::KIND_ELYBY {
        let args = {
            let state = app.state::<AppState>();
            auth::elyby_jvm_args(&state).await?
        };
        agent = args.first().cloned();
        options.jvm_args.extend(args);
    }

    let launch = Launch::new(options, account.clone())
        .map_err(|error| AppError::Minecraft(format!("Oyun hazirlanamadi: {error}")))?
        .with_http(http);

    let prepared = launch
        .prepare()
        .await
        .map_err(|error| AppError::Minecraft(format!("Oyun hazirlanamadi: {error}")))?;
    let plan = launch
        .plan(&prepared)
        .map_err(|error| AppError::Minecraft(format!("Baslatma argumanlari hazirlanamadi: {error}")))?;

    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|value| value.as_secs())
        .unwrap_or(0);
    let log_path = {
        let state = app.state::<AppState>();
        state
            .paths
            .logs
            .join(format!("{}-{stamp}.log", instance.id))
    };

    let pid = crate::game::spawn(&app, instance_id, &plan, log_path)?;

    {
        let state = app.state::<AppState>();
        let _ = state
            .db
            .with_conn(|conn| db::instances::touch_last_played(conn, instance_id));
        let _ = state
            .db
            .with_conn(|conn| db::accounts::touch(conn, &account_id));
    }

    tracing::info!(
        pid,
        instance = %instance.name,
        account = %summary.name,
        kind = %summary.kind,
        "oyun baslatildi"
    );

    // Oyun acilinca launcher davranisi.
    match settings_value.launch_behavior.as_str() {
        "close" => {
            app.exit(0);
        }
        "minimize" => {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.minimize();
            }
        }
        _ => {}
    }

    Ok(LaunchResult {
        pid,
        instance: instance.name,
        account: summary.name,
        kind: summary.kind,
        agent,
    })
}

fn sanitize(value: &str) -> String {
    value
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || ch == '.' || ch == '-' || ch == '_' {
                ch
            } else {
                '_'
            }
        })
        .collect()
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    /// Profilin oyun klasoru tam yol olarak verilir; paylasilan kok klasorune eklenmemeli.
    #[test]
    fn absolute_instance_dir_overrides_root() {
        let root = PathBuf::from(r"C:\Users\test\AppData\Roaming\dev.fade.launcher\minecraft");
        let game = r"C:\Users\test\AppData\Roaming\dev.fade.launcher\instances\abc";

        let mut options = LaunchOptions::new(root, "1.21.1");
        options.instance = Some(game.to_string());

        assert_eq!(options.game_dir(), PathBuf::from(game));
    }
}

/// Testlerde ve dis arayuzde hesap tipini okumak icin.
#[allow(dead_code)]
pub fn account_kind(account: &Account) -> &'static str {
    match account.meta.kind {
        crust_core::authenticator::AccountType::Xbox => auth::KIND_MICROSOFT,
        crust_core::authenticator::AccountType::AzAuth => auth::KIND_ELYBY,
        crust_core::authenticator::AccountType::Mojang => auth::KIND_OFFLINE,
    }
}
