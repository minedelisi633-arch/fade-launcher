//! Modrinth v2 API istemcisi.
//!
//! Resmi dokumantasyon: <https://docs.modrinth.com/api/>
//! - Arama `facets` ile filtrelenir (proje turu, kategori/yukleyici, surum).
//! - HTTP 429 gelirse `Retry-After` kadar beklenir ve istek bir kez tekrarlanir.
//! - Hata govdesindeki `description` alani kullaniciya gosterilir.

use std::time::Duration;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::error::AppError;

const API: &str = "https://api.modrinth.com/v2";
/// Modrinth sirasi: one cikan, indirme, takipci, guncelleme.
const MAX_RETRY_WAIT: u64 = 5;

#[derive(Debug, Clone, Deserialize)]
pub struct Hit {
    pub project_id: String,
    pub slug: String,
    pub title: String,
    pub description: String,
    #[serde(default)]
    pub icon_url: Option<String>,
    #[serde(default)]
    pub downloads: u64,
    #[serde(default)]
    pub follows: u64,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub categories: Vec<String>,
    #[serde(default)]
    pub versions: Vec<String>,
    #[serde(default)]
    pub project_type: String,
    #[serde(default)]
    pub gallery: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct SearchResponse {
    hits: Vec<Hit>,
    #[serde(default)]
    total_hits: u64,
    #[serde(default)]
    offset: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchResult {
    pub query: String,
    pub total_hits: u64,
    pub offset: u64,
    pub hits: Vec<HitView>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HitView {
    pub project_id: String,
    pub slug: String,
    pub title: String,
    pub description: String,
    pub icon_url: Option<String>,
    pub downloads: u64,
    pub follows: u64,
    pub author: String,
    pub categories: Vec<String>,
    pub versions: Vec<String>,
    pub project_type: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all(serialize = "camelCase"))]
pub struct GalleryImage {
    pub url: String,
    #[serde(default)]
    pub featured: bool,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all(serialize = "camelCase"))]
pub struct Project {
    pub id: String,
    pub slug: String,
    pub title: String,
    pub description: String,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub icon_url: Option<String>,
    #[serde(default)]
    pub downloads: u64,
    #[serde(default)]
    pub followers: u64,
    #[serde(default)]
    pub categories: Vec<String>,
    #[serde(default)]
    pub additional_categories: Vec<String>,
    #[serde(default)]
    pub loaders: Vec<String>,
    #[serde(default)]
    pub game_versions: Vec<String>,
    #[serde(default)]
    pub project_type: String,
    #[serde(default)]
    pub gallery: Vec<GalleryImage>,
    #[serde(default)]
    pub source_url: Option<String>,
    #[serde(default)]
    pub issues_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all(serialize = "camelCase"))]
pub struct Hashes {
    #[serde(default)]
    pub sha1: Option<String>,
    #[serde(default)]
    pub sha512: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all(serialize = "camelCase"))]
pub struct VersionFile {
    pub url: String,
    pub filename: String,
    #[serde(default)]
    pub primary: bool,
    #[serde(default)]
    pub size: u64,
    #[serde(default)]
    pub hashes: Option<Hashes>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all(serialize = "camelCase"))]
pub struct Dependency {
    #[serde(default)]
    pub version_id: Option<String>,
    #[serde(default)]
    pub project_id: Option<String>,
    #[serde(default)]
    pub file_name: Option<String>,
    /// required | optional | incompatible | embedded
    #[serde(default)]
    pub dependency_type: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all(serialize = "camelCase"))]
