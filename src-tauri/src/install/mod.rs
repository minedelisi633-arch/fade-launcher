//! Profil kurulumu: surum dosyalari, Java calisma zamani ve mod yukleyici.
//!
//! Butun ag ve dosya isi `crust_core::launcher::Launch::prepare` tarafindadir.
//! Bu modul isi arka planda calistirir, ilerlemeyi olay olarak yollar ve
//! iptal/tekrar deneme icin kucuk bir yonetici tutar.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crust_core::authenticator::{Account, AccountMeta, AccountType};
use crust_core::foundation::events::{Event, EventHandler};
use crust_core::launcher::{Launch, LoaderKind, LoaderOptions, MemoryOptions};
use tauri::{AppHandle, Emitter, Manager};

use crate::db;
use crate::error::AppError;
use crate::state::AppState;

/// Frontend'in dinledigi olay adi.
pub const EVENT: &str = "install://progress";

const EMIT_INTERVAL: Duration = Duration::from_millis(150);

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallProgress {
    pub profile_id: String,
    /// preparing | checking | downloading | finalizing | done | error | cancelled
    pub phase: String,
    pub percent: f64,
    pub downloaded: u64,
    pub total: u64,
    pub speed: f64,
    pub eta_seconds: Option<f64>,
    pub files_checked: u32,
    pub files_total: u32,
    pub message: String,
}

struct TaskProgress {
    profile_id: String,
    phase: &'static str,
    percent: f64,
    downloaded: u64,
    total: u64,
    speed: f64,
    eta_seconds: Option<f64>,
    files_checked: u32,
    files_total: u32,
    message: String,
    last_emit: Instant,
}

impl TaskProgress {
    fn new(profile_id: &str) -> Self {
        Self {
            profile_id: profile_id.to_string(),
            phase: "preparing",
            percent: 0.0,
            downloaded: 0,
            total: 0,
            speed: 0.0,
            eta_seconds: None,
            files_checked: 0,
            files_total: 0,
            message: "Hazırlanıyor".to_string(),
            last_emit: Instant::now() - EMIT_INTERVAL,
        }
    }

    fn snapshot(&self) -> InstallProgress {
        InstallProgress {
            profile_id: self.profile_id.clone(),
            phase: self.phase.to_string(),
            percent: self.percent,
            downloaded: self.downloaded,
            total: self.total,
            speed: self.speed,
            eta_seconds: self.eta_seconds,
            files_checked: self.files_checked,
            files_total: self.files_total,
            message: self.message.clone(),
        }
    }
}

/// Calisan kurulumlar. Anahtar profil kimligidir.
#[derive(Default)]
pub struct InstallManager {
    tasks: Mutex<HashMap<String, tauri::async_runtime::JoinHandle<()>>>,
}

impl InstallManager {
    pub fn is_running(&self, profile_id: &str) -> bool {
        self.tasks
            .lock()
            .map(|tasks| tasks.contains_key(profile_id))
            .unwrap_or(false)
    }

    /// Gorev baslamadan once yeri ayirir; yarisi kapatir.
    fn try_reserve(&self, profile_id: &str) -> bool {
        if let Ok(mut tasks) = self.tasks.lock() {
            if tasks.contains_key(profile_id) {
                return false;
            }
            tasks.insert(profile_id.to_string(), tauri::async_runtime::spawn(async {}));
            return true;
        }
        false
    }

    fn set_handle(&self, profile_id: &str, handle: tauri::async_runtime::JoinHandle<()>) {
        if let Ok(mut tasks) = self.tasks.lock() {
            tasks.insert(profile_id.to_string(), handle);
        }
    }

    fn remove(&self, profile_id: &str) {
        if let Ok(mut tasks) = self.tasks.lock() {
            tasks.remove(profile_id);
        }
    }

    /// Kurulumu iptal eder. Gorev durdurulur; yarim dosyalar bir sonraki
    /// kurulumda SHA-1 kontrolunden gecemedigi icin yeniden indirilir.
    fn abort(&self, profile_id: &str) -> bool {
        let handle = self
            .tasks
            .lock()
            .ok()
            .and_then(|mut tasks| tasks.remove(profile_id));

        match handle {
            Some(handle) => {
                handle.abort();
                true
            }
            None => false,
        }
    }
}

