//! Paylasilan haber ve duyurular.
//!
//! Duyurular Supabase (PostgREST) uzerindeki `announcements` tablosunda tutulur.
//! Okuma, araye acik `anon` anahtariyla yapilir. Yazma yalnizca admin
//! hesabindan ve DPAPI ile sifrelenmis `service_role` anahtariyla yapilir.
//! Servis adresi ve anon anahtari varsayilan olarak derleme sabitlerinden gelir;
//! admin bunlari kendi makinesinde ayarlar sayfasindan gecici olarak degistirebilir.

use serde::{Deserialize, Serialize};

use crate::db::{accounts, settings as db_settings};
use crate::error::AppError;
use crate::state::AppState;

/// Yayinlanan launcher surumune gomulu varsayilan servis adresi.
/// Kurulum tamamlaninca doldurulur; bos ise duyurular yalnizca yerel ayarla calisir.
pub const DEFAULT_URL: &str = "https://qwxjiblffjjbhqxpyelm.supabase.co";
/// Yayinlanan launcher surumune gomulu varsayilan public (anon) anahtar.
pub const DEFAULT_ANON_KEY: &str = "sb_publishable_JEvmfwkCP2Uff14AU2kczw_LFLtI7tU";

const KEY_URL: &str = "announcements_url";
const KEY_ANON: &str = "announcements_anon_key";
const KEY_ADMIN_SEALED: &str = "announcements_admin_key_sealed";

const MAX_TITLE_CHARS: usize = 120;
const MAX_BODY_CHARS: usize = 5000;
const FEED_LIMIT: u32 = 30;

/// Microsoft hesabi bu adlardan birine sahipse admin sayilir.
/// Cevrimdisi hesap ayni adi kullansa bile admin olamaz (tur kontrolu).
const ADMIN_MICROSOFT_NAMES: &[&str] = &["FadeMert"];

pub fn is_admin_account(kind: &str, name: &str) -> bool {
    kind.eq_ignore_ascii_case("microsoft")
        && ADMIN_MICROSOFT_NAMES
            .iter()
            .any(|admin| name.eq_ignore_ascii_case(admin))
}

