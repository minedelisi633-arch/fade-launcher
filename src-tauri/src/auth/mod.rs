//! Hesap islemleri: Microsoft (cihaz kodu), cevrimdisi ve Ely.by.
//!
//! Butun kimlik dogrulama isi `crust_core::authenticator` icindedir.
//! Bu modul sonucu arayuze uygun ozete cevirir, tokenlari DPAPI ile sifreleyip
//! veritabanina yazar. Token degerleri hicbir zaman log'a yazilmaz.

use std::path::PathBuf;

use crust_core::authenticator::{Account, AccountMeta, AccountType, Yggdrasil};
use serde::Deserialize;

use crate::crypto;
use crate::db;
use crate::db::accounts::AccountSummary;
use crate::error::AppError;
use crate::state::AppState;

/// Ely.by yggdrasil (Mojang uyumlu) kimlik dogrulama adresi.
pub const ELYBY_AUTH_URL: &str = "https://authserver.ely.by/auth";
/// Ely.by oturum profili (skin dokusu buradan gelir).
const ELYBY_SESSION_URL: &str = "https://authserver.ely.by/session/profile";
/// Ely.by authlib-injector API kok adresi.
pub const ELYBY_INJECTOR_URL: &str = "https://account.ely.by/api/authlib-injector";
/// authlib-injector surum/indirme API'si.
const INJECTOR_API: &str = "https://authlib-injector.yushi.moe/artifact/latest.json";

pub const KIND_MICROSOFT: &str = "microsoft";
pub const KIND_OFFLINE: &str = "offline";
pub const KIND_ELYBY: &str = "elyby";

