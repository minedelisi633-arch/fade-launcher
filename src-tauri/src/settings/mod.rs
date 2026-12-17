use serde::{Deserialize, Serialize};

use crate::db::{settings, Database};
use crate::error::AppError;

/// Launcher ayarlari. Tum alanlar tek bir JSON kaydi olarak saklanir.
/// Eksik alanlar varsayilan degerle dolar; eski ayar kayitlari bozulmaz.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LauncherSettings {
    pub memory_min_mb: u32,
    pub memory_max_mb: u32,
    pub java_path: String,
    pub download_dir: String,
    pub theme: String,
    pub active_instance: Option<String>,
    /// Microsoft OAuth uygulama (istemci) kimligi. Bos ise yerlesik kimlik kullanilir.
    #[serde(default)]
    pub microsoft_client_id: String,
    /// Oyun kapaninca konsol sayfasi acilsin mi?
    #[serde(default = "default_true")]
    pub show_console_on_exit: bool,
    /// CurseForge API anahtari. Bos ise CurseForge aramasi kapalidir.
    /// Duz metin olarak yazilmaz: DPAPI ile sifrelenip ayri saklanir.
    #[serde(default)]
    pub curseforge_api_key: String,
    /// DPAPI ile sifrelenmis CurseForge anahtari (base64).
    /// Veritabanina yazilir; `load` donusunde bosaltilir, arayuze gitmez.
    #[serde(default)]
    pub curseforge_api_key_sealed: String,
    /// Oyun baslatilinca launcher davranisi: "minimize", "close" veya "keep".
    #[serde(default = "default_launch_behavior")]
    pub launch_behavior: String,
}

fn default_true() -> bool {
    true
}

fn default_launch_behavior() -> String {
    "minimize".to_string()
}

impl Default for LauncherSettings {
    fn default() -> Self {
        Self {
            memory_min_mb: 1024,
            memory_max_mb: 4096,
            java_path: String::new(),
            download_dir: String::new(),
            theme: "minecraft".to_string(),
            active_instance: None,
            microsoft_client_id: String::new(),
            show_console_on_exit: true,
            curseforge_api_key: String::new(),
            curseforge_api_key_sealed: String::new(),
            launch_behavior: "minimize".to_string(),
        }
    }
}

impl LauncherSettings {
    pub fn validate(&self) -> Result<(), AppError> {
        if self.memory_min_mb < 512 {
            return Err(AppError::Other("Minimum RAM en az 512 MB olmali".to_string()));
        }
        if self.memory_min_mb > self.memory_max_mb {
            return Err(AppError::Other(
                "Minimum RAM, maksimum RAM'den buyuk olamaz".to_string(),
            ));
        }
        if self.memory_max_mb > 32768 {
            return Err(AppError::Other(
                "Maksimum RAM 32768 MB'den buyuk olamaz".to_string(),
            ));
        }
        if !matches!(
            self.theme.as_str(),
            "minecraft" | "midnight" | "violet" | "emerald" | "daylight"
        ) {
            return Err(AppError::Other("Gecersiz tema".to_string()));
        }
        if !matches!(self.launch_behavior.as_str(), "minimize" | "close" | "keep") {
            return Err(AppError::Other("Gecersiz baslatma davranisi".to_string()));
        }
        Ok(())
    }
}

pub fn defaults(download_dir: &str) -> LauncherSettings {
    LauncherSettings {
        memory_min_mb: 1024,
        memory_max_mb: 4096,
        java_path: String::new(),
        download_dir: download_dir.to_string(),
        theme: "minecraft".to_string(),
        active_instance: None,
        microsoft_client_id: String::new(),
        show_console_on_exit: true,
        curseforge_api_key: String::new(),
        curseforge_api_key_sealed: String::new(),
        launch_behavior: "minimize".to_string(),
    }
}

const KEY: &str = "launcher_settings";