/// Kayitli hesaplar arasinda admin hesabi var mi?
pub fn has_admin_account(state: &AppState) -> Result<bool, AppError> {
    let list = state.db.with_conn(accounts::list)?;
    Ok(list.iter().any(|account| account.is_admin))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Announcement {
    pub id: i64,
    pub title: String,
    pub body: String,
    #[serde(rename = "created_at")]
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AnnouncementFeed {
    pub configured: bool,
    pub announcements: Vec<Announcement>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AnnouncementsStatus {
    pub is_admin: bool,
    pub configured: bool,
    pub url: String,
    pub has_anon_key: bool,
    pub has_admin_key: bool,
}

struct ServiceConfig {
    url: String,
    anon_key: String,
    admin_key: Option<String>,
}

fn load_service(state: &AppState) -> Result<ServiceConfig, AppError> {
    let (saved_url, saved_anon, sealed) = state.db.with_conn(|conn| {
        Ok((
            db_settings::get(conn, KEY_URL)?,
            db_settings::get(conn, KEY_ANON)?,
            db_settings::get(conn, KEY_ADMIN_SEALED)?,
        ))
    })?;

    let pick = |saved: Option<String>, default: &str| -> String {
        match saved {
            Some(value) if !value.trim().is_empty() => value.trim().to_string(),
            _ => default.trim().to_string(),
        }
    };

    let admin_key = match sealed {
        Some(value) if !value.trim().is_empty() => match crate::crypto::unprotect(&value) {
            Ok(plain) => Some(plain),
            Err(error) => {
                tracing::warn!(%error, "duyuru servis anahtari cozulemedi");
                None
            }
        },
        _ => None,
    };

    Ok(ServiceConfig {
        url: pick(saved_url, DEFAULT_URL),
        anon_key: pick(saved_anon, DEFAULT_ANON_KEY),
        admin_key,
    })
}

fn validate_url(input: &str) -> Result<String, AppError> {
    let trimmed = input.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return Err(AppError::Other(
            "Duyuru servisi adresi bos olamaz".to_string(),
        ));
    }
    let parsed = reqwest::Url::parse(trimmed)
        .map_err(|_| AppError::Other("Duyuru servisi adresi gecersiz".to_string()))?;
    if parsed.scheme() != "https" {
        return Err(AppError::Other(
            "Duyuru servisi adresi https ile baslamali".to_string(),
        ));
    }
    if parsed.host_str().unwrap_or_default().is_empty() {
        return Err(AppError::Other(
            "Duyuru servisi adresi gecersiz".to_string(),
        ));
    }
    Ok(trimmed.to_string())
}

fn validate_key(input: &str, label: &str) -> Result<String, AppError> {
    let key = input.trim();
    if key.len() < 20
        || key.len() > 512
        || key.chars().any(char::is_whitespace)
        || !key.is_ascii()
    {
        return Err(AppError::Other(format!("{label} anahtari gecersiz gorunuyor")));
    }
    Ok(key.to_string())
}

fn require_admin(state: &AppState) -> Result<(), AppError> {
    if has_admin_account(state)? {
        Ok(())
    } else {
        Err(AppError::Other(
            "Bu islem icin admin hesabi gerekli".to_string(),
        ))
    }
}

/// Duyurulari en yeniden eskiye siralar. Servis ayarli degilse bos liste doner.
pub async fn list(state: &AppState) -> Result<AnnouncementFeed, AppError> {
    let service = load_service(state)?;
    if service.url.is_empty() || service.anon_key.is_empty() {
        return Ok(AnnouncementFeed {
            configured: false,
            announcements: Vec::new(),
        });
    }

    let endpoint = format!(
        "{}/rest/v1/announcements?select=id,title,body,created_at&order=created_at.desc&limit={FEED_LIMIT}",
        service.url
    );
    let response = state
        .modrinth
        .get(&endpoint)
        .header("apikey", &service.anon_key)
        .bearer_auth(&service.anon_key)
        .send()
        .await
        .map_err(|error| AppError::Other(format!("Duyurular alinamadi: {error}")))?;

    if !response.status().is_success() {
        return Err(AppError::Other(format!(
            "Duyurular alinamadi (HTTP {})",
            response.status().as_u16()
        )));
    }

    let announcements: Vec<Announcement> = response
        .json()
        .await
        .map_err(|error| AppError::Other(format!("Duyurular okunamadi: {error}")))?;

    Ok(AnnouncementFeed {
        configured: true,
        announcements,
    })
}

/// Yeni duyuru yayinlar. Yalnizca admin hesabi ve servis anahtari ile calisir.
pub async fn create(state: &AppState, title: &str, body: &str) -> Result<Announcement, AppError> {
    require_admin(state)?;

    let title = title.trim();
    let body = body.trim();
    if title.is_empty() || title.chars().count() > MAX_TITLE_CHARS {
        return Err(AppError::Other(format!(
            "Baslik 1-{MAX_TITLE_CHARS} karakter olmali"
        )));
    }
    if body.is_empty() || body.chars().count() > MAX_BODY_CHARS {
        return Err(AppError::Other(format!(
            "Duyuru metni 1-{MAX_BODY_CHARS} karakter olmali"
        )));
    }

    let service = load_service(state)?;
    if service.url.is_empty() {
        return Err(AppError::Other(
            "Duyuru servisi yapilandirilmadi".to_string(),
        ));
    }
    let admin_key = service.admin_key.ok_or_else(|| {
        AppError::Other(
            "Duyuru servis anahtari yok; admin panelinden service_role anahtarini kaydedin"
                .to_string(),
        )
    })?;

    let endpoint = format!(
        "{}/rest/v1/announcements?select=id,title,body,created_at",
        service.url
    );
    let response = state
        .modrinth
        .post(&endpoint)
        .header("apikey", &admin_key)
        .bearer_auth(&admin_key)
        .header("Prefer", "return=representation")
        .json(&serde_json::json!({ "title": title, "body": body }))
        .send()
        .await
        .map_err(|error| AppError::Other(format!("Duyuru gonderilemedi: {error}")))?;

    if !response.status().is_success() {
        let status = response.status().as_u16();
        let detail: String = response
            .text()
            .await
            .unwrap_or_default()
            .chars()
            .take(300)
            .collect();
        tracing::warn!(status, detail = %detail, "duyuru kaydedilemedi");
        return Err(AppError::Other(format!(
            "Duyuru gonderilemedi (HTTP {status})"
        )));
    }

    let rows: Vec<Announcement> = response
        .json()
        .await
        .map_err(|error| AppError::Other(format!("Duyuru yaniti okunamadi: {error}")))?;
    rows.into_iter()
        .next()
        .ok_or_else(|| AppError::Other("Duyuru kaydedilemedi".to_string()))
}

/// Duyuruyu siler. Yalnizca admin hesabi ve servis anahtari ile calisir.
pub async fn delete(state: &AppState, id: i64) -> Result<(), AppError> {
    require_admin(state)?;

    let service = load_service(state)?;
    if service.url.is_empty() {
        return Err(AppError::Other(
            "Duyuru servisi yapilandirilmadi".to_string(),
        ));
    }
    let admin_key = service.admin_key.ok_or_else(|| {
        AppError::Other(
            "Duyuru servis anahtari yok; admin panelinden service_role anahtarini kaydedin"
                .to_string(),
        )
    })?;

    let endpoint = format!("{}/rest/v1/announcements?id=eq.{id}", service.url);
    let response = state
        .modrinth
        .delete(&endpoint)
        .header("apikey", &admin_key)
        .bearer_auth(&admin_key)
        .send()
        .await
        .map_err(|error| AppError::Other(format!("Duyuru silinemedi: {error}")))?;

    if !response.status().is_success() {
        return Err(AppError::Other(format!(
            "Duyuru silinemedi (HTTP {})",
            response.status().as_u16()
        )));
    }
    Ok(())
}

/// Duyuru servisi adresini ve anahtarlarini kaydeder.
/// `service_role` anahtari DPAPI ile sifrelenir ve arayuze geri donmez.
pub fn configure(
    state: &AppState,
    url: &str,
    anon_key: &str,
    admin_key: Option<&str>,
) -> Result<(), AppError> {
    require_admin(state)?;

    let url = validate_url(url)?;
    let existing_anon = load_service(state)?.anon_key;
    let anon_key = match anon_key.trim() {
        "" => {
            if existing_anon.is_empty() {
                return Err(AppError::Other("anon anahtari gerekli".to_string()));
            }
            None
        }
        value => Some(validate_key(value, "anon")?),
    };
    let new_admin = match admin_key.map(str::trim).filter(|value| !value.is_empty()) {
        Some(key) => Some(validate_key(key, "service_role")?),
        None => None,
    };
    let sealed = match new_admin.as_deref() {
        Some(key) => Some(crate::crypto::protect(key)?),
        None => None,
    };

    state.db.with_conn(|conn| {
        db_settings::set(conn, KEY_URL, &url)?;
        if let Some(anon_key) = &anon_key {
            db_settings::set(conn, KEY_ANON, anon_key)?;
        }
        if let Some(sealed) = &sealed {
            db_settings::set(conn, KEY_ADMIN_SEALED, sealed)?;
        }
        Ok(())
    })
}

/// Admin paneli ve ana sayfa icin servis durumu.
pub fn status(state: &AppState) -> Result<AnnouncementsStatus, AppError> {
    let is_admin = has_admin_account(state)?;
    let service = load_service(state)?;

    Ok(AnnouncementsStatus {
        is_admin,
        configured: !service.url.is_empty() && !service.anon_key.is_empty(),
        url: if is_admin { service.url } else { String::new() },
        has_anon_key: !service.anon_key.is_empty(),
        has_admin_key: is_admin && service.admin_key.is_some(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_microsoft_admin_name_is_admin() {
        assert!(is_admin_account("microsoft", "FadeMert"));
        assert!(is_admin_account("microsoft", "fademert"));
        assert!(!is_admin_account("offline", "FadeMert"));
        assert!(!is_admin_account("elyby", "FadeMert"));
        assert!(!is_admin_account("microsoft", "FadeMert2"));
    }

    #[test]
    fn service_url_must_be_https() {
        assert!(validate_url("https://example.supabase.co").is_ok());
        assert_eq!(
            validate_url("https://example.supabase.co/").unwrap(),
            "https://example.supabase.co"
        );
        assert!(validate_url("http://example.supabase.co").is_err());
        assert!(validate_url("").is_err());
    }

    #[test]
    fn service_key_is_validated() {
        let key = "a".repeat(32);
        assert!(validate_key(&key, "anon").is_ok());
        assert!(validate_key("kisa", "anon").is_err());
        assert!(validate_key(&format!("{key} bosluk"), "anon").is_err());
    }
}
