use serde::Serialize;
use tauri::State;

use crate::db;
use crate::error::AppError;
use crate::paths::PathsReport;
use crate::state::AppState;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub name: String,
    pub version: String,
    pub identifier: String,
    pub platform: String,
    pub arch: String,
    pub profile: String,
}

impl AppInfo {
    pub fn current() -> Self {
        Self {
            name: "Fade Launcher".to_string(),
            version: env!("CARGO_PKG_VERSION").to_string(),
            identifier: "dev.fade.launcher".to_string(),
            platform: std::env::consts::OS.to_string(),
            arch: std::env::consts::ARCH.to_string(),
            profile: if cfg!(debug_assertions) {
                "development".to_string()
            } else {
                "release".to_string()
            },
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DatabaseHealth {
    pub schema_version: u32,
    pub instance_count: u32,
    pub setting_count: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HealthReport {
    pub app: AppInfo,
    pub database: DatabaseHealth,
    pub paths: PathsReport,
    pub writable: bool,
}

/// IPC'nin calistigini dogrulamak icin en kucuk komut.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryInfo {
    pub total_mb: u64,
    pub available_mb: u64,
    pub used_percent: u32,
}

/// Sistem belleği (Windows GlobalMemoryStatusEx).
#[tauri::command]
pub fn system_memory() -> Result<MemoryInfo, AppError> {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

    let mut status = MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
        ..unsafe { std::mem::zeroed() }
    };

    let ok = unsafe { GlobalMemoryStatusEx(&mut status) };
    if ok == 0 {
        return Err(AppError::Other(
            "Sistem bellegi okunamadi".to_string(),
        ));
    }

    Ok(MemoryInfo {
        total_mb: status.ullTotalPhys / (1024 * 1024),
        available_mb: status.ullAvailPhys / (1024 * 1024),
        used_percent: status.dwMemoryLoad,
    })
}

#[tauri::command]
pub fn ping() -> String {
    "pong".to_string()
}

#[tauri::command]
pub fn app_info() -> AppInfo {
    AppInfo::current()
}

/// Dis baglantiyi varsayilan tarayicida acar. Yalnizca bilinen https adreslerine izin verilir.
#[tauri::command]
pub fn open_url(url: String) -> Result<(), AppError> {
    let trimmed = url.trim();
    let parsed = reqwest::Url::parse(trimmed)
        .map_err(|_| AppError::Other("Gecersiz adres".to_string()))?;
    if parsed.scheme() != "https" {
        return Err(AppError::Other(
            "Yalnizca https adresleri acilabilir".to_string(),
        ));
    }
    let allowed = matches!(
        parsed.host_str(),
        Some("www.curseforge.com")
            | Some("curseforge.com")
            | Some("modrinth.com")
            | Some("www.modrinth.com")
            | Some("github.com")
    );
    if !allowed {
        return Err(AppError::Other("Bu adres icin izin yok".to_string()));
    }

    #[cfg(windows)]
    {
        std::process::Command::new("explorer.exe")
            .arg(trimmed)
            .spawn()
            .map_err(|err| AppError::Other(format!("Tarayici acilamadi: {err}")))?;
    }

    Ok(())
}

/// Acilista calisan temel kontroller: veritabani surumu, klasor izinleri, sayimlar.
#[tauri::command]
pub fn health_report(state: State<'_, AppState>) -> Result<HealthReport, AppError> {
    let schema_version = state.db.schema_version()?;
    let instance_count = state.db.with_conn(db::instances::count)?;
    let setting_count = state.db.with_conn(db::settings::count)?;
    let writable = state.paths.verify_writable()?;

    Ok(HealthReport {
        app: AppInfo::current(),
        database: DatabaseHealth {
            schema_version,
            instance_count,
            setting_count,
        },
        paths: state.paths.as_report(),
        writable,
    })
}