fn emit_progress(app: &AppHandle, progress: &mut TaskProgress, force: bool) {
    let now = Instant::now();
    if !force && now.duration_since(progress.last_emit) < EMIT_INTERVAL {
        return;
    }
    progress.last_emit = now;
    let _ = app.emit(EVENT, progress.snapshot());
}

fn handle_event(app: &AppHandle, shared: &Arc<Mutex<TaskProgress>>, event: Event) {
    let Ok(mut progress) = shared.lock() else {
        return;
    };

    match event {
        Event::Progress {
            downloaded,
            total,
            element,
        } => {
            progress.phase = "downloading";
            progress.downloaded = downloaded;
            progress.total = total;
            progress.percent = if total > 0 {
                (downloaded as f64 / total as f64) * 100.0
            } else {
                0.0
            };
            progress.files_checked = 0;
            progress.files_total = 0;
            progress.message = element;
        }
        Event::Check {
            checked,
            total,
            element,
        } => {
            progress.phase = "checking";
            progress.files_checked = checked as u32;
            progress.files_total = total as u32;
            progress.percent = if total > 0 {
                (checked as f64 / total as f64) * 100.0
            } else {
                0.0
            };
            progress.message = element;
        }
        Event::Speed(speed) => {
            progress.speed = speed;
        }
        Event::Estimated(seconds) => {
            progress.eta_seconds = Some(seconds);
        }
        Event::Extract(name) | Event::Patch(name) => {
            progress.phase = "finalizing";
            progress.files_checked = 0;
            progress.files_total = 0;
            progress.message = name;
        }
        Event::Error(message) => {
            tracing::warn!(%message, "kurulum olayi hatasi");
            progress.message = message;
        }
    }

    emit_progress(app, &mut progress, false);
}

/// Cevrimdisi bir hesap olusturur. Kurulum icin giris gerekmez.
fn offline_account() -> Account {
    Account {
        access_token: String::new(),
        client_token: String::new(),
        uuid: String::new(),
        name: "FadePlayer".to_string(),
        refresh_token: None,
        user_properties: "{}".to_string(),
        meta: AccountMeta::offline(AccountType::Mojang, false),
        xbox_account: None,
        profile: Default::default(),
        client_id: None,
        user_info: None,
    }
}

fn loader_kind(value: &str) -> Option<LoaderKind> {
    LoaderKind::parse(value)
}

fn sanitize(value: &str) -> String {
    value
        .chars()
        .map(|ch| if ch.is_ascii_alphanumeric() || ch == '.' || ch == '-' || ch == '_' { ch } else { '_' })
        .collect()
}

/// Kurulumu arka planda baslatir. Ayni profil icin ikinci istek reddedilir.
pub fn start(app: AppHandle, profile_id: String) -> Result<(), AppError> {
    let state = app.state::<AppState>();

    let instance = state
        .db
        .with_conn(|conn| db::instances::find(conn, &profile_id))?
        .ok_or_else(|| AppError::Other("Profil bulunamadi".to_string()))?;

    if !state.installs.try_reserve(&profile_id) {
        return Err(AppError::Other(
            "Bu profil icin kurulum zaten calisiyor".to_string(),
        ));
    }

    tracing::info!(
        instance_id = %instance.id,
        version = %instance.minecraft_version,
        loader = %instance.loader,
        "kurulum baslatildi"
    );

    let shared = Arc::new(Mutex::new(TaskProgress::new(&profile_id)));
    let task_app = app.clone();
    let task_id = profile_id.clone();
    let task_progress = shared.clone();

    let handle = tauri::async_runtime::spawn(async move {
        {
            if let Ok(mut initial) = task_progress.lock() {
                emit_progress(&task_app, &mut initial, true);
            }
        }

        let result = run_install(task_app.clone(), task_id.clone(), task_progress.clone()).await;

        let state = task_app.state::<AppState>();

        match &result {
            Ok(()) => {
                if let Err(error) = state
                    .db
                    .with_conn(|conn| db::instances::set_installed(conn, &task_id, true))
                {
                    tracing::error!(%error, "kurulum durumu kaydedilemedi");
                }
            }
            Err(error) => {
                tracing::warn!(%error, instance_id = %task_id, "kurulum basarisiz");
            }
        }

        if let Ok(mut progress) = task_progress.lock() {
            progress.phase = match &result {
                Ok(()) => "done",
                Err(_) => "error",
            };
            progress.percent = if result.is_ok() { 100.0 } else { progress.percent };
            progress.eta_seconds = None;
            progress.speed = 0.0;
            progress.files_checked = 0;
            progress.files_total = 0;
            progress.message = match &result {
                Ok(()) => "Kurulum tamamlandı".to_string(),
                Err(error) => error.to_string(),
            };
            emit_progress(&task_app, &mut progress, true);
        }

        state.installs.remove(&task_id);
    });

    state.installs.set_handle(&profile_id, handle);
    Ok(())
}

