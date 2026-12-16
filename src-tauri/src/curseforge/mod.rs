//! CurseForge resmi API (v1) istemcisi.
//!
//! CurseForge arama ve indirme icin API anahtari zorunludur. Anahtar Ayarlar
//! sayfasindan girilir ve yerel veritabaninda saklanir. Anahtar yoksa komutlar
//! anlasilir bir hata dondurur; hicbir istek gonderilmez.
//!
//! Dokumantasyon: <https://docs.curseforge.com/>

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::content::InstallReport;
use crate::db;
use crate::db::instances::InstanceSummary;
use crate::error::AppError;
use crate::settings;
use crate::state::AppState;

const API: &str = "https://api.curseforge.com/v1";
/// CurseForge oyun kimligi: Minecraft.
const MINECRAFT_GAME_ID: u32 = 432;
const MAX_DEPENDENCY_DEPTH: u8 = 2;

/// CurseForge kategori (sinif) kimlikleri.
fn class_id(project_type: &str) -> Option<u32> {
    match project_type {
        "mod" => Some(6),
        "modpack" => Some(4471),
        "resourcepack" => Some(12),
        "shader" => Some(6552),
        "datapack" => Some(6945),
        _ => None,
    }
}

fn folder_for_class(class_id: u64) -> Option<&'static str> {
    match class_id {
        6 => Some("mods"),
        12 => Some("resourcepacks"),
        6552 => Some("shaderpacks"),
        6945 => Some("datapacks"),
        _ => None,
    }
}

fn project_type_for_class(class_id: u64) -> &'static str {
    match class_id {
        12 => "resourcepack",
        6552 => "shader",
        6945 => "datapack",
        4471 => "modpack",
        _ => "mod",
    }
}

/// CurseForge mod yukleyici numaralari.
fn loader_id(loader: &str) -> Option<u32> {
    match loader {
        "forge" => Some(1),
        "fabric" => Some(4),
        "quilt" => Some(5),
        "neoforge" => Some(6),
        _ => None,
    }
}

fn loader_tag(loader: &str) -> Option<&'static str> {
    match loader {
        "forge" => Some("Forge"),
        "fabric" => Some("Fabric"),
        "quilt" => Some("Quilt"),
        "neoforge" => Some("NeoForge"),
        _ => None,
    }
}

fn sort_field(index: &str) -> u32 {
    match index {
        "downloads" => 6,
        "follows" => 2,
        "newest" => 11,
        "updated" => 3,
        _ => 2,
    }
}

