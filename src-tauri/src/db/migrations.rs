use rusqlite::Connection;

use crate::error::AppError;

/// Sirasiyla uygulanan goc dosyalari.
/// Yeni bir goc eklerken listenin sonuna ekle, oncekileri degistirme.
const MIGRATIONS: &[(&str, &str)] = &[
    (
        "001_initial",
        include_str!("migrations/001_initial.sql"),
    ),
    ("002_install", include_str!("migrations/002_install.sql")),
    (
        "003_accounts",
        include_str!("migrations/003_accounts.sql"),
    ),
    (
        "004_content",
        include_str!("migrations/004_content.sql"),
    ),
    (
        "005_drop_instance_account",
        include_str!("migrations/005_drop_instance_account.sql"),
    ),
];

pub fn current_version(conn: &Connection) -> Result<u32, AppError> {
    let version: u32 = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    Ok(version)
}

/// `PRAGMA user_version` degerini surum numarasi olarak kullanir.
pub fn run(conn: &Connection) -> Result<(), AppError> {
    let current = current_version(conn)?;

    for (index, (name, sql)) in MIGRATIONS.iter().enumerate() {
        let version = index as u32 + 1;
        if version <= current {
            continue;
        }

        let tx = conn.unchecked_transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", version)?;
        tx.commit()?;

        tracing::info!(migration = name, version, "veritabani gocu uygulandi");
    }

    Ok(())
}
