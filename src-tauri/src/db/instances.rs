use rusqlite::{params, Connection, Row};
use serde::{Deserialize, Serialize};

use crate::error::AppError;

/// Frontend'e donen instance ozeti.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstanceSummary {
    pub id: String,
    pub name: String,
    pub minecraft_version: String,
    pub loader: String,
    pub loader_version: Option<String>,
    pub game_directory: String,
    pub java_path: Option<String>,
    pub memory_min_mb: u32,
    pub memory_max_mb: u32,
    pub installed: bool,
    pub last_played_at: Option<String>,
    /// Profilde en son oynanan dunyanin simgesi (data URL). Veritabaninda tutulmaz.
    pub icon_url: Option<String>,
}

/// Yeni profil icin kopyalama girdisi. RAM ve Java secimi ayrıca belirlenir.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstanceCopyInput {
    pub source_id: String,
    pub name: String,
    #[serde(default = "default_true")]
    pub copy_memory: bool,
    #[serde(default = "default_true")]
    pub copy_settings: bool,
}

fn default_true() -> bool {
    true
}

/// Profil olusturma/guncelleme girdisi.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstanceInput {
    pub name: String,
    pub minecraft_version: String,
    pub loader: String,
    pub loader_version: Option<String>,
    pub memory_min_mb: u32,
    pub memory_max_mb: u32,
    /// Bos ise sistemdeki `java` kullanilir.
    pub java_path: Option<String>,
    /// Sadece olusturmada kullanilir; bos ise launcher kendi klasorunu secer.
    pub game_directory: Option<String>,
}

impl InstanceInput {
    pub fn validate(&self) -> Result<(), AppError> {
        if self.name.trim().is_empty() {
            return Err(AppError::Other("Profil adi bos olamaz".to_string()));
        }
        if self.name.trim().chars().count() > 48 {
            return Err(AppError::Other(
                "Profil adi en fazla 48 karakter olabilir".to_string(),
            ));
        }
        if self.minecraft_version.trim().is_empty() {
            return Err(AppError::Other("Minecraft surumu secilmedi".to_string()));
        }
        if self.memory_min_mb == 0 || self.memory_max_mb == 0 {
            return Err(AppError::Other("RAM degeri 0 olamaz".to_string()));
        }
        if self.memory_min_mb > self.memory_max_mb {
            return Err(AppError::Other(
                "Minimum RAM, maksimum RAM'den buyuk olamaz".to_string(),
            ));
        }
        if let Some(java) = self.java_path.as_deref().map(str::trim) {
            if !java.is_empty() && !java.to_ascii_lowercase().ends_with("java.exe") {
                return Err(AppError::Other(
                    "Java yolu java.exe dosyasini gostermeli".to_string(),
                ));
            }
        }
        Ok(())
    }

    pub fn loader(&self) -> &str {
        let loader = self.loader.trim();
        if loader.is_empty() {
            "vanilla"
        } else {
            loader
        }
    }

    pub fn java_path(&self) -> Option<String> {
        self.java_path
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string)
    }

    /// Saklanacak yukleyici surumu. Vanilla icin her zaman bos.
    pub fn loader_version(&self) -> Option<String> {
        if self.loader() == "vanilla" {
            return None;
        }
        self.loader_version
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string)
    }
}

const COLUMNS: &str = "id, name, minecraft_version, loader, loader_version, game_directory, \
                       java_path, memory_min_mb, memory_max_mb, installed, last_played_at";

fn map_row(row: &Row<'_>) -> rusqlite::Result<InstanceSummary> {
    Ok(InstanceSummary {
        id: row.get(0)?,
        name: row.get(1)?,
        minecraft_version: row.get(2)?,
        loader: row.get(3)?,
        loader_version: row.get(4)?,
        game_directory: row.get(5)?,
        java_path: row.get(6)?,
        memory_min_mb: row.get(7)?,
        memory_max_mb: row.get(8)?,
        installed: row.get::<_, i64>(9)? != 0,
        last_played_at: row.get(10)?,
        icon_url: None,
    })
}