/// Profil icin Mojang Java runtime'ini indirir (java yolu bos birakilir).
/// Kurulum zaten yapildiysa yalnizca eksik runtime indirilir.
pub async fn ensure_runtime(app: &AppHandle, profile_id: &str) -> Result<(), AppError> {
    let (instance, shared_root, http) = {
        let state = app.state::<AppState>();
        let instance = state
            .db
            .with_conn(|conn| db::instances::find(conn, profile_id))?
            .ok_or_else(|| AppError::Other("Profil bulunamadi".to_string()))?;
        (
            instance,
            state.paths.minecraft.clone(),
            state.http.clone(),
        )
    };

    let mut options =
        crust_core::launcher::LaunchOptions::new(shared_root, instance.minecraft_version.clone());
    // Profilin gercek oyun klasoru: dogrulama ve indirme oraya bakar.
    options.instance = Some(instance.game_directory.clone());
    options.download_concurrency = 8;
    // java.path bilincli olarak bos: crust_core uygun runtime'i indirir.

    Launch::new(options, offline_account())
        .map_err(|error| AppError::Minecraft(format!("Java hazirlanamadi: {error}")))?
        .with_http(http)
        .prepare()
        .await
        .map_err(|error| AppError::Minecraft(format!("Java indirilemedi: {error}")))?;

    Ok(())
}

/// Calisan kurulumu iptal eder.
pub fn cancel(app: &AppHandle, profile_id: &str) -> bool {
    let state = app.state::<AppState>();
    let cancelled = state.installs.abort(profile_id);

    if cancelled {
        tracing::info!(instance_id = %profile_id, "kurulum iptal edildi");
        let _ = app.emit(
            EVENT,
            InstallProgress {
                profile_id: profile_id.to_string(),
                phase: "cancelled".to_string(),
                percent: 0.0,
                downloaded: 0,
                total: 0,
                speed: 0.0,
                eta_seconds: None,
                files_checked: 0,
                files_total: 0,
                message: "Kurulum iptal edildi".to_string(),
            },
        );
    }

    cancelled
}

async fn run_install(
    app: AppHandle,
    profile_id: String,
    shared: Arc<Mutex<TaskProgress>>,
) -> Result<(), AppError> {
    let (instance, shared_root, http) = {
        let state = app.state::<AppState>();
        let instance = state
            .db
            .with_conn(|conn| db::instances::find(conn, &profile_id))?
            .ok_or_else(|| AppError::Other("Profil bulunamadi".to_string()))?;

        (instance, state.paths.minecraft.clone(), state.http.clone())
    };

    std::fs::create_dir_all(&shared_root)?;

    let mut options = crust_core::launcher::LaunchOptions::new(
        shared_root,
        instance.minecraft_version.clone(),
    );
    // Profilin gercek oyun klasoru. Ayni dosyalar baslatmada da buradan dogrulanir.
    options.instance = Some(instance.game_directory.clone());
    options.download_concurrency = 8;
    options.memory = MemoryOptions {
        min: format!("{}M", instance.memory_min_mb),
        max: format!("{}M", instance.memory_max_mb),
    };
    options.java.path = instance
        .java_path
        .as_ref()
        .map(PathBuf::from)
        .filter(|path| path.is_file());

    if let Some(kind) = loader_kind(&instance.loader) {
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

    let event_app = app.clone();
    let event_progress = shared.clone();
    let events: EventHandler = Arc::new(move |event| {
        handle_event(&event_app, &event_progress, event);
    });

    let launch = Launch::new(options, offline_account())
        .map_err(|error| AppError::Minecraft(format!("Kurulum hazirlanamadi: {error}")))?
        .with_http(http)
        .with_events(events);

    launch
        .prepare()
        .await
        .map_err(|error| AppError::Minecraft(format!("Kurulum basarisiz: {error}")))?;

    Ok(())
}