pub fn load(db: &Database, default_download_dir: &str) -> Result<LauncherSettings, AppError> {
    db.with_conn(|conn| {
        let raw = settings::get(conn, KEY)?;
        let mut value = match raw {
            Some(json) => serde_json::from_str::<LauncherSettings>(&json).unwrap_or_else(|err| {
                tracing::warn!(%err, "ayar kaydi okunamadi, varsayilanlar kullaniliyor");
                defaults(default_download_dir)
            }),
            None => defaults(default_download_dir),
        };

        // Indirme klasoru bos kalirsa varsayilana don.
        if value.download_dir.trim().is_empty() {
            value.download_dir = default_download_dir.to_string();
        }

        // Eski kayitlarda duz anahtar olabilir; ilk yuklemede sifreliye cevir.
        let mut needs_migration = false;
        if value.curseforge_api_key_sealed.trim().is_empty()
            && !value.curseforge_api_key.trim().is_empty()
        {
            if let Ok(sealed) = crate::crypto::protect(value.curseforge_api_key.trim()) {
                value.curseforge_api_key_sealed = sealed;
                needs_migration = true;
            }
        }

        // Anahtar sifreli saklanir; cozulen deger arayuze yalniz burada doner.
        let mut unprotect_failed = false;
        if !value.curseforge_api_key_sealed.trim().is_empty() {
            match crate::crypto::unprotect(&value.curseforge_api_key_sealed) {
                Ok(plain) => value.curseforge_api_key = plain,
                Err(error) => {
                    tracing::warn!(%error, "CurseForge anahtari cozulemedi");
                    value.curseforge_api_key.clear();
                    unprotect_failed = true;
                }
            }
            if !unprotect_failed {
                value.curseforge_api_key_sealed.clear();
            }
        }
        // Eski kayitta duz anahtar olabilir; kalici olarak sifreliye cevir.
        if needs_migration {
            let mut stored = value.clone();
            stored.curseforge_api_key.clear();
            if let Ok(sealed_again) = crate::crypto::protect(value.curseforge_api_key.trim()) {
                stored.curseforge_api_key_sealed = sealed_again;
                if let Ok(json) = serde_json::to_string(&stored) {
                    let _ = settings::set(conn, KEY, &json);
                }
            }
        }

        Ok(value)
    })
}

pub fn save(db: &Database, value: &LauncherSettings) -> Result<LauncherSettings, AppError> {
    value.validate()?;

    let mut stored = value.clone();
    // Anahtar duz metin olarak yazilmaz; DPAPI ile sifrelenip ayri alana konur.
    // Bos duz anahtar, mevcut sifreli anahtari silmez (kopyalama/form akislari
    // anahtari tasimaz); sifreli alan da bossa anahtar gercekten temizlenir.
    let plain = stored.curseforge_api_key.trim().to_string();
    let mut incoming_sealed = stored.curseforge_api_key_sealed.trim().to_string();
    if plain.is_empty() && incoming_sealed.is_empty() {
        // Front-end sealed alani tasimaz; mevcut kayittaki sifreli anahtari koru.
        if let Ok(Some(raw)) = db.with_conn(|conn| settings::get(conn, KEY)) {
            if let Ok(existing) = serde_json::from_str::<LauncherSettings>(&raw) {
                incoming_sealed = existing.curseforge_api_key_sealed;
            }
        }
    }
    stored.curseforge_api_key.clear();
    stored.curseforge_api_key_sealed = if plain.is_empty() {
        incoming_sealed
    } else {
        crate::crypto::protect(&plain)?
    };

    let json = serde_json::to_string(&stored)
        .map_err(|err| AppError::Other(format!("Ayarlar yazilamadi: {err}")))?;

    db.with_conn(|conn| settings::set(conn, KEY, &json))?;
    // Sifreli alani arayuze gonderme; duz anahtar yalniz bu donuste vardir.
    let mut returned = stored;
    returned.curseforge_api_key_sealed.clear();
    returned.curseforge_api_key = plain;
    Ok(returned)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_memory_values_are_valid() {
        let value = defaults("/tmp/fade");
        assert!(value.validate().is_ok());
        assert_eq!(value.theme, "minecraft");
    }

    #[test]
    fn min_memory_above_max_is_rejected() {
        let mut value = defaults("/tmp/fade");
        value.memory_min_mb = 8192;
        value.memory_max_mb = 4096;
        assert!(value.validate().is_err());
    }
}