#[derive(Debug, Deserialize)]
struct Wrapper<T> {
    data: T,
    #[serde(default)]
    pagination: Option<Pagination>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Pagination {
    #[serde(default)]
    total_count: u64,
}

#[derive(Debug, Deserialize)]
struct RawAuthor {
    #[serde(default)]
    name: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawLogo {
    #[serde(default)]
    thumbnail_url: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawLinks {
    #[serde(default)]
    website_url: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawMod {
    id: u64,
    #[serde(default)]
    name: String,
    #[serde(default)]
    summary: String,
    #[serde(default)]
    authors: Vec<RawAuthor>,
    #[serde(default)]
    logo: Option<RawLogo>,
    #[serde(default)]
    links: Option<RawLinks>,
    #[serde(default)]
    download_count: f64,
    #[serde(default)]
    class_id: u64,
    #[serde(default)]
    date_modified: String,
}

#[derive(Debug, Clone, Deserialize)]
struct RawHash {
    #[serde(default)]
    value: String,
    #[serde(default)]
    algo: u32,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawDependency {
    #[serde(default)]
    mod_id: u64,
    /// 3 = required, 2 = optional, 1 = embedded, 4 = tool, 5 = incompatible
    #[serde(default)]
    relation_type: u32,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawFile {
    id: u64,
    #[serde(default)]
    display_name: String,
    #[serde(default)]
    file_name: String,
    #[serde(default)]
    release_type: u32,
    #[serde(default)]
    game_versions: Vec<String>,
    #[serde(default)]
    download_url: Option<String>,
    #[serde(default)]
    file_date: String,
    #[serde(default)]
    file_length: u64,
    #[serde(default)]
    hashes: Vec<RawHash>,
    #[serde(default)]
    dependencies: Vec<RawDependency>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CfHit {
    pub id: String,
    pub name: String,
    pub summary: String,
    pub icon_url: Option<String>,
    pub website_url: Option<String>,
    pub downloads: u64,
    pub author: String,
    pub project_type: String,
    pub date_modified: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CfSearchResult {
    pub total: u64,
    pub offset: u64,
    pub hits: Vec<CfHit>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CfFileView {
    pub id: String,
    pub name: String,
    pub file_name: String,
    pub release_type: String,
    pub game_versions: Vec<String>,
    pub download_url: Option<String>,
    pub file_date: String,
    pub size: u64,
    pub required_dependencies: u32,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CfQuery {
    #[serde(default)]
    pub query: String,
    #[serde(default)]
    pub project_type: String,
    #[serde(default)]
    pub game_version: String,
    #[serde(default)]
    pub loader: String,
    #[serde(default)]
    pub index: String,
    #[serde(default)]
    pub offset: u32,
    #[serde(default)]
    pub limit: u32,
}

/// Ayarlardaki CurseForge API anahtarini dondurur.
pub fn api_key(app: &AppHandle) -> Result<String, AppError> {
    let state = app.state::<AppState>();
    let value = settings::load(&state.db, &state.paths.downloads_display())?;
    let key = value.curseforge_api_key.trim().to_string();
    if key.is_empty() {
        return Err(AppError::Other(
            "CurseForge API anahtari yok. Modlar > CurseForge panelinden anahtar girin.".to_string(),
        ));
    }
    Ok(key)
}

fn api_error(status: u16, body: &str) -> AppError {
    match status {
        401 | 403 => AppError::Other(
            "CurseForge API anahtari gecersiz. Modlar > CurseForge panelinden anahtari guncelleyin.".to_string(),
        ),
        404 => AppError::Other("CurseForge kaydi bulunamadi".to_string()),
        429 => AppError::Other(
            "CurseForge istek siniri asildi. Biraz bekleyip tekrar deneyin.".to_string(),
        ),
        _ => {
            let detail = serde_json::from_str::<serde_json::Value>(body)
                .ok()
                .and_then(|value| {
                    value
                        .get("error")
                        .and_then(|error| error.get("message"))
                        .and_then(|message| message.as_str())
                        .map(str::to_string)
                })
                .unwrap_or_else(|| format!("HTTP {status}"));
            AppError::Other(format!("CurseForge hatasi: {detail}"))
        }
    }
}

async fn get_json<T: DeserializeOwned>(
    client: &reqwest::Client,
    key: &str,
    url: &str,
    params: &[(&str, String)],
) -> Result<T, AppError> {
    let response = client
        .get(url)
        .header("x-api-key", key)
        .header("Accept", "application/json")
        .query(params)
        .send()
        .await
        .map_err(|error| AppError::Other(format!("CurseForge'a baglanilamadi: {error}")))?;

    let status = response.status();
    let body = response.text().await.unwrap_or_default();

    if !status.is_success() {
        return Err(api_error(status.as_u16(), &body));
    }

    serde_json::from_str::<Wrapper<T>>(&body)
        .map(|wrapper| wrapper.as_data())
        .map_err(|error| AppError::Other(format!("CurseForge yaniti okunamadi: {error}")))
}

impl<T> Wrapper<T> {
    fn as_data(self) -> T {
        self.data
    }
}

async fn get_wrapper<T: DeserializeOwned>(
    client: &reqwest::Client,
    key: &str,
    url: &str,
    params: &[(&str, String)],
) -> Result<Wrapper<T>, AppError> {
    let response = client
        .get(url)
        .header("x-api-key", key)
        .header("Accept", "application/json")
        .query(params)
        .send()
        .await
        .map_err(|error| AppError::Other(format!("CurseForge'a baglanilamadi: {error}")))?;

    let status = response.status();
    let body = response.text().await.unwrap_or_default();

    if !status.is_success() {
        return Err(api_error(status.as_u16(), &body));
    }

    serde_json::from_str::<Wrapper<T>>(&body)
        .map_err(|error| AppError::Other(format!("CurseForge yaniti okunamadi: {error}")))
}

/// Mod yukleyicisi filtresi yalnizca mod ve modpack icin anlamlidir.
fn supports_loader(project_type: &str) -> bool {
    matches!(project_type, "mod" | "modpack")
}

fn search_params(query: &CfQuery) -> Vec<(&'static str, String)> {
    let project_type = query.project_type.trim();
    let limit = query.limit.clamp(1, 50).to_string();

    let mut params: Vec<(&'static str, String)> = vec![
        ("gameId", MINECRAFT_GAME_ID.to_string()),
        ("searchFilter", query.query.trim().to_string()),
        ("sortField", sort_field(&query.index).to_string()),
        ("sortOrder", "desc".to_string()),
        ("index", query.offset.to_string()),
        ("pageSize", limit),
    ];

    if let Some(class) = class_id(project_type) {
        params.push(("classId", class.to_string()));
    }
    if !query.game_version.trim().is_empty() {
        params.push(("gameVersion", query.game_version.trim().to_string()));
    }
    // Resource pack ve shader'lar mod yukleyicisine bagli degildir; modLoaderType
    // gonderilirse API 0 sonuc doner. Yalnizca mod ve modpack icin ekle.
    if supports_loader(project_type) {
        if let Some(loader) = loader_id(query.loader.trim()) {
            params.push(("modLoaderType", loader.to_string()));
        }
    }

    params
}

pub async fn search(
    client: &reqwest::Client,
    key: &str,
    query: &CfQuery,
) -> Result<CfSearchResult, AppError> {
    let params = search_params(query);

    let wrapper: Wrapper<Vec<RawMod>> = get_wrapper(
        client,
        key,
        &format!("{API}/mods/search"),
        &params,
    )
    .await?;

    let total = wrapper
        .pagination
        .as_ref()
        .map(|pagination| pagination.total_count)
        .unwrap_or(wrapper.data.len() as u64);

    Ok(CfSearchResult {
        total: total.max(wrapper.data.len() as u64),
        offset: query.offset as u64,
        hits: wrapper
            .data
            .into_iter()
            .map(|item| CfHit {
                id: item.id.to_string(),
                name: item.name,
                summary: item.summary,
                icon_url: item.logo.and_then(|logo| logo.thumbnail_url),
                website_url: item.links.and_then(|links| links.website_url),
                downloads: item.download_count as u64,
                author: item
                    .authors
                    .first()
                    .map(|author| author.name.clone())
                    .unwrap_or_default(),
                project_type: project_type_for_class(item.class_id).to_string(),
                date_modified: item.date_modified,
            })
            .collect(),
    })
}

fn release_type_label(value: u32) -> &'static str {
    match value {
        1 => "release",
        2 => "beta",
        _ => "alpha",
    }
}

/// Bir projenin dosyalari. Minecraft surumu ve yukleyici verilirse sunucu filtreler.
pub async fn files(
    client: &reqwest::Client,
    key: &str,
    mod_id: u64,
    game_version: Option<&str>,
    loader: Option<&str>,
) -> Result<Vec<CfFileView>, AppError> {
    let mut params: Vec<(&str, String)> = vec![("pageSize", "50".to_string())];
    if let Some(version) = game_version.filter(|value| !value.trim().is_empty()) {
        params.push(("gameVersion", version.trim().to_string()));
    }
    if let Some(loader) = loader.and_then(loader_id) {
        params.push(("modLoaderType", loader.to_string()));
    }

    let wrapper: Wrapper<Vec<RawFile>> = get_wrapper(
        client,
        key,
        &format!("{API}/mods/{mod_id}/files"),
        &params,
    )
    .await?;

    Ok(wrapper
        .data
        .into_iter()
        .map(|file| CfFileView {
            id: file.id.to_string(),
            name: if file.display_name.is_empty() {
                file.file_name.clone()
            } else {
                file.display_name.clone()
            },
            file_name: file.file_name.clone(),
            release_type: release_type_label(file.release_type).to_string(),
            game_versions: file.game_versions.clone(),
            download_url: file.download_url.clone(),
            file_date: file.file_date.clone(),
            size: file.file_length,
            required_dependencies: file
                .dependencies
                .iter()
                .filter(|dependency| dependency.relation_type == 3)
                .count() as u32,
        })
        .collect())
}

async fn single_file(
    client: &reqwest::Client,
    key: &str,
    mod_id: u64,
    file_id: u64,
) -> Result<RawFile, AppError> {
    get_json::<RawFile>(
        client,
        key,
        &format!("{API}/mods/{mod_id}/files/{file_id}"),
        &[],
    )
    .await
}

async fn project_class(
    client: &reqwest::Client,
    key: &str,
    mod_id: u64,
) -> Result<(u64, String, Option<String>), AppError> {
    let item: RawMod = get_json(client, key, &format!("{API}/mods/{mod_id}"), &[]).await?;
    Ok((
        item.class_id,
        item.name,
        item.logo.and_then(|logo| logo.thumbnail_url),
    ))
}

/// Dosya, hedef profil surumuyle uyumlu mu?
fn ensure_compatible(instance: &InstanceSummary, file: &RawFile, project_type: &str) -> Result<(), AppError> {
    let versions: Vec<&String> = file
        .game_versions
        .iter()
        .filter(|value| {
            value
                .chars()
                .next()
                .map(|ch| ch.is_ascii_digit())
                .unwrap_or(false)
        })
        .collect();

    if !versions.is_empty() && !versions.iter().any(|value| *value == &instance.minecraft_version) {
        return Err(AppError::Other(format!(
            "Bu dosya Minecraft {} icin. Profil ise {} kullaniyor.",
            versions
                .iter()
                .map(|value| value.as_str())
                .collect::<Vec<_>>()
                .join(", "),
            instance.minecraft_version
        )));
    }

    if project_type == "mod" {
        if instance.loader == "vanilla" {
            return Err(AppError::Other(format!(
                "{} profili Vanilla. Mod kurmak icin Fabric, Forge veya NeoForge profili kullanin.",
                instance.name
            )));
        }

        let wanted = loader_tag(&instance.loader);
        let declared: Vec<&str> = file
            .game_versions
            .iter()
            .filter(|value| {
                !value
                    .chars()
                    .next()
                    .map(|ch| ch.is_ascii_digit())
                    .unwrap_or(false)
            })
            .map(|value| value.as_str())
            .collect();

        if !declared.is_empty() {
            let matches = match wanted {
                Some(tag) => declared.iter().any(|value| value.eq_ignore_ascii_case(tag)),
                None => true,
            };
            if !matches {
                return Err(AppError::Other(format!(
                    "Bu dosya {} icin. Profil ise {} kullaniyor.",
                    declared.join(", "),
                    instance.loader
                )));
            }
        }
    }

    Ok(())
}

fn sha1_expected(file: &RawFile) -> Option<&str> {
    file.hashes
        .iter()
        .find(|hash| hash.algo == 1 && !hash.value.trim().is_empty())
        .map(|hash| hash.value.trim())
}

fn safe_file_name(name: &str) -> Result<String, AppError> {
    let trimmed = name.trim();
    if trimmed.is_empty()
        || trimmed.contains(['/', '\\'])
        || trimmed == "."
        || trimmed == ".."
    {
        return Err(AppError::Other(format!("Gecersiz dosya adi: {name}")));
    }
    Ok(trimmed.to_string())
}

async fn download_verified(
    client: &reqwest::Client,
    url: &str,
    expected_sha1: Option<&str>,
    target: &Path,
) -> Result<u64, AppError> {
    if !crate::modrinth::trusted_host(url) {
        return Err(AppError::Other(format!(
            "Indirme adresi guvenilir degil: {}",
            url.split('/').take(3).collect::<Vec<_>>().join("/")
        )));
    }

    let bytes = client
        .get(url)
        .send()
        .await
        .map_err(|error| AppError::Other(format!("Dosya indirilemedi: {error}")))?
        .error_for_status()
        .map_err(|error| AppError::Other(format!("Dosya indirilemedi: {error}")))?
        .bytes()
        .await
        .map_err(|error| AppError::Other(format!("Dosya indirilemedi: {error}")))?;

    if let Some(expected) = expected_sha1 {
        use sha1::{Digest, Sha1};
        let digest = Sha1::digest(&bytes);
        let actual: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
        if !actual.eq_ignore_ascii_case(expected) {
            return Err(AppError::Other(
                "Indirilen dosya ozeti dogrulanamadi".to_string(),
            ));
        }
    }

    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent)?;
    }

    std::fs::write(target, &bytes)?;
    Ok(bytes.len() as u64)
}

async fn install_one(
    app: &AppHandle,
    client: &reqwest::Client,
    key: &str,
    instance: &InstanceSummary,
    mod_id: u64,
    file_id: u64,
    depth: u8,
    visited: &mut HashSet<u64>,
    report: &mut InstallReport,
) -> Result<(), AppError> {
    if !visited.insert(mod_id) {
        return Ok(());
    }

    let (class_id, project_name, icon) = project_class(client, key, mod_id).await?;
    let project_type = project_type_for_class(class_id);
    let Some(folder) = folder_for_class(class_id) else {
        report.warnings.push(format!(
            "{project_name}: bu tur (sinif {class_id}) desteklenmiyor"
        ));
        return Ok(());
    };

    if project_type == "modpack" {
        report.warnings.push(format!(
            "{project_name}: CurseForge modpack kurulumu bu surumde yok. Modpack icin Modrinth kullanin."
        ));
        return Ok(());
    }

    let file = single_file(client, key, mod_id, file_id).await?;
    ensure_compatible(instance, &file, project_type)?;

    let Some(url) = file
        .download_url
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    else {
        return Err(AppError::Other(format!(
            "{project_name}: yazar API indirmesine izin vermiyor. Dosyayi CurseForge sitesinden indirin."
        )));
    };

    let filename = safe_file_name(&file.file_name)?;
    let game_dir = PathBuf::from(&instance.game_directory);
    let target = game_dir.join(folder).join(&filename);

    let already = app
        .state::<AppState>()
        .db
        .with_conn(|conn| {
            db::mods::find_by_project(conn, &instance.id, &format!("cf:{mod_id}"))
        })?;

    if let Some(existing) = already.as_ref() {
        if existing.version_id == format!("cf:{file_id}") {
            report
                .warnings
                .push(format!("{project_name} zaten kurulu"));
            return Ok(());
        }
        let old = game_dir.join(&existing.relative_path);
        if old != target && old.is_file() {
            let _ = std::fs::remove_file(old);
        }
    }

    download_verified(client, url, sha1_expected(&file), &target).await?;

    let relative = format!("{folder}/{filename}");
    let state = app.state::<AppState>();
    let id = uuid::Uuid::new_v4().to_string();
    let record = state.db.with_conn(|conn| {
        db::mods::upsert(
            conn,
            &id,
            &instance.id,
            &format!("cf:{mod_id}"),
            &format!("cf:{file_id}"),
            project_type,
            &project_name,
            &filename,
            &relative,
            icon.as_deref(),
            &file.display_name,
        )
    })?;
    report.installed.push(record);

    tracing::info!(
        instance_id = %instance.id,
        mod_id,
        file_id,
        "CurseForge icerigi kuruldu"
    );

    if depth >= MAX_DEPENDENCY_DEPTH {
        return Ok(());
    }

    for dependency in &file.dependencies {
        if dependency.relation_type != 3 {
            continue;
        }

        let loader = if project_type == "mod" {
            Some(loader_tag(&instance.loader).unwrap_or(""))
        } else {
            None
        };

        let list = match files(
            client,
            key,
            dependency.mod_id,
            Some(&instance.minecraft_version),
            loader,
        )
        .await
        {
            Ok(list) => list,
            Err(error) => {
                report
                    .warnings
                    .push(format!("Bagimlilik listesi alinamadi: {error}"));
                continue;
            }
        };

        let Some(latest) = list
            .iter()
            .find(|item| item.release_type == "release" && item.download_url.is_some())
            .or_else(|| list.iter().find(|item| item.download_url.is_some()))
        else {
            report.warnings.push(format!(
                "Bagimlilik icin uyumlu dosya yok (mod {})",
                dependency.mod_id
            ));
            continue;
        };

        let Ok(dependency_file_id) = latest.id.parse::<u64>() else {
            continue;
        };

        if let Err(error) = Box::pin(install_one(
            app,
            client,
            key,
            instance,
            dependency.mod_id,
            dependency_file_id,
            depth + 1,
            visited,
            report,
        ))
        .await
        {
            report
                .warnings
                .push(format!("Bagimlilik kurulamadi: {error}"));
        }
    }

    Ok(())
}

/// Secilen CurseForge dosyasini profile kurar. Zorunlu bagimliliklar da kurulur.
pub async fn install(
    app: &AppHandle,
    instance_id: &str,
    mod_id: u64,
    file_id: u64,
) -> Result<InstallReport, AppError> {
    let (client, key, instance) = {
        let state = app.state::<AppState>();
        let instance = state
            .db
            .with_conn(|conn| db::instances::find(conn, instance_id))?
            .ok_or_else(|| AppError::Other("Profil bulunamadi".to_string()))?;
        (state.modrinth.clone(), api_key(app)?, instance)
    };

    let mut report = InstallReport {
        installed: Vec::new(),
        warnings: Vec::new(),
        message: String::new(),
    };
    let mut visited = HashSet::new();

    install_one(
        app,
        &client,
        &key,
        &instance,
        mod_id,
        file_id,
        0,
        &mut visited,
        &mut report,
    )
    .await?;

    report.message = if report.installed.is_empty() {
        "Kurulacak yeni dosya yok".to_string()
    } else {
        format!("{} dosya kuruldu", report.installed.len())
    };

    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn class_mapping_is_consistent() {
        assert_eq!(class_id("mod"), Some(6));
        assert_eq!(class_id("shader"), Some(6552));
        assert_eq!(folder_for_class(12), Some("resourcepacks"));
        assert_eq!(project_type_for_class(6552), "shader");
        assert_eq!(class_id("bilinmeyen"), None);
    }

    fn cf_query(project_type: &str, loader: &str) -> CfQuery {
        CfQuery {
            query: String::new(),
            project_type: project_type.to_string(),
            game_version: "1.21.1".to_string(),
            loader: loader.to_string(),
            index: String::new(),
            offset: 0,
            limit: 24,
        }
    }

    fn param<'a>(params: &'a [(&'static str, String)], key: &str) -> Option<&'a str> {
        params
            .iter()
            .find(|(name, _)| *name == key)
            .map(|(_, value)| value.as_str())
    }

    #[test]
    fn search_params_match_project_type() {
        let mods = search_params(&cf_query("mod", "fabric"));
        assert_eq!(param(&mods, "classId"), Some("6"));
        assert_eq!(param(&mods, "modLoaderType"), Some("4"));
        assert_eq!(param(&mods, "gameVersion"), Some("1.21.1"));

        let modpacks = search_params(&cf_query("modpack", "neoforge"));
        assert_eq!(param(&modpacks, "classId"), Some("4471"));
        assert_eq!(param(&modpacks, "modLoaderType"), Some("6"));

        let resourcepacks = search_params(&cf_query("resourcepack", "fabric"));
        assert_eq!(param(&resourcepacks, "classId"), Some("12"));
        assert_eq!(param(&resourcepacks, "gameVersion"), Some("1.21.1"));
        assert_eq!(param(&resourcepacks, "modLoaderType"), None);

        let shaders = search_params(&cf_query("shader", "forge"));
        assert_eq!(param(&shaders, "classId"), Some("6552"));
        assert_eq!(param(&shaders, "gameVersion"), Some("1.21.1"));
        assert_eq!(param(&shaders, "modLoaderType"), None);
    }

    #[test]
    fn file_name_traversal_is_rejected() {
        assert!(safe_file_name("mod.jar").is_ok());
        assert!(safe_file_name("../mod.jar").is_err());
        assert!(safe_file_name("a/b.jar").is_err());
        assert!(safe_file_name("   ").is_err());
    }
}
