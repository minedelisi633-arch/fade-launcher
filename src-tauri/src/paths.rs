use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::error::AppError;

/// Launcher'in disk uzerindeki tum klasorlerini tek yerden yonetir.
/// Frontend bu yollari sadece gostermek icin alir, dosya islemi yapmaz.
#[derive(Debug, Clone)]
pub struct DataPaths {
    pub root: PathBuf,
    pub database: PathBuf,
    pub instances: PathBuf,
    pub java: PathBuf,
    pub downloads: PathBuf,
    pub logs: PathBuf,
    /// Oyun dosyalarinin paylasilan kok klasoru (libraries, assets, versions, java).
    pub minecraft: PathBuf,
    /// authlib-injector jar dosyalari.
    pub authlib: PathBuf,
}

impl DataPaths {
    /// Verilen kok klasor altinda gerekli klasorleri olusturur.
    pub fn ensure(root: PathBuf) -> Result<Self, AppError> {
        let paths = Self {
            database: root.join("launcher.db"),
            instances: root.join("instances"),
            java: root.join("java"),
            downloads: root.join("downloads"),
            logs: root.join("logs"),
            minecraft: root.join("minecraft"),
            authlib: root.join("authlib"),
            root,
        };

        for dir in [
            &paths.root,
            &paths.instances,
            &paths.java,
            &paths.downloads,
            &paths.logs,
            &paths.minecraft,
            &paths.authlib,
        ] {
            std::fs::create_dir_all(dir)?;
        }

        Ok(paths)
    }

    pub fn root_display(&self) -> String {
        self.root.display().to_string()
    }

    pub fn database_display(&self) -> String {
        self.database.display().to_string()
    }

    pub fn instances_display(&self) -> String {
        self.instances.display().to_string()
    }

    pub fn downloads_display(&self) -> String {
        self.downloads.display().to_string()
    }

    /// Klasorun yazilabilir oldugunu kucuk bir dosya ile dogrular.
    pub fn verify_writable(&self) -> Result<bool, AppError> {
        let probe = self.root.join(".write-check");
        std::fs::write(&probe, b"ok")?;
        std::fs::remove_file(&probe)?;
        Ok(true)
    }

    /// Yeni bir instance icin klasor yolu uretir ve klasoru olusturur.
    /// Klasor adi profil adindan uretilir; ayni ad varsa sonuna numara eklenir.
    pub fn instance_dir(&self, name: &str) -> Result<PathBuf, AppError> {
        let base = sanitize_folder_name(name);
        let mut candidate = self.instances.join(&base);
        let mut counter = 2;
        while candidate.exists() {
            candidate = self.instances.join(format!("{base} ({counter})"));
            counter += 1;
        }
        std::fs::create_dir_all(&candidate)?;
        Ok(candidate)
    }

    pub fn as_report(&self) -> PathsReport {
        PathsReport {
            root: self.root_display(),
            database: self.database_display(),
            instances: self.instances_display(),
            java: self.java.display().to_string(),
            downloads: self.downloads_display(),
            logs: self.logs.display().to_string(),
        }
    }
}

/// Windows'ta klasor adinda kullanilamayan karakterleri temizler.
/// Bos sonuc, ayrilmis ad ve uzun ad icin guvenli bir ad uretilir.
pub fn sanitize_folder_name(value: &str) -> String {
    let mut cleaned: String = value
        .trim()
        .chars()
        .map(|ch| match ch {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            ch if (ch as u32) < 0x20 => '_',
            ch => ch,
        })
        .collect();

    cleaned = cleaned
        .trim_matches(|ch: char| ch == '.' || ch == ' ')
        .to_string();

    if cleaned.chars().count() > 48 {
        cleaned = cleaned.chars().take(48).collect();
    }

    if cleaned.is_empty() {
        return "profil".to_string();
    }

    const RESERVED: [&str; 22] = [
        "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7",
        "COM8", "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8",
        "LPT9",
    ];

    if RESERVED.contains(&cleaned.to_ascii_uppercase().as_str()) {
        cleaned.push('_');
    }

    cleaned
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PathsReport {
    pub root: String,
    pub database: String,
    pub instances: String,
    pub java: String,
    pub downloads: String,
    pub logs: String,
}

impl PathsReport {
    pub fn database_file(&self) -> &Path {
        Path::new(&self.database)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folder_name_removes_invalid_characters() {
        assert_eq!(sanitize_folder_name("Hayatta Kalma"), "Hayatta Kalma");
        assert_eq!(sanitize_folder_name("a/b:c*d?"), "a_b_c_d_");
        assert_eq!(sanitize_folder_name("  ..  "), "profil");
        assert_eq!(sanitize_folder_name("CON"), "CON_");
        assert!(sanitize_folder_name(&"x".repeat(80)).chars().count() <= 48);
    }
}