/// Cevrimdisi oyuncularda kullanilan UUID: "OfflinePlayer:<ad>" MD5'i.
pub fn offline_uuid(name: &str) -> String {
    use md5::{Digest, Md5};

    let digest = Md5::digest(format!("OfflinePlayer:{name}").as_bytes());
    let mut bytes: [u8; 16] = digest.into();
    bytes[6] = (bytes[6] & 0x0f) | 0x30; // surum 3
    bytes[8] = (bytes[8] & 0x3f) | 0x80; // RFC 4122 varyanti
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn offline_account(name: &str) -> Result<Account, AppError> {
    let name = name.trim();
    if name.chars().count() < 3 || name.chars().count() > 16 {
        return Err(AppError::Other(
            "Oyuncu adi 3 ile 16 karakter arasinda olmali".to_string(),
        ));
    }
    if !name
        .chars()
        .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
    {
        return Err(AppError::Other(
            "Oyuncu adi yalnizca harf, rakam ve alt cizgi icerebilir".to_string(),
        ));
    }

    let uuid = offline_uuid(name);
    let mut account = Yggdrasil::offline(name);
    account.uuid = uuid.clone();
    account.access_token = uuid.clone();
    account.client_token = uuid;
    Ok(account)
}

/// Hesabi sifreleyip kaydeder. Ayni hesap yeniden kaydedilirse guncellenir.
pub fn store(
    state: &AppState,
    id: &str,
    kind: &str,
    account: &Account,
    client_id: Option<&str>,
    skin_url: Option<&str>,
) -> Result<AccountSummary, AppError> {
    let json = serde_json::to_string(account)
        .map_err(|err| AppError::Other(format!("Hesap yazilamadi: {err}")))?;
    let secret = crypto::protect(&json)?;

    state.db.with_conn(|conn| {
        db::accounts::upsert(
            conn,
            id,
            kind,
            &account.name,
            &account.uuid,
            skin_url,
            client_id,
            &secret,
        )
    })
}

/// Kayitli hesabin tam halini (tokenlarla) cozer. Yalnizca backend kullanir.
pub fn load(state: &AppState, id: &str) -> Result<(AccountSummary, Account), AppError> {
    let summary = state
        .db
        .with_conn(|conn| db::accounts::find(conn, id))?
        .ok_or_else(|| AppError::Other("Hesap bulunamadi".to_string()))?;
    let secret = state
        .db
        .with_conn(|conn| db::accounts::secret(conn, id))?
        .ok_or_else(|| AppError::Other("Hesap sirri bulunamadi".to_string()))?;
    let json = crypto::unprotect(&secret)?;
    let account: Account = serde_json::from_str(&json)
        .map_err(|_| AppError::Other("Hesap kaydi okunamadi".to_string()))?;
    Ok((summary, account))
}

/// Microsoft access token'i suresi dolmadan yeniler ve kaydi gunceller.
pub async fn refresh_microsoft(
    state: &AppState,
    id: &str,
    client_id: Option<String>,
) -> Result<Account, AppError> {
    let (_, account) = load(state, id)?;

    let authenticator = match client_id.as_deref().map(str::trim) {
        Some(value) if !value.is_empty() => AuthenticatorWithId::custom(state, value),
        _ => AuthenticatorWithId::official(state),
    };

    let refreshed = authenticator
        .0
        .refresh(&account)
        .await
        .map_err(|error| AppError::Minecraft(format!("Microsoft token yenilenemedi: {error}")))?;

    let json = serde_json::to_string(&refreshed)
        .map_err(|err| AppError::Other(format!("Hesap yazilamadi: {err}")))?;
    let secret = crypto::protect(&json)?;
    state.db.with_conn(|conn| {
        db::accounts::update_secret(conn, id, &secret, &refreshed.name, &refreshed.uuid)
    })?;

    Ok(refreshed)
}

/// Ely.by access token'i yeniler ve kaydi gunceller. Sifre gerekmez.
pub async fn refresh_elyby(state: &AppState, id: &str) -> Result<Account, AppError> {
    let (_, account) = load(state, id)?;
    let yggdrasil = Yggdrasil::with_api(state.http.clone(), ELYBY_AUTH_URL);

    let mut refreshed = yggdrasil
        .refresh(&account)
        .await
        .map_err(|error| AppError::Minecraft(format!("Ely.by token yenilenemedi: {error}")))?;
    refreshed.meta = AccountMeta::offline(AccountType::Mojang, true);

    let json = serde_json::to_string(&refreshed)
        .map_err(|err| AppError::Other(format!("Hesap yazilamadi: {err}")))?;
    let secret = crypto::protect(&json)?;
    state.db.with_conn(|conn| {
        db::accounts::update_secret(conn, id, &secret, &refreshed.name, &refreshed.uuid)
    })?;

    Ok(refreshed)
}

/// Microsoft `Authenticator` sarmalayicisi; istemci kimligi ayarlardan gelebilir.
pub struct AuthenticatorWithId(pub crust_core::authenticator::Authenticator);

impl AuthenticatorWithId {
    pub fn official(state: &AppState) -> Self {
        Self(crust_core::authenticator::Authenticator::with_oauth(
            state.http.clone(),
            crust_core::providers::microsoft::MicrosoftOAuth::official(state.http.clone()),
        ))
    }

    pub fn custom(state: &AppState, client_id: &str) -> Self {
        Self(crust_core::authenticator::Authenticator::with_oauth(
            state.http.clone(),
            crust_core::providers::microsoft::MicrosoftOAuth::azure(
                state.http.clone(),
                client_id.trim(),
            ),
        ))
    }
}

/// Ely.by girisi. Basarili olursa hesap ve skin adresi doner.
pub async fn elyby_login(
    state: &AppState,
    username: &str,
    password: &str,
) -> Result<(Account, Option<String>), AppError> {
    if username.trim().is_empty() || password.is_empty() {
        return Err(AppError::Other(
            "Ely.by kullanici adi ve sifre gerekli".to_string(),
        ));
    }

    let yggdrasil = Yggdrasil::with_api(state.http.clone(), ELYBY_AUTH_URL);
    let mut account = yggdrasil
        .login(username.trim(), Some(password))
        .await
        .map_err(|error| AppError::Minecraft(format!("Ely.by girisi basarisiz: {error}")))?;

    account.meta = AccountMeta::offline(AccountType::Mojang, true);
    let skin = elyby_skin(state, &account.uuid).await;
    Ok((account, skin))
}

/// Ely.by oturum profilinden skin adresini okur.
async fn elyby_skin(state: &AppState, uuid: &str) -> Option<String> {
    let url = format!("{ELYBY_SESSION_URL}/{uuid}");
    let response = state.modrinth.get(&url).send().await.ok()?;
    if !response.status().is_success() {
        return None;
    }
    let text = response.text().await.ok()?;
    let value: serde_json::Value = serde_json::from_str(&text).ok()?;
    let properties = value.get("properties")?.as_array()?;
    let textures = properties
        .iter()
        .find(|item| item.get("name").and_then(|n| n.as_str()) == Some("textures"))?;
    let encoded = textures.get("value")?.as_str()?;
    let decoded = base64_decode(encoded)?;
    let decoded: serde_json::Value = serde_json::from_slice(&decoded).ok()?;
    decoded
        .pointer("/textures/SKIN/url")
        .and_then(|url| url.as_str())
        .map(str::to_string)
}

fn base64_decode(value: &str) -> Option<Vec<u8>> {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD.decode(value).ok()
}

#[derive(Debug, Clone, Deserialize)]
struct InjectorRelease {
    version: String,
    download_url: String,
    checksums: InjectorChecksums,
}

#[derive(Debug, Clone, Deserialize)]
struct InjectorChecksums {
    sha256: String,
}

/// authlib-injector jar dosyasini indirir (bir kez) ve yolunu dondurur.
pub async fn ensure_injector(state: &AppState) -> Result<PathBuf, AppError> {
    let dir = state.paths.authlib.clone();
    std::fs::create_dir_all(&dir)?;

    let release: InjectorRelease = state
        .modrinth
        .get(INJECTOR_API)
        .send()
        .await
        .map_err(|error| AppError::Other(format!("authlib-injector surumu alinamadi: {error}")))?
        .error_for_status()
        .map_err(|error| AppError::Other(format!("authlib-injector surumu alinamadi: {error}")))?
        .json()
        .await
        .map_err(|error| AppError::Other(format!("authlib-injector surumu okunamadi: {error}")))?;

    let target = dir.join(format!("authlib-injector-{}.jar", release.version));
    if target.is_file() {
        return Ok(target);
    }

    let bytes = state
        .modrinth
        .get(&release.download_url)
        .send()
        .await
        .map_err(|error| AppError::Other(format!("authlib-injector indirilemedi: {error}")))?
        .error_for_status()
        .map_err(|error| AppError::Other(format!("authlib-injector indirilemedi: {error}")))?
        .bytes()
        .await
        .map_err(|error| AppError::Other(format!("authlib-injector indirilemedi: {error}")))?;

    let digest = sha256_hex(&bytes);
    if !digest.eq_ignore_ascii_case(release.checksums.sha256.trim()) {
        return Err(AppError::Other(
            "authlib-injector dosyasi dogrulanamadi".to_string(),
        ));
    }

    std::fs::write(&target, &bytes)?;
    tracing::info!(version = %release.version, path = %target.display(), "authlib-injector indirildi");
    Ok(target)
}

/// Ely.by icin JVM argumanlari: javaagent + onden alinmis yggdrasil meta verisi.
pub async fn elyby_jvm_args(state: &AppState) -> Result<Vec<String>, AppError> {
    let jar = ensure_injector(state).await?;

    let metadata = state
        .modrinth
        .get(ELYBY_INJECTOR_URL)
        .send()
        .await
        .map_err(|error| AppError::Other(format!("Ely.by meta verisi alinamadi: {error}")))?
        .error_for_status()
        .map_err(|error| AppError::Other(format!("Ely.by meta verisi alinamadi: {error}")))?
        .bytes()
        .await
        .map_err(|error| AppError::Other(format!("Ely.by meta verisi alinamadi: {error}")))?;

    use base64::Engine;
    let prefetched = base64::engine::general_purpose::STANDARD.encode(&metadata);

    Ok(vec![
        format!("-javaagent:{}={ELYBY_INJECTOR_URL}", jar.display()),
        format!("-Dauthlibinjector.yggdrasil.prefetched={prefetched}"),
    ])
}

fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let digest = Sha256::digest(bytes);
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

/// Yeni kurulan hesap kimligi.
pub fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offline_uuid_is_stable_and_version_3() {
        let uuid = offline_uuid("Steve");
        assert_eq!(uuid.len(), 32);
        assert_eq!(uuid, offline_uuid("Steve"));
        assert_eq!(&uuid[12..13], "3");
        assert_ne!(uuid, offline_uuid("Alex"));
    }

    #[test]
    fn offline_name_is_validated() {
        assert!(offline_account("ab").is_err());
        assert!(offline_account("gecersiz ad").is_err());
        assert!(offline_account("Gecerli_Ad").is_ok());
    }
}