pub fn list(conn: &Connection) -> Result<Vec<InstanceSummary>, AppError> {
    let sql = format!(
        "SELECT {COLUMNS} FROM instances ORDER BY COALESCE(last_played_at, created_at) DESC"
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map([], map_row)?;

    let mut instances = Vec::new();
    for row in rows {
        instances.push(row?);
    }
    Ok(instances)
}

pub fn find(conn: &Connection, id: &str) -> Result<Option<InstanceSummary>, AppError> {
    let sql = format!("SELECT {COLUMNS} FROM instances WHERE id = ?1");
    let mut stmt = conn.prepare(&sql)?;
    let mut rows = stmt.query(params![id])?;

    match rows.next()? {
        Some(row) => Ok(Some(map_row(row)?)),
        None => Ok(None),
    }
}

pub fn create(
    conn: &Connection,
    id: &str,
    game_directory: &str,
    input: &InstanceInput,
) -> Result<InstanceSummary, AppError> {
    input.validate()?;

    conn.execute(
        "INSERT INTO instances
            (id, name, minecraft_version, loader, loader_version, game_directory,
             java_path, memory_min_mb, memory_max_mb)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            id,
            input.name.trim(),
            input.minecraft_version.trim(),
            input.loader(),
            input.loader_version(),
            game_directory,
            input.java_path(),
            input.memory_min_mb,
            input.memory_max_mb
        ],
    )?;

    find(conn, id)?.ok_or_else(|| AppError::Other("Profil kaydedilemedi".to_string()))
}

/// Profil ayarlarini gunceller. Oyun dosyalarinin tutuldugu klasor degismez.
/// Surum veya yukleyici degisirse kurulum durumu sifirlanir.
pub fn update(
    conn: &Connection,
    id: &str,
    input: &InstanceInput,
) -> Result<InstanceSummary, AppError> {
    input.validate()?;

    let existing = find(conn, id)?.ok_or_else(|| AppError::Other("Profil bulunamadi".to_string()))?;
    let toolchain_changed = existing.minecraft_version != input.minecraft_version.trim()
        || existing.loader != input.loader()
        || existing.loader_version != input.loader_version();

    let installed = existing.installed && !toolchain_changed;

    conn.execute(
        "UPDATE instances
         SET name = ?1, minecraft_version = ?2, loader = ?3, loader_version = ?4,
             java_path = ?5, memory_min_mb = ?6, memory_max_mb = ?7, installed = ?8
         WHERE id = ?9",
        params![
            input.name.trim(),
            input.minecraft_version.trim(),
            input.loader(),
            input.loader_version(),
            input.java_path(),
            input.memory_min_mb,
            input.memory_max_mb,
            installed as i64,
            id
        ],
    )?;

    find(conn, id)?.ok_or_else(|| AppError::Other("Profil okunamadi".to_string()))
}

pub fn touch_last_played(conn: &Connection, id: &str) -> Result<(), AppError> {
    conn.execute(
        "UPDATE instances SET last_played_at = datetime('now') WHERE id = ?1",
        params![id],
    )?;
    Ok(())
}

pub fn set_installed(conn: &Connection, id: &str, installed: bool) -> Result<(), AppError> {
    conn.execute(
        "UPDATE instances SET installed = ?1 WHERE id = ?2",
        params![installed as i64, id],
    )?;
    Ok(())
}

pub fn delete(conn: &Connection, id: &str) -> Result<(), AppError> {
    let changed = conn.execute("DELETE FROM instances WHERE id = ?1", params![id])?;
    if changed == 0 {
        return Err(AppError::Other("Profil bulunamadi".to_string()));
    }
    Ok(())
}

/// Var olan satiri yeni kimlik ve ad ile kopyalar. Dosya kopyalama cagiran tarafta yapilir.
/// `copy_memory` kapaliysa RAM degerleri launcher Ayarlar degerlerinden alinir.
pub fn duplicate(
    conn: &Connection,
    source: &InstanceSummary,
    new_id: &str,
    new_name: &str,
    new_directory: &str,
    copy_memory: bool,
    copy_settings: bool,
    default_memory_min_mb: u32,
    default_memory_max_mb: u32,
    default_java_path: Option<String>,
    installed: bool,
) -> Result<InstanceSummary, AppError> {
    let (memory_min_mb, memory_max_mb) = if copy_memory {
        (source.memory_min_mb, source.memory_max_mb)
    } else {
        (default_memory_min_mb, default_memory_max_mb)
    };
    let java_path = if copy_settings {
        source.java_path.clone()
    } else {
        default_java_path
    };

    conn.execute(
        "INSERT INTO instances
            (id, name, minecraft_version, loader, loader_version, game_directory,
             java_path, memory_min_mb, memory_max_mb, installed)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            new_id,
            new_name,
            source.minecraft_version,
            source.loader,
            source.loader_version,
            new_directory,
            java_path,
            memory_min_mb,
            memory_max_mb,
            installed as i64
        ],
    )?;

    find(conn, new_id)?.ok_or_else(|| AppError::Other("Kopya kaydedilemedi".to_string()))
}

pub fn count(conn: &Connection) -> Result<u32, AppError> {
    let total: u32 = conn.query_row("SELECT COUNT(*) FROM instances", [], |row| row.get(0))?;
    Ok(total)
}