pub struct Version {
    pub id: String,
    pub project_id: String,
    pub name: String,
    pub version_number: String,
    /// release | beta | alpha
    #[serde(default)]
    pub version_type: String,
    #[serde(default)]
    pub game_versions: Vec<String>,
    #[serde(default)]
    pub loaders: Vec<String>,
    #[serde(default)]
    pub files: Vec<VersionFile>,
    #[serde(default)]
    pub dependencies: Vec<Dependency>,
    #[serde(default)]
    pub date_published: String,
    #[serde(default)]
    pub downloads: u64,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Tag {
    pub name: String,
    #[serde(default)]
    pub project_type: Option<String>,
    #[serde(default)]
    pub header: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct GameVersionTag {
    pub version: String,
    #[serde(default)]
    pub version_type: String,
    #[serde(default)]
    pub major: bool,
}

/// Arama istegi. Tum alanlar istege baglidir.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchQuery {
    #[serde(default)]
    pub query: String,
    /// mod | modpack | shader | resourcepack | datapack
    #[serde(default)]
    pub project_type: String,
    #[serde(default)]
    pub categories: Vec<String>,
    #[serde(default)]
    pub game_version: String,
    #[serde(default)]
    pub loader: String,
    /// relevance | downloads | follows | newest | updated
    #[serde(default)]
    pub index: String,
    #[serde(default)]
    pub limit: u32,
    #[serde(default)]
    pub offset: u32,
}

fn api_error(status: u16, body: &str) -> AppError {
    let message = serde_json::from_str::<serde_json::Value>(body)
        .ok()
        .and_then(|value| {
            value
                .get("description")
                .or_else(|| value.get("error"))
                .and_then(|v| v.as_str())
                .map(str::to_string)
        })
        .unwrap_or_else(|| format!("HTTP {status}"));

    if status == 429 {
        AppError::Other(format!(
            "Modrinth istek siniri asildi. Biraz bekleyip tekrar deneyin ({message})"
        ))
    } else {
        AppError::Other(format!("Modrinth hatasi: {message}"))
    }
}

/// GET istegi; 429 ve 5xx icin bir kez tekrar dener.
async fn get_json<T: DeserializeOwned>(
    client: &reqwest::Client,
    url: &str,
    params: &[(&str, String)],
) -> Result<T, AppError> {
    for attempt in 0..2 {
        let response = client
            .get(url)
            .query(params)
            .send()
            .await
            .map_err(|err| AppError::Other(format!("Modrinth'e baglanilamadi: {err}")))?;

        let status = response.status();
        if status.is_success() {
            return response
                .json::<T>()
                .await
                .map_err(|err| AppError::Other(format!("Modrinth yaniti okunamadi: {err}")));
        }

        let retry_after = response
            .headers()
            .get("retry-after")
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.parse::<u64>().ok());

        let body = response.text().await.unwrap_or_default();

        let retryable = status.as_u16() == 429 || status.is_server_error();
        if retryable && attempt == 0 {
            let wait = retry_after.unwrap_or(1).min(MAX_RETRY_WAIT);
            tokio::time::sleep(Duration::from_secs(wait.max(1))).await;
            continue;
        }

        return Err(api_error(status.as_u16(), &body));
    }

    Err(AppError::Other("Modrinth istegi tamamlanamadi".to_string()))
}

/// Mod yukleyicisi filtresi yalnizca mod ve modpack icin anlamlidir.
fn supports_loader(project_type: &str) -> bool {
    matches!(project_type, "mod" | "modpack")
}

fn facets_for(query: &SearchQuery) -> String {
    let mut groups: Vec<Vec<String>> = Vec::new();
    let project_type = query.project_type.trim();
    let project_type = if project_type.is_empty() {
        "mod"
    } else {
        project_type
    };
    groups.push(vec![format!("project_type:{project_type}")]);

    if !query.game_version.trim().is_empty() {
        groups.push(vec![format!("versions:{}", query.game_version.trim())]);
    }

    // Resource pack ve shader'lar mod yukleyicisine bagli degildir; yukleyici
    // facet'i gonderilirse API 0 sonuc doner. Yalnizca mod ve modpack icin ekle.
    if supports_loader(project_type) && !query.loader.trim().is_empty() {
        groups.push(vec![format!("categories:{}", query.loader.trim())]);
    }

    if !query.categories.is_empty() {
        let selected: Vec<String> = query
            .categories
            .iter()
            .filter(|value| !value.trim().is_empty())
            .map(|value| format!("categories:{}", value.trim()))
            .collect();
        if !selected.is_empty() {
            groups.push(selected);
        }
    }

    serde_json::to_string(&groups).unwrap_or_else(|_| "[]".to_string())
}

