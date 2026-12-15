use std::sync::Mutex;

use rusqlite::Connection;

use crate::error::AppError;

pub mod accounts;
pub mod instances;
pub mod migrations;
pub mod mods;
pub mod settings;

/// SQLite baglantisini tutan ince katman.
/// Baglanti tek bir mutex altinda tutulur; Tauri komutlari paralel calisabilir.
pub struct Database {
    conn: Mutex<Connection>,
}

impl Database {
    pub fn open(path: &std::path::Path) -> Result<Self, AppError> {
        let conn = Connection::open(path)?;

        // WAL modu es zamanli okuma/yazma icin daha iyi calisir.
        conn.execute_batch("PRAGMA journal_mode = WAL; PRAGMA foreign_keys = ON;")?;

        let db = Self {
            conn: Mutex::new(conn),
        };
        db.migrate()?;

        Ok(db)
    }

    fn migrate(&self) -> Result<(), AppError> {
        self.with_conn(|conn| migrations::run(conn))
    }

    /// Baglantiya kisa sureligine erisim verir.
    pub fn with_conn<T>(
        &self,
        f: impl FnOnce(&Connection) -> Result<T, AppError>,
    ) -> Result<T, AppError> {
        let guard = self.conn.lock().map_err(|_| AppError::lock("veritabani"))?;
        f(&guard)
    }

    pub fn schema_version(&self) -> Result<u32, AppError> {
        self.with_conn(|conn| migrations::current_version(conn))
    }
}
