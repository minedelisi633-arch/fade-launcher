use rusqlite::{params, Connection, Row};
use serde::Serialize;

use crate::error::AppError;

/// Arayuze donen hesap ozeti. Tokenlar bu yapiya hic konmaz.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountSummary {
    pub id: String,
    pub kind: String,
    pub name: String,
    pub uuid: String,
    pub skin_url: Option<String>,
    pub is_default: bool,
    /// Admin yetkisi hesabin turune ve adina bakilarak hesaplanir.
    pub is_admin: bool,
    pub created_at: String,
    pub last_used_at: Option<String>,
}

const COLUMNS: &str =
    "id, kind, name, uuid, skin_url, is_default, created_at, last_used_at";

fn map_row(row: &Row<'_>) -> rusqlite::Result<AccountSummary> {
    let kind: String = row.get(1)?;
    let name: String = row.get(2)?;
    let is_admin = crate::announcements::is_admin_account(&kind, &name);
    Ok(AccountSummary {
        id: row.get(0)?,
        kind,
        name,
        uuid: row.get(3)?,
        skin_url: row.get(4)?,
        is_default: row.get::<_, i64>(5)? != 0,
        is_admin,
        created_at: row.get(6)?,
        last_used_at: row.get(7)?,
    })
}

pub fn list(conn: &Connection) -> Result<Vec<AccountSummary>, AppError> {
    let sql = format!(
        "SELECT {COLUMNS} FROM accounts ORDER BY is_default DESC, COALESCE(last_used_at, created_at) DESC"
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map([], map_row)?;

    let mut accounts = Vec::new();
    for row in rows {
        accounts.push(row?);
    }
    Ok(accounts)
}

pub fn find(conn: &Connection, id: &str) -> Result<Option<AccountSummary>, AppError> {
    let sql = format!("SELECT {COLUMNS} FROM accounts WHERE id = ?1");
    let mut stmt = conn.prepare(&sql)?;
    let mut rows = stmt.query(params![id])?;

    match rows.next()? {
        Some(row) => Ok(Some(map_row(row)?)),
        None => Ok(None),
    }
}

pub fn default_account(conn: &Connection) -> Result<Option<AccountSummary>, AppError> {
    let sql = format!(
        "SELECT {COLUMNS} FROM accounts ORDER BY is_default DESC, COALESCE(last_used_at, created_at) DESC LIMIT 1"
    );
    let mut stmt = conn.prepare(&sql)?;
    let mut rows = stmt.query([])?;

    match rows.next()? {
        Some(row) => Ok(Some(map_row(row)?)),
        None => Ok(None),
    }
}

/// Sifrelenmis hesap JSON'unu dondurur. Yalnizca backend kullanir.
pub fn secret(conn: &Connection, id: &str) -> Result<Option<String>, AppError> {
    let mut stmt = conn.prepare("SELECT secret FROM accounts WHERE id = ?1")?;
    let mut rows = stmt.query(params![id])?;

    match rows.next()? {
        Some(row) => Ok(Some(row.get(0)?)),
        None => Ok(None),
    }
}

pub fn client_id(conn: &Connection, id: &str) -> Result<Option<String>, AppError> {
    let mut stmt = conn.prepare("SELECT client_id FROM accounts WHERE id = ?1")?;
    let mut rows = stmt.query(params![id])?;

    match rows.next()? {
        Some(row) => Ok(row.get(0)?),
        None => Ok(None),
    }
}

/// Hesabi kaydeder. Ayni kimlik varsa gunceller (yenileme sonrasi).
#[allow(clippy::too_many_arguments)]
fn existing_id_by_kind_uuid(conn: &Connection, kind: &str, uuid: &str) -> Result<Option<String>, AppError> {
    let mut stmt = conn.prepare("SELECT id FROM accounts WHERE kind = ?1 AND uuid = ?2 LIMIT 1")?;
    let mut rows = stmt.query(rusqlite::params![kind, uuid])?;
    match rows.next()? {
        Some(row) => Ok(Some(row.get(0)?)),
        None => Ok(None),
    }
}

pub fn upsert(
    conn: &Connection,
    id: &str,
    kind: &str,
    name: &str,
    uuid: &str,
    skin_url: Option<&str>,
    client_id: Option<&str>,
    secret: &str,
) -> Result<AccountSummary, AppError> {
    // Ayni kind+uuid bir kez; her giriste yeni kayit olusturulmuyor.
    let id = match existing_id_by_kind_uuid(conn, kind, uuid)? {
        Some(existing) => existing,
        None => id.to_string(),
    };
    let id_ref = id.as_str();
    conn.execute(
        "INSERT INTO accounts (id, kind, name, uuid, skin_url, client_id, secret, is_default)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7,
                 CASE WHEN EXISTS (SELECT 1 FROM accounts WHERE is_default = 1) THEN 0 ELSE 1 END)
         ON CONFLICT(id) DO UPDATE SET
             name = excluded.name,
             uuid = excluded.uuid,
             skin_url = excluded.skin_url,
             client_id = excluded.client_id,
             secret = excluded.secret",
        params![id_ref, kind, name, uuid, skin_url, client_id, secret],
    )?;

    find(conn, id_ref)?.ok_or_else(|| AppError::Other("Hesap kaydedilemedi".to_string()))
}