pub async fn search(client: &reqwest::Client, query: &SearchQuery) -> Result<SearchResult, AppError> {
    let index = match query.index.as_str() {
        "downloads" | "follows" | "newest" | "updated" => query.index.clone(),
        _ => {
            if query.query.trim().is_empty() {
                "downloads".to_string()
            } else {
                "relevance".to_string()
            }
        }
    };

    let limit = query.limit.clamp(1, 50).to_string();
    let offset = query.offset.to_string();
    let facets = facets_for(query);

    let response: SearchResponse = get_json(
        client,
        &format!("{API}/search"),
        &[
            ("query", query.query.trim().to_string()),
            ("facets", facets),
            ("index", index),
            ("limit", limit),
            ("offset", offset),
        ],
    )
    .await?;

    Ok(SearchResult {
        query: query.query.clone(),
        total_hits: response.total_hits.max(response.hits.len() as u64),
        offset: response.offset,
        hits: response
            .hits
            .into_iter()
            .map(|hit| HitView {
                project_id: hit.project_id,
                slug: hit.slug,
                title: hit.title,
                description: hit.description,
                icon_url: hit.icon_url,
                downloads: hit.downloads,
                follows: hit.follows,
                author: hit.author,
                categories: hit.categories,
                versions: hit.versions,
                project_type: if hit.project_type.is_empty() {
                    query.project_type.clone()
                } else {
                    hit.project_type
                },
            })
            .collect(),
    })
}

pub async fn project(client: &reqwest::Client, id: &str) -> Result<Project, AppError> {
    get_json(client, &format!("{API}/project/{id}"), &[]).await
}

/// Bir projenin surumleri. `game_version`/`loader` verilirse sunucu tarafinda filtrelenir.
pub async fn versions(
    client: &reqwest::Client,
    id: &str,
    game_version: Option<&str>,
    loader: Option<&str>,
) -> Result<Vec<Version>, AppError> {
    let mut params: Vec<(&str, String)> = Vec::new();
    if let Some(version) = game_version.filter(|value| !value.trim().is_empty()) {
        params.push((
            "game_versions",
            serde_json::json!([version.trim()]).to_string(),
        ));
    }
    if let Some(loader) = loader.filter(|value| !value.trim().is_empty()) {
        params.push(("loaders", serde_json::json!([loader.trim()]).to_string()));
    }

    let mut list: Vec<Version> =
        get_json(client, &format!("{API}/project/{id}/version"), &params).await?;
    list.sort_by(|a, b| b.date_published.cmp(&a.date_published));
    Ok(list)
}

pub async fn version(client: &reqwest::Client, id: &str) -> Result<Version, AppError> {
    get_json(client, &format!("{API}/version/{id}"), &[]).await
}

pub async fn categories(client: &reqwest::Client) -> Result<Vec<Tag>, AppError> {
    get_json(client, &format!("{API}/tag/category"), &[]).await
}

pub async fn loaders(client: &reqwest::Client) -> Result<Vec<Tag>, AppError> {
    get_json(client, &format!("{API}/tag/loader"), &[]).await
}

pub async fn game_versions(client: &reqwest::Client) -> Result<Vec<GameVersionTag>, AppError> {
    get_json(client, &format!("{API}/tag/game_version"), &[]).await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn query(project_type: &str, loader: &str) -> SearchQuery {
        SearchQuery {
            query: String::new(),
            project_type: project_type.to_string(),
            categories: Vec::new(),
            game_version: "1.21.1".to_string(),
            loader: loader.to_string(),
            index: String::new(),
            limit: 24,
            offset: 0,
        }
    }

    #[test]
    fn loader_facet_only_for_mod_and_modpack() {
        let mods = facets_for(&query("mod", "fabric"));
        assert!(mods.contains("project_type:mod"));
        assert!(mods.contains("categories:fabric"));
        assert!(mods.contains("versions:1.21.1"));

        let modpacks = facets_for(&query("modpack", "neoforge"));
        assert!(modpacks.contains("project_type:modpack"));
        assert!(modpacks.contains("categories:neoforge"));

        let resourcepacks = facets_for(&query("resourcepack", "fabric"));
        assert!(resourcepacks.contains("project_type:resourcepack"));
        assert!(resourcepacks.contains("versions:1.21.1"));
        assert!(!resourcepacks.contains("categories:"));

        let shaders = facets_for(&query("shader", "forge"));
        assert!(shaders.contains("project_type:shader"));
        assert!(shaders.contains("versions:1.21.1"));
        assert!(!shaders.contains("categories:"));
    }
}

/// Yalnizca bu alan adlarindan indirmeye izin verilir (modpack dahil).
pub fn trusted_host(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    [
        "https://cdn.modrinth.com/",
        "https://cdn-raw.modrinth.com/",
        "https://github.com/",
        "https://objects.githubusercontent.com/",
        "https://raw.githubusercontent.com/",
        "https://edge.forgecdn.net/",
        "https://mediafilez.forgecdn.net/",
        "https://media.forgecdn.net/",
    ]
    .iter()
    .any(|prefix| lower.starts_with(prefix))
}
