use std::collections::HashMap;
use std::sync::Mutex;

use crust_core::network::HttpClient;

use crate::game::GameManager;
use crate::install::InstallManager;
use crate::{db::Database, error::AppError, paths::DataPaths};

/// Modrinth ve authlib indirmelerinde gorunen uygulama adi.
const USER_AGENT: &str = "FadeLauncher/0.1.5";

/// Calisan Microsoft cihaz kodu akislari. Anahtar akis kimligidir.
#[derive(Default)]
pub struct PendingAuth {
    tasks: Mutex<HashMap<String, tauri::async_runtime::JoinHandle<()>>>,
}

impl PendingAuth {
    pub fn insert(&self, flow_id: String, handle: tauri::async_runtime::JoinHandle<()>) {
        if let Ok(mut tasks) = self.tasks.lock() {
            tasks.insert(flow_id, handle);
        }
    }

    /// Akisi iptal eder. Var olan akis yoksa false doner.
    pub fn abort(&self, flow_id: &str) -> bool {
        let handle = self
            .tasks
            .lock()
            .ok()
            .and_then(|mut tasks| tasks.remove(flow_id));

        match handle {
            Some(handle) => {
                handle.abort();
                true
            }
            None => false,
        }
    }

    pub fn remove(&self, flow_id: &str) {
        if let Ok(mut tasks) = self.tasks.lock() {
            tasks.remove(flow_id);
        }
    }
}

/// Tum komutlarin eristigi paylasilan durum.
/// Ag istemcileri tek ornek olarak tutulur, boylece baglanti havuzu paylasilir.
pub struct AppState {
    pub paths: DataPaths,
    pub db: Database,
    pub http: HttpClient,
    pub modrinth: reqwest::Client,
    pub installs: InstallManager,
    pub auth: PendingAuth,
    pub game: GameManager,
}

impl AppState {
    pub fn init(root: std::path::PathBuf) -> Result<Self, AppError> {
        let paths = DataPaths::ensure(root)?;
        let db = Database::open(&paths.database)?;
        let http = HttpClient::new()
            .map_err(|err| AppError::Minecraft(format!("HTTP istemcisi olusturulamadi: {err}")))?;

        let modrinth = reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .timeout(std::time::Duration::from_secs(30))
            .build()
            .map_err(|err| AppError::Other(format!("HTTP istemcisi olusturulamadi: {err}")))?;

        Ok(Self {
            paths,
            db,
            http,
            modrinth,
            installs: InstallManager::default(),
            auth: PendingAuth::default(),
            game: GameManager::default(),
        })
    }
}
