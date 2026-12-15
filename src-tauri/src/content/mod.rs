//! Modrinth proje kurulumu (mod, resource pack, shader) ve .mrpack modpack kurulumu.
//!
//! Kurallar:
//! - Hedef profilin Minecraft surumu ve mod yukleyicisi ile uyumsuz surum kurulmaz.
//! - Dosyalar once `.part` olarak iner, SHA-1 dogrulanir, sonra yerine tasinir.
//! - Zorunlu bagimliliklar otomatik kurulur; uyumsuz bagimliliklar rapor edilir.
//! - `.mrpack` icindeki yalnizca guvenilir alan adlarindan indirilen dosyalar kabul edilir.

use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::{Component, Path, PathBuf};

use serde::Deserialize;
use tauri::{AppHandle, Manager};

use crate::db;
use crate::db::instances::InstanceSummary;
use crate::db::mods::InstalledContent;
use crate::error::AppError;
use crate::modrinth::{self, Hashes, Project, Version};
use crate::settings;
use crate::state::AppState;

const MAX_DEPTH: u8 = 4;

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallReport {
    pub installed: Vec<InstalledContent>,
    pub warnings: Vec<String>,
    pub message: String,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModpackReport {
    pub name: String,
    pub installed_files: u32,
    pub overrides: u32,
    pub skipped_external: Vec<String>,
    pub skipped_unsupported: Vec<String>,
    pub warnings: Vec<String>,
    pub message: String,
}

fn folder_for(project_type: &str) -> Option<&'static str> {
    match project_type {
        "mod" => Some("mods"),
        "resourcepack" => Some("resourcepacks"),
        "shader" => Some("shaderpacks"),
        "datapack" => Some("datapacks"),
        _ => None,
    }
}

fn loader_key(loader: &str) -> &str {
    match loader {
        "fabric" => "fabric",
        "forge" => "forge",
        "neoforge" => "neoforge",
        "quilt" => "quilt",
        _ => "vanilla",
    }
}

/// Surumun hedef profille uyumunu denetler. Hata mesaji kullaniciya gosterilir.
fn ensure_compatible(instance: &InstanceSummary, project_type: &str, version: &Version) -> Result<(), AppError> {
    if project_type == "mod" || project_type == "modpack" {
        if loader_key(&instance.loader) == "vanilla" {
            return Err(AppError::Other(format!(
                "{} profili Vanilla. Mod kurmak icin Fabric, Forge veya NeoForge profili kullanin.",
                instance.name
            )));
        }
    }

    if !version.game_versions.is_empty()
        && !version.game_versions.iter().any(|value| value == &instance.minecraft_version)
    {
        return Err(AppError::Other(format!(
            "Bu surum Minecraft {} icin. Profil ise {} kullaniyor.",
            version.game_versions.join(", "),
            instance.minecraft_version
        )));
    }

    if project_type == "mod" && !version.loaders.is_empty() {
        let instance_loader = loader_key(&instance.loader);
        if !version
            .loaders
            .iter()
            .any(|loader| loader_key(loader) == instance_loader)
        {
            return Err(AppError::Other(format!(
                "Bu dosya {} icin. Profil ise {} kullaniyor.",
                version.loaders.join(", "),
                instance_loader
            )));
        }
    }

    Ok(())
}

fn primary_file(version: &Version) -> Option<&modrinth::VersionFile> {
    version
        .files
        .iter()
        .find(|file| file.primary)
        .or_else(|| version.files.first())
}

