use rusqlite::{params, Connection, Row};
use serde::Serialize;

use crate::error::AppError;

/// Bir profile kurulmus icerik (mod, resource pack, shader).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledContent {
    pub id: String,
    pub instance_id: String,
    pub project_id: String,
    pub version_id: String,
    pub project_type: String,
    pub name: String,
    pub filename: String,
    pub relative_path: String,
    pub icon_url: Option<String>,
    pub version_number: String,
    pub enabled: bool,
    pub installed_at: String,
}

const COLUMNS: &str = "id, instance_id, project_id, version_id, project_type, name, filename, \
                       relative_path, icon_url, version_number, enabled, installed_at";

fn map_row(row: &Row<'_>) -> rusqlite::Result<InstalledContent> {
    Ok(InstalledContent {
        id: row.get(0)?,
        instance_id: row.get(1)?,
        project_id: row.get(2)?,
        version_id: row.get(3)?,
        project_type: row.get(4)?,
        name: row.get(5)?,
        filename: row.get(6)?,
        relative_path: row.get(7)?,
        icon_url: row.get(8)?,
        version_number: row.get(9)?,
        enabled: row.get::<_, i64>(10)? != 0,
        installed_at: row.get(11)?,
    })
}

pub fn list(conn: &Connection, instance_id: &str) -> Result<Vec<InstalledContent>, AppError> {
    let sql = format!(
        "SELECT {COLUMNS} FROM content WHERE instance_id = ?1 ORDER BY name COLLATE NOCASE"
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(params![instance_id], map_row)?;

    let mut items = Vec::new();
    for row in rows {
        items.push(row?);
    }
    Ok(items)
}

pub fn find(conn: &Connection, id: &str) -> Result<Option<InstalledContent>, AppError> {
    let sql = format!("SELECT {COLUMNS} FROM content WHERE id = ?1");
    let mut stmt = conn.prepare(&sql)?;
    let mut rows = stmt.query(params![id])?;

    match rows.next()? {
        Some(row) => Ok(Some(map_row(row)?)),
        None => Ok(None),
    }
}

pub fn find_by_project(
    conn: &Connection,
    instance_id: &str,
    project_id: &str,
) -> Result<Option<InstalledContent>, AppError> {
    let sql = format!("SELECT {COLUMNS} FROM content WHERE instance_id = ?1 AND project_id = ?2");
    let mut stmt = conn.prepare(&sql)?;
    let mut rows = stmt.query(params![instance_id, project_id])?;

    match rows.next()? {
        Some(row) => Ok(Some(map_row(row)?)),
        None => Ok(None),
    }
}

#[allow(clippy::too_many_arguments)]
pub fn upsert(
    conn: &Connection,
    id: &str,
    instance_id: &str,
    project_id: &str,
    version_id: &str,
    project_type: &str,
    name: &str,
    filename: &str,
    relative_path: &str,
    icon_url: Option<&str>,
    version_number: &str,
) -> Result<InstalledContent, AppError> {
    conn.execute(
        "INSERT INTO content
            (id, instance_id, project_id, version_id, project_type, name, filename,
             relative_path, icon_url, version_number)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
         ON CONFLICT(instance_id, project_id, project_type) DO UPDATE SET
             version_id = excluded.version_id,
             name = excluded.name,
             filename = excluded.filename,
             relative_path = excluded.relative_path,
             icon_url = excluded.icon_url,
             version_number = excluded.version_number,
             enabled = 1,
             installed_at = datetime('now')",
        params![
            id,
            instance_id,
            project_id,
            version_id,
            project_type,
            name,
            filename,
            relative_path,
            icon_url,
            version_number
        ],
    )?;

    let updated = if let Some(item) = find_by_project(conn, instance_id, project_id)? {
        item
    } else {
        return Err(AppError::Other("Icerik kaydedilemedi".to_string()));
    };
    Ok(updated)
}

pub fn set_enabled(conn: &Connection, id: &str, enabled: bool) -> Result<(), AppError> {
    let changed = conn.execute(
        "UPDATE content SET enabled = ?1 WHERE id = ?2",
        params![enabled as i64, id],
    )?;
    if changed == 0 {
        return Err(AppError::Other("Icerik bulunamadi".to_string()));
    }
    Ok(())
}

/// Kaydi siler ve silinen satiri dondurur (dosya silme cagiranda).
pub fn delete(conn: &Connection, id: &str) -> Result<InstalledContent, AppError> {
    let item = find(conn, id)?.ok_or_else(|| AppError::Other("Icerik bulunamadi".to_string()))?;
    conn.execute("DELETE FROM content WHERE id = ?1", params![id])?;
    Ok(item)
}

/// Profil klasorunden silinen dosyanin icerik kaydini da temizler.
/// `.disabled` uzantili dosyada kayit `mods/foo.jar` bicimindedir.
pub fn delete_by_path(
    conn: &Connection,
    instance_id: &str,
    relative_path: &str,
) -> Result<u32, AppError> {
    let base = relative_path.strip_suffix(".disabled").unwrap_or(relative_path);
    let removed = conn.execute(
        "DELETE FROM content WHERE instance_id = ?1
         AND (LOWER(relative_path) = LOWER(?2) OR LOWER(relative_path) = LOWER(?3))",
        params![instance_id, base, format!("{base}.disabled")],
    )?;
    Ok(removed as u32)
}

/// Profil silinirken icerik kayitlarini da temizler (yetim kayit kalmaz).
pub fn delete_for_instance(conn: &Connection, instance_id: &str) -> Result<u32, AppError> {
    let removed = conn.execute(
        "DELETE FROM content WHERE instance_id = ?1",
        params![instance_id],
    )?;
    Ok(removed as u32)
}

pub fn count(conn: &Connection, instance_id: &str) -> Result<u32, AppError> {
    let total: u32 = conn.query_row(
        "SELECT COUNT(*) FROM content WHERE instance_id = ?1",
        params![instance_id],
        |row| row.get(0),
    )?;
    Ok(total)
}
