use serde::Serialize;

/// Backend'in disariya verdigi tek hata tipi.
/// Her komut `Result<T, AppError>` dondurur; frontend mesaji text olarak alir.
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("Veritabani hatasi: {0}")]
    Database(#[from] rusqlite::Error),

    #[error("Dosya sistemi hatasi: {0}")]
    Io(#[from] std::io::Error),

    #[error("Minecraft servisi hatasi: {0}")]
    Minecraft(String),

    #[error("Ic durum kilidi alinamadi: {0}")]
    Lock(String),

    #[error("{0}")]
    Other(String),
}

impl AppError {
    pub fn lock(name: &str) -> Self {
        Self::Lock(format!("{name} kilidi zehirlendi"))
    }
}

impl Serialize for AppError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_str(&self.to_string())
    }
}