fn sha1_hex(bytes: &[u8]) -> String {
    use sha1::{Digest, Sha1};
    let digest = Sha1::digest(bytes);
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

async fn download_verified(
    client: &reqwest::Client,
    url: &str,
    hashes: Option<&Hashes>,
    target: &Path,
) -> Result<u64, AppError> {
    if !modrinth::trusted_host(url) {
        return Err(AppError::Other(format!(
            "Indirme adresi guvenilir degil: {}",
            url.split('/').take(3).collect::<Vec<_>>().join("/")
        )));
    }

    let response = client
        .get(url)
        .send()
        .await
        .map_err(|err| AppError::Other(format!("Dosya indirilemedi: {err}")))?
        .error_for_status()
        .map_err(|err| AppError::Other(format!("Dosya indirilemedi: {err}")))?;

    let bytes = response
        .bytes()
        .await
        .map_err(|err| AppError::Other(format!("Dosya indirilemedi: {err}")))?;

    if let Some(expected) = hashes.and_then(|hashes| hashes.sha1.as_deref()) {
        let actual = sha1_hex(&bytes);
        if !actual.eq_ignore_ascii_case(expected.trim()) {
            return Err(AppError::Other(
                "Indirilen dosya ozeti dogrulanamadi".to_string(),
            ));
        }
    }

    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let part = target.with_extension(format!(
        "{}.part",
        target
            .extension()
            .and_then(|value| value.to_str())
            .unwrap_or("bin")
    ));

    std::fs::write(&part, &bytes)?;
    std::fs::rename(&part, target)?;

    Ok(bytes.len() as u64)
}

/// Profildeki dosya yoluna guvenli bicimde goreli yol ekler.
fn safe_join(root: &Path, relative: &str) -> Result<PathBuf, AppError> {
    let candidate = Path::new(relative);
    if candidate.is_absolute()
        || candidate.components().any(|component| {
            matches!(
                component,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        })
    {
        return Err(AppError::Other(format!(
            "Gecersiz dosya yolu: {relative}"
        )));
    }
    Ok(root.join(candidate))
}

fn best_version(list: &[Version]) -> Option<Version> {
    list.iter()
        .find(|version| version.version_type == "release")
        .or_else(|| list.first())
        .cloned()
}

async fn resolve_dependency_version(
    client: &reqwest::Client,
    instance: &InstanceSummary,
    dependency: &modrinth::Dependency,
    project_type: &str,
) -> Result<Option<Version>, AppError> {
    if let Some(version_id) = dependency.version_id.as_deref() {
        let version = modrinth::version(client, version_id).await?;
        return Ok(Some(version));
    }

    let Some(project_id) = dependency.project_id.as_deref() else {
        return Ok(None);
    };

    let loader = if project_type == "mod" {
        Some(loader_key(&instance.loader))
    } else {
        None
    };

    let list = modrinth::versions(
        client,
        project_id,
        Some(&instance.minecraft_version),
        loader,
    )
    .await?;

    Ok(best_version(&list))
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DependencyPreviewItem {
    pub project_id: String,
    pub title: String,
    pub slug: String,
    pub icon_url: Option<String>,
    pub project_type: String,
    pub version_id: String,
    pub version_number: String,
    pub file_name: String,
    pub already_installed: bool,
    pub resolved: bool,
}

/// Kurulum oncesi gosterilecek zorunlu bagimliliklari cozer; hicbir sey indirmez.
pub async fn dependency_preview(
    app: &AppHandle,
    instance_id: &str,
    project_id: &str,
    version_id: Option<String>,
) -> Result<Vec<DependencyPreviewItem>, AppError> {
    let client = {
        let state = app.state::<AppState>();
        state.modrinth.clone()
    };
    let state = app.state::<AppState>();
    let instance = state
        .db
        .with_conn(|conn| db::instances::find(conn, instance_id))?
        .ok_or_else(|| AppError::Other("Profil bulunamadi".to_string()))?;

    let project: Project = modrinth::project(&client, project_id).await?;
    let project_type = if project.project_type.is_empty() {
        "mod".to_string()
    } else {
        project.project_type.clone()
    };

    let version = match version_id.as_deref() {
        Some(id) => modrinth::version(&client, id).await?,
        None => {
            let loader = if project.project_type == "mod" {
                loader_key(&instance.loader).to_string()
            } else {
                String::new()
            };
            let list = modrinth::versions(
                &client,
                project_id,
                Some(&instance.minecraft_version),
                if loader.is_empty() { None } else { Some(loader.as_str()) },
            )
            .await?;
            best_version(&list)
                .ok_or_else(|| AppError::Other("Uyumlu surum bulunamadi".to_string()))?
        }
    };

    let mut items = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let mut queue: Vec<modrinth::Dependency> = version
        .dependencies
        .iter()
        .filter(|dep| dep.dependency_type == "required")
        .cloned()
        .collect();
    let mut depth = 0u8;
    while let Some(dep) = queue.pop() {
        depth += 1;
        if depth > 40 {
            break;
        }
        let Some(dep_project_id) = dep.project_id.clone().or_else(|| {
            dep.version_id
                .clone()
                .map(|_| String::new())
        }) else {
            continue;
        };
        let label = dep
            .file_name
            .clone()
            .unwrap_or_else(|| dep_project_id.clone());
        if dep.version_id.is_some() && dep.project_id.is_none() {
            // Surum kimligi tek basina proje kimligi degildir; kurulumda cozulecek.
            items.push(DependencyPreviewItem {
                project_id: dep.version_id.clone().unwrap_or_default(),
                title: label,
                slug: String::new(),
                icon_url: None,
                project_type: String::new(),
                version_id: dep.version_id.clone().unwrap_or_default(),
                version_number: String::new(),
                file_name: String::new(),
                already_installed: false,
                resolved: false,
            });
            continue;
        }
        if dep_project_id.is_empty() || !seen.insert(dep_project_id.clone()) {
            continue;
        }
        let dep_version = match resolve_dependency_version(&client, &instance, &dep, &project_type).await {
            Ok(value) => value,
            Err(_) => None,
        };
        let (dep_project, dep_type) = match modrinth::project(&client, &dep_project_id).await {
            Ok(value) => {
                let kind = value.project_type.clone();
                (Some(value), kind)
            }
            Err(_) => (None, String::new()),
        };
        let file_name = dep_version
            .as_ref()
            .and_then(|value| primary_file(value))
            .map(|file| file.filename.clone())
            .unwrap_or_else(|| dep.file_name.clone().unwrap_or_else(|| dep_project_id.clone()));
        let already = dep_project.as_ref().map(|value| {
            state
                .db
                .with_conn(|conn| db::mods::find_by_project(conn, instance_id, &value.id))
                .ok()
                .flatten()
                .map(|record| dep_version.as_ref().map(|v| record.version_id == v.id).unwrap_or(true))
                .unwrap_or(false)
        }).unwrap_or(false);
        items.push(DependencyPreviewItem {
            project_id: dep_project.as_ref().map(|value| value.id.clone()).unwrap_or_else(|| dep_project_id.clone()),
            title: dep_project.as_ref().map(|value| value.title.clone()).unwrap_or_else(|| label.clone()),
            slug: dep_project.as_ref().map(|value| value.slug.clone()).unwrap_or_default(),
            icon_url: dep_project.as_ref().and_then(|value| value.icon_url.clone()),
            project_type: dep_type,
            version_id: dep_version.as_ref().map(|value| value.id.clone()).unwrap_or_default(),
            version_number: dep_version.as_ref().map(|value| value.version_number.clone()).unwrap_or_default(),
            file_name,
            already_installed: already,
            resolved: dep_version.is_some(),
        });
        if let Some(value) = dep_version.as_ref() {
            for nested in value.dependencies.iter().filter(|item| item.dependency_type == "required") {
                queue.push(nested.clone());
            }
        }
    }
    Ok(items)
}

/// Tek bir Modrinth projesini kurar; zorunlu bagimliliklari da indirir.
pub async fn install_project(
    app: &AppHandle,
    instance_id: &str,
    project_id: &str,
    version_id: Option<String>,
) -> Result<InstallReport, AppError> {
    let client = {
        let state = app.state::<AppState>();
        state.modrinth.clone()
    };
    let mut installed = Vec::new();
    let mut warnings = Vec::new();
    let mut visited = HashSet::new();
    let mut depth = 0u8;

    install_recursive(
        app,
        &client,
        instance_id,
        project_id,
        version_id.as_deref(),
        &mut installed,
        &mut warnings,
        &mut visited,
        &mut depth,
    )
    .await?;

    let message = if installed.is_empty() {
        "Kurulacak yeni dosya yok".to_string()
    } else {
        format!("{} dosya kuruldu", installed.len())
    };

    Ok(InstallReport {
        installed,
        warnings,
        message,
    })
}

#[allow(clippy::too_many_arguments)]
async fn install_recursive(
    app: &AppHandle,
    client: &reqwest::Client,
    instance_id: &str,
    project_id: &str,
    version_id: Option<&str>,
    installed: &mut Vec<InstalledContent>,
    warnings: &mut Vec<String>,
    visited: &mut HashSet<String>,
    depth: &mut u8,
) -> Result<(), AppError> {
    if *depth > MAX_DEPTH {
        warnings.push("Bagimlilik zinciri cok derin, kalanlar atlandi".to_string());
        return Ok(());
    }
    if !visited.insert(project_id.to_string()) {
        return Ok(());
    }

    let state = app.state::<AppState>();
    let instance = state
        .db
        .with_conn(|conn| db::instances::find(conn, instance_id))?
        .ok_or_else(|| AppError::Other("Profil bulunamadi".to_string()))?;

    let project: Project = modrinth::project(client, project_id).await?;
    let project_type = if project.project_type.is_empty() {
        "mod".to_string()
    } else {
        project.project_type.clone()
    };

    let folder = folder_for(&project_type)
        .ok_or_else(|| AppError::Other("Bu proje turu desteklenmiyor".to_string()))?;

    if (project_type == "mod" || project_type == "modpack")
        && loader_key(&instance.loader) == "vanilla"
    {
        return Err(AppError::Other(format!(
            "{} profili Vanilla. {} kurmak icin Fabric, Forge veya NeoForge profili gerekir.",
            instance.name, project.title
        )));
    }

    let version = match version_id {
        Some(id) => {
            let version = modrinth::version(client, id).await?;
            if version.project_id != project.id && version.project_id != project.slug {
                return Err(AppError::Other(
                    "Secilen surum bu projeye ait degil".to_string(),
                ));
            }
            version
        }
        None => {
            let loader = if project_type == "mod" || project_type == "modpack" {
                Some(loader_key(&instance.loader))
            } else {
                None
            };
            let list = modrinth::versions(
                client,
                &project.id,
                Some(&instance.minecraft_version),
                loader,
            )
            .await?;
            best_version(&list).ok_or_else(|| {
                AppError::Other(format!(
                    "{} icin Minecraft {} uyumlu surum bulunamadi",
                    project.title, instance.minecraft_version
                ))
            })?
        }
    };

    ensure_compatible(&instance, &project_type, &version)?;

    let already = state
        .db
        .with_conn(|conn| db::mods::find_by_project(conn, instance_id, &project.id))?;
    if let Some(existing) = already.as_ref() {
        if existing.version_id == version.id {
            warnings.push(format!("{} zaten kurulu", project.title));
            return Ok(());
        }
    }

    let file = primary_file(&version)
        .ok_or_else(|| AppError::Other("Surumde indirilecek dosya yok".to_string()))?
        .clone();

    let game_dir = PathBuf::from(&instance.game_directory);
    let target = safe_join(&game_dir.join(folder), &file.filename)?;

    download_verified(client, &file.url, file.hashes.as_ref(), &target).await?;

    // Eski dosya farkli adla duruyorsa kaldir.
    if let Some(existing) = already.as_ref() {
        let old = game_dir.join(&existing.relative_path);
        if old != target && old.is_file() {
            let _ = std::fs::remove_file(old);
        }
    }

    let relative = format!("{folder}/{}", file.filename);
    let id = uuid::Uuid::new_v4().to_string();
    let record = state.db.with_conn(|conn| {
        db::mods::upsert(
            conn,
            &id,
            instance_id,
            &project.id,
            &version.id,
            &project_type,
            &project.title,
            &file.filename,
            &relative,
            project.icon_url.as_deref(),
            &version.version_number,
        )
    })?;
    installed.push(record);

    tracing::info!(
        instance_id,
        project = %project.slug,
        version = %version.version_number,
        "icerik kuruldu"
    );

    for dependency in &version.dependencies {
        match dependency.dependency_type.as_str() {
            "required" => {
                if let Some(dep_project) = dependency.project_id.as_deref() {
                    let dep_version = resolve_dependency_version(
                        client,
                        &instance,
                        dependency,
                        &project_type,
                    )
                    .await?;

                    if let Some(dep_version) = dep_version {
                        let mut child_depth = *depth + 1;
                        if let Err(error) = Box::pin(install_recursive(
                            app,
                            client,
                            instance_id,
                            dep_project,
                            Some(&dep_version.id),
                            installed,
                            warnings,
                            visited,
                            &mut child_depth,
                        ))
                        .await
                        {
                            warnings.push(format!("Bagimlilik kurulamadi: {error}"));
                        }
                    } else {
                        warnings.push(format!(
                            "Zorunlu bagimlilik uyumlu surum bulunamadi: {}",
                            dependency
                                .file_name
                                .clone()
                                .unwrap_or_else(|| dep_project.to_string())
                        ));
                    }
                }
            }
            "incompatible" => warnings.push(format!(
                "Uyumsuz bagimlilik: {}",
                dependency
                    .project_id
                    .clone()
                    .or_else(|| dependency.version_id.clone())
                    .unwrap_or_else(|| "bilinmiyor".to_string())
            )),
            "optional" => warnings.push(format!(
                "Istege bagli bagimlilik: {}",
                dependency
                    .project_id
                    .clone()
                    .unwrap_or_else(|| "bilinmiyor".to_string())
            )),
            _ => {}
        }
    }

    Ok(())
}

/// Kurulu icerigi gunceller (ayni proje icin en yeni uyumlu surum).
pub async fn update_content(
    app: &AppHandle,
    content_id: &str,
) -> Result<InstallReport, AppError> {
    let (record, instance) = {
        let state = app.state::<AppState>();
        let record = state
            .db
            .with_conn(|conn| db::mods::find(conn, content_id))?
            .ok_or_else(|| AppError::Other("Icerik bulunamadi".to_string()))?;
        let instance = state
            .db
            .with_conn(|conn| db::instances::find(conn, &record.instance_id))?
            .ok_or_else(|| AppError::Other("Profil bulunamadi".to_string()))?;
        (record, instance)
    };

    let project_id = if record.project_id.starts_with("file:") {
        return Err(AppError::Other(
            "Bu dosya modpack parcasidir; guncelleme modpack uzerinden yapilir".to_string(),
        ));
    } else {
        record.project_id.clone()
    };

    let client = {
        let state = app.state::<AppState>();
        state.modrinth.clone()
    };

    let loader = if record.project_type == "mod" {
        Some(loader_key(&instance.loader))
    } else {
        None
    };
    let list = modrinth::versions(
        &client,
        &project_id,
        Some(&instance.minecraft_version),
        loader,
    )
    .await?;

    let newest = best_version(&list)
        .ok_or_else(|| AppError::Other("Yeni surum bulunamadi".to_string()))?;

    if newest.id == record.version_id {
        return Ok(InstallReport {
            installed: Vec::new(),
            warnings: Vec::new(),
            message: "Zaten guncel".to_string(),
        });
    }

    install_project(app, &record.instance_id, &project_id, Some(newest.id)).await
}

// --- .mrpack modpack -------------------------------------------------------

#[derive(Debug, Deserialize)]
struct MrpackIndex {
    #[serde(default)]
    name: String,
    #[serde(rename = "versionId", default)]
    version_id: String,
    #[serde(default)]
    files: Vec<MrpackFile>,
    #[serde(default)]
    dependencies: HashMap<String, String>,
}

#[derive(Debug, Deserialize)]
struct MrpackFile {
    path: String,
    #[serde(default)]
    hashes: Option<Hashes>,
    #[serde(default)]
    env: Option<MrpackEnv>,
    #[serde(default)]
    downloads: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct MrpackEnv {
    #[serde(default)]
    client: Option<String>,
}

fn expected_loader_key(loader: &str) -> Option<&'static str> {
    match loader {
        "fabric" => Some("fabric-loader"),
        "quilt" => Some("quilt-loader"),
        "forge" => Some("forge"),
        "neoforge" => Some("neoforge"),
        _ => None,
    }
}

/// Bir .mrpack dosyasini indirip profile kurar.
pub async fn install_modpack(
    app: &AppHandle,
    instance_id: &str,
    version_id: &str,
) -> Result<ModpackReport, AppError> {
    let (client, downloads_dir) = {
        let state = app.state::<AppState>();

        // Indirme klasoru ayari kullanilir; bos veya gecersizse varsayilan klasore donulur.
        let default_dir = state.paths.downloads.clone();
        let downloads_dir = settings::load(&state.db, &state.paths.downloads_display())
            .ok()
            .map(|value| PathBuf::from(value.download_dir.trim().to_string()))
            .filter(|value| value.is_absolute())
            .unwrap_or(default_dir);

        (state.modrinth.clone(), downloads_dir)
    };

    let instance = {
        let state = app.state::<AppState>();
        state
            .db
            .with_conn(|conn| db::instances::find(conn, instance_id))?
            .ok_or_else(|| AppError::Other("Profil bulunamadi".to_string()))?
    };

    let version = modrinth::version(&client, version_id).await?;
    let project = modrinth::project(&client, &version.project_id).await?;
    ensure_compatible(&instance, "modpack", &version)?;

    let file = version
        .files
        .iter()
        .find(|file| file.filename.to_ascii_lowercase().ends_with(".mrpack"))
        .or_else(|| primary_file(&version))
        .ok_or_else(|| AppError::Other("Modpack dosyasi yok".to_string()))?
        .clone();

    if !file.filename.to_ascii_lowercase().ends_with(".mrpack") {
        return Err(AppError::Other(
            "Bu surum .mrpack dosyasi sunmuyor".to_string(),
        ));
    }

    std::fs::create_dir_all(&downloads_dir)?;
    let archive_path = downloads_dir.join(format!("{}-{}", project.slug, file.filename));
    download_verified(&client, &file.url, file.hashes.as_ref(), &archive_path).await?;

    let archive_file = std::fs::File::open(&archive_path)?;
    let mut archive = zip::ZipArchive::new(archive_file)
        .map_err(|err| AppError::Other(format!("Modpack dosyasi acilamadi: {err}")))?;

    let mut index_text = String::new();
    {
        let mut index_entry = archive
            .by_name("modrinth.index.json")
            .map_err(|_| AppError::Other("modrinth.index.json bulunamadi".to_string()))?;
        index_entry
            .read_to_string(&mut index_text)
            .map_err(|err| AppError::Other(format!("Modpack indeksi okunamadi: {err}")))?;
    }

    let index: MrpackIndex = serde_json::from_str(&index_text)
        .map_err(|err| AppError::Other(format!("Modpack indeksi gecersiz: {err}")))?;

    let required_mc = index.dependencies.get("minecraft").cloned().unwrap_or_default();
    if !required_mc.is_empty() && required_mc != instance.minecraft_version {
        return Err(AppError::Other(format!(
            "Modpack Minecraft {required_mc} istiyor; profil {} kullaniyor.",
            instance.minecraft_version
        )));
    }

    if let Some(expected) = expected_loader_key(&instance.loader) {
        let declared = index
            .dependencies
            .iter()
            .find(|(key, _)| key.ends_with("loader") || key.as_str() == expected)
            .map(|(key, value)| format!("{key} {value}"));
        let has_loader = index.dependencies.keys().any(|key| key.contains("loader")) || index
            .dependencies
            .keys()
            .any(|key| key == "forge" || key == "neoforge");
        if !has_loader {
            return Err(AppError::Other(
                "Modpack mod yukleyici bildirmiyor; profil ile uyum kontrol edilemedi".to_string(),
            ));
        }
        if !index.dependencies.keys().any(|key| key == expected) {
            return Err(AppError::Other(format!(
                "Modpack {} istiyor; profil {} kullaniyor.",
                declared.unwrap_or_else(|| "baska bir yukleyici".to_string()),
                instance.loader
            )));
        }
    } else if index.dependencies.keys().any(|key| key.contains("loader"))
        || index.dependencies.keys().any(|key| key == "forge" || key == "neoforge")
    {
        return Err(AppError::Other(
            "Bu modpack bir mod yukleyici istiyor; profil Vanilla".to_string(),
        ));
    }

    let game_dir = PathBuf::from(&instance.game_directory);
    std::fs::create_dir_all(&game_dir)?;

    let mut report = ModpackReport {
        name: if index.name.is_empty() {
            project.title.clone()
        } else {
            index.name.clone()
        },
        installed_files: 0,
        overrides: 0,
        skipped_external: Vec::new(),
        skipped_unsupported: Vec::new(),
        warnings: Vec::new(),
        message: String::new(),
    };

    let state = app.state::<AppState>();

    for item in &index.files {
        if item
            .env
            .as_ref()
            .and_then(|env| env.client.as_deref())
            == Some("unsupported")
        {
            report.skipped_unsupported.push(item.path.clone());
            continue;
        }

        let Some(url) = item.downloads.first() else {
            report.skipped_external.push(item.path.clone());
            continue;
        };

        if !modrinth::trusted_host(url) {
            report.skipped_external.push(item.path.clone());
            continue;
        }

        let target = match safe_join(&game_dir, &item.path) {
            Ok(path) => path,
            Err(_) => {
                report.skipped_external.push(item.path.clone());
                continue;
            }
        };

        match download_verified(&client, url, item.hashes.as_ref(), &target).await {
            Ok(_) => {
                report.installed_files += 1;
                record_modpack_file(&state, &instance, &index, &project, item, &target);
            }
            Err(error) => report
                .warnings
                .push(format!("{} indirilemedi: {error}", item.path)),
        }
    }

    // overrides ve client-overrides klasorlerini profile kopyala.
    let names: Vec<String> = archive.file_names().map(str::to_string).collect();
    for name in names {
        let strip_prefix = if let Some(rest) = name.strip_prefix("overrides/") {
            Some(rest.to_string())
        } else {
            name.strip_prefix("client-overrides/").map(str::to_string)
        };

        let Some(relative) = strip_prefix else {
            continue;
        };
        if relative.is_empty() {
            continue;
        }

        let target = match safe_join(&game_dir, &relative) {
            Ok(path) => path,
            Err(_) => continue,
        };

        let mut entry = match archive.by_name(&name) {
            Ok(entry) => entry,
            Err(_) => continue,
        };

        if entry.is_dir() {
            std::fs::create_dir_all(&target)?;
            continue;
        }

        let mut buffer = Vec::new();
        entry
            .read_to_end(&mut buffer)
            .map_err(|err| AppError::Other(format!("Override okunamadi: {err}")))?;

        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&target, buffer)?;
        report.overrides += 1;

        if relative.starts_with("mods/") && relative.to_ascii_lowercase().ends_with(".jar") {
            let filename = target
                .file_name()
                .and_then(|value| value.to_str())
                .unwrap_or(&relative)
                .to_string();
            let id = uuid::Uuid::new_v4().to_string();
            let _ = state.db.with_conn(|conn| {
                db::mods::upsert(
                    conn,
                    &id,
                    &instance.id,
                    &format!("file:{relative}"),
                    &index.version_id,
                    "mod",
                    filename.trim_end_matches(".jar"),
                    &filename,
                    &relative,
                    None,
                    &index.version_id,
                )
            });
        }
    }

    report.message = format!(
        "{} dosya, {} override kuruldu",
        report.installed_files, report.overrides
    );

    tracing::info!(
        instance_id = %instance.id,
        pack = %project.slug,
        files = report.installed_files,
        overrides = report.overrides,
        "modpack kuruldu"
    );

    Ok(report)
}

fn record_modpack_file(
    state: &AppState,
    instance: &InstanceSummary,
    index: &MrpackIndex,
    _project: &Project,
    item: &MrpackFile,
    target: &Path,
) {
    if !item.path.starts_with("mods/") || !item.path.to_ascii_lowercase().ends_with(".jar") {
        return;
    }

    let filename = target
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or(&item.path)
        .to_string();
    let id = uuid::Uuid::new_v4().to_string();

    let _ = state.db.with_conn(|conn| {
        db::mods::upsert(
            conn,
            &id,
            &instance.id,
            &format!("file:{}", item.path),
            &index.version_id,
            "mod",
            filename.trim_end_matches(".jar"),
            &filename,
            &item.path,
            None,
            &index.version_id,
        )
    });
}