pub fn update_secret(
    conn: &Connection,
    id: &str,
    secret: &str,
    name: &str,
    uuid: &str,
) -> Result<(), AppError> {
    conn.execute(
        "UPDATE accounts SET secret = ?1, name = ?2, uuid = ?3 WHERE id = ?4",
        params![secret, name, uuid, id],
    )?;
    Ok(())
}

pub fn update_skin_url(conn: &Connection, id: &str, skin_url: Option<&str>) -> Result<(), AppError> {
    conn.execute(
        "UPDATE accounts SET skin_url = ?1 WHERE id = ?2",
        params![skin_url, id],
    )?;
    Ok(())
}

pub fn set_default(conn: &Connection, id: &str) -> Result<(), AppError> {
    if find(conn, id)?.is_none() {
        return Err(AppError::Other("Hesap bulunamadi".to_string()));
    }
    let tx = conn.unchecked_transaction()?;
    tx.execute("UPDATE accounts SET is_default = 0 WHERE is_default = 1", [])?;
    tx.execute(
        "UPDATE accounts SET is_default = 1 WHERE id = ?1",
        params![id],
    )?;
    tx.commit()?;
    Ok(())
}

pub fn touch(conn: &Connection, id: &str) -> Result<(), AppError> {
    conn.execute(
        "UPDATE accounts SET last_used_at = datetime('now') WHERE id = ?1",
        params![id],
    )?;
    Ok(())
}

pub fn delete(conn: &Connection, id: &str) -> Result<(), AppError> {
    if find(conn, id)?.is_none() {
        return Err(AppError::Other("Hesap bulunamadi".to_string()));
    }
    let was_default: i64 = conn.query_row(
        "SELECT is_default FROM accounts WHERE id = ?1",
        params![id],
        |row| row.get(0),
    )?;
    let tx = conn.unchecked_transaction()?;
    tx.execute("DELETE FROM accounts WHERE id = ?1", params![id])?;
    let mut next_id: Option<String> = None;
    if was_default != 0 {
        if let Some(next) = default_account(&tx)? {
            next_id = Some(next.id);
        }
    }
    if let Some(next) = next_id {
        tx.execute(
            "UPDATE accounts SET is_default = 1 WHERE id = ?1",
            params![next],
        )?;
    }
    tx.commit()?;
    Ok(())
}

pub fn count(conn: &Connection) -> Result<u32, AppError> {
    let total: u32 = conn.query_row("SELECT COUNT(*) FROM accounts", [], |row| row.get(0))?;
    Ok(total)
}
