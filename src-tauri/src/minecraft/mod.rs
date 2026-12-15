//! Minecraft islemlerinin tek giris noktasi.
//! Bu modul `crust_core` uzerine ince bir katman koyar; frontend kutuphane tiplerini gormez.

use crust_core::network::HttpClient;
use crust_core::providers::launchermeta::LauncherMeta;
use serde::Serialize;

use crate::error::AppError;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionInfo {
    pub id: String,
    pub kind: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionList {
    pub latest_release: String,
    pub latest_snapshot: String,
    pub versions: Vec<VersionInfo>,
}

/// Mojang surum manifestini indirir.
/// Ag erisimi ve manifest ayristirma isi `crust_core` tarafindadir.
pub async fn fetch_version_list(http: HttpClient) -> Result<VersionList, AppError> {
    let meta = LauncherMeta::new(http);
    let manifest = meta
        .version_manifest()
        .await
        .map_err(|err| AppError::Minecraft(format!("Surum manifesti alinamadi: {err}")))?;

    Ok(VersionList {
        latest_release: manifest.latest.release,
        latest_snapshot: manifest.latest.snapshot,
        versions: manifest
            .versions
            .into_iter()
            .map(|entry| VersionInfo {
                id: entry.id,
                kind: entry.kind,
            })
            .collect(),
    })
}
