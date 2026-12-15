//! Java tespiti, surum eslesmesi ve Mojang runtime hazirligi.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;

use serde::Serialize;

use crate::error::AppError;

/// Minecraft surumunun istedigi Java ana surumu (onbellek).
static REQUIRED_CACHE: Mutex<Option<HashMap<String, u32>>> = Mutex::new(None);

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JavaInfo {
    pub path: String,
    /// Tam surum: "21.0.4"
    pub version: String,
    /// Ana surum: 21
    pub major: u32,
    /// Yol ismi (Adoptium, Microsoft, Zulu...)
    pub vendor: String,
    pub bundled: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JavaDecision {
    pub path: String,
    pub major: u32,
    pub required: u32,
    pub compatible: bool,
    /// auto | profile | bundled | missing
    pub source: String,
    pub message: String,
}

fn version_major(version: &str) -> u32 {
    let cleaned = version.trim();
    if let Some(rest) = cleaned.strip_prefix("1.") {
        return rest
            .split(['.', '_', '-'])
            .next()
            .and_then(|value| value.parse().ok())
            .unwrap_or(8);
    }
    cleaned
        .split(['.', '_', '-', '+'])
        .next()
        .and_then(|value| value.parse().ok())
        .unwrap_or(0)
}

/// `<java_home>/release` dosyasindaki JAVA_VERSION satirini okur.
fn version_from_release(home: &Path) -> Option<String> {
    let text = std::fs::read_to_string(home.join("release")).ok()?;
    for line in text.lines() {
        if let Some(value) = line.strip_prefix("JAVA_VERSION=") {
            return Some(value.trim().trim_matches('"').to_string());
        }
    }
    None
}

/// Calistirilabilir dosyadan `java -version` ciktisini okur.
fn version_from_binary(java: &Path) -> Option<String> {
    let mut command = Command::new(java);
    command.arg("-version");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }

    let output = command.output().ok()?;
    let text = String::from_utf8_lossy(&output.stderr);
    let first = text.lines().next()?;
    let start = first.find('"')? + 1;
    let rest = &first[start..];
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

fn java_from_home(home: &Path, vendor: &str, bundled: bool) -> Option<JavaInfo> {
    let candidates = [
        home.join("bin").join("javaw.exe"),
        home.join("bin").join("java.exe"),
    ];
    let binary = candidates.into_iter().find(|path| path.is_file())?;

    // javaw -version cikti vermez; surum icin java.exe kullanilir.
    let probe = home.join("bin").join("java.exe");
    let version = version_from_release(home)
        .or_else(|| version_from_binary(&probe))
        .or_else(|| version_from_binary(&binary))?;

    Some(JavaInfo {
        path: binary.display().to_string(),
        major: version_major(&version),
        version,
        vendor: vendor.to_string(),
        bundled,
    })
}

fn scan_root(root: &Path, vendor: &str, found: &mut Vec<JavaInfo>, seen: &mut HashSet<String>) {
    let bundled = vendor == "Mojang runtime";

    // Kok klasorun kendisi bir Java kurulumu olabilir (Mojang runtime).
    if let Some(info) = java_from_home(root, vendor, bundled) {
        if seen.insert(info.path.to_ascii_lowercase()) {
            found.push(info);
        }
    }

    let Ok(entries) = std::fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        // Bazi kurulumlar dogrudan bin/ icerir, bazilari alt klasor tutar.
        let mut homes = vec![path.clone()];
        if let Ok(children) = std::fs::read_dir(&path) {
            for child in children.flatten() {
                if child.path().is_dir() {
                    homes.push(child.path());
                }
            }
        }

        for home in homes {
            if let Some(info) = java_from_home(&home, vendor, bundled) {
                if seen.insert(info.path.to_ascii_lowercase()) {
                    found.push(info);
                }
            }
        }
    }
}

/// Bilgisayarda bulunan Java calisma zamanlarini listeler.
pub fn detect(bundled_roots: &[PathBuf]) -> Vec<JavaInfo> {
    let mut found = Vec::new();
    let mut seen = HashSet::new();

    let mut roots: Vec<(PathBuf, &str)> = Vec::new();
    for base in ["ProgramFiles", "ProgramFiles(x86)", "ProgramW6432"] {
        if let Ok(dir) = std::env::var(base) {
            let root = PathBuf::from(dir);
            for name in [
                "Java",
                "Eclipse Adoptium",
                "Eclipse Foundation",
                "Microsoft",
                "Zulu",
                "Amazon Corretto",
                "BellSoft",
                "GraalVM",
                "Semeru",
            ] {
                roots.push((root.join(name), name));
            }
        }
    }
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        roots.push((PathBuf::from(&local).join("Programs").join("Eclipse Adoptium"), "Adoptium"));
        roots.push((PathBuf::from(&local).join("Programs").join("Microsoft").join("jdk"), "Microsoft"));
    }
    if let Ok(home) = std::env::var("JAVA_HOME") {
        if let Some(info) = java_from_home(Path::new(&home), "JAVA_HOME", false) {
            if seen.insert(info.path.to_ascii_lowercase()) {
                found.push(info);
            }
        }
    }

    for (root, vendor) in roots {
        scan_root(&root, vendor, &mut found, &mut seen);
    }

    // Launcher'in indirdigi Mojang runtime'lari.
    for root in bundled_roots {
        scan_root(root, "Mojang runtime", &mut found, &mut seen);
    }

    // PATH uzerindeki java.
    if let Ok(path) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path) {
            let java = dir.join("java.exe");
            if java.is_file() {
                if let Some(version) = version_from_binary(&java) {
                    let info = JavaInfo {
                        path: java.display().to_string(),
                        major: version_major(&version),
                        version,
                        vendor: "PATH".to_string(),
                        bundled: false,
                    };
                    if seen.insert(info.path.to_ascii_lowercase()) {
                        found.push(info);
                    }
                }
                break;
            }
        }
    }

    found.sort_by(|a, b| b.major.cmp(&a.major).then(a.path.cmp(&b.path)));
    found
}

/// Mojang surum manifestinden gerekli Java ana surumunu okur.
pub async fn required_major(
    client: &reqwest::Client,
    minecraft_version: &str,
) -> Result<u32, AppError> {
    if let Ok(cache) = REQUIRED_CACHE.lock() {
        if let Some(map) = cache.as_ref() {
            if let Some(major) = map.get(minecraft_version) {
                return Ok(*major);
            }
        }
    }

    #[derive(serde::Deserialize)]
    struct VersionRef {
        id: String,
        url: String,
    }
    #[derive(serde::Deserialize)]
    struct Manifest {
        versions: Vec<VersionRef>,
    }
    #[derive(serde::Deserialize)]
    struct JavaVersion {
        #[serde(rename = "majorVersion", default)]
        major_version: Option<u32>,
    }
    #[derive(serde::Deserialize)]
    struct VersionJson {
        #[serde(rename = "javaVersion", default)]
        java_version: Option<JavaVersion>,
    }

    let manifest: Manifest = client
        .get("https://piston-meta.mojang.com/mc/game/version_manifest_v2.json")
        .send()
        .await
        .map_err(|err| AppError::Other(format!("Surum manifesti alinamadi: {err}")))?
        .error_for_status()
        .map_err(|err| AppError::Other(format!("Surum manifesti alinamadi: {err}")))?
        .json()
        .await
        .map_err(|err| AppError::Other(format!("Surum manifesti okunamadi: {err}")))?;

    let entry = manifest
        .versions
        .into_iter()
        .find(|version| version.id == minecraft_version)
        .ok_or_else(|| AppError::Other("Surum manifestte bulunamadi".to_string()))?;

    let json: VersionJson = client
        .get(&entry.url)
        .send()
        .await
        .map_err(|err| AppError::Other(format!("Surum bilgisi alinamadi: {err}")))?
        .json()
        .await
        .map_err(|err| AppError::Other(format!("Surum bilgisi okunamadi: {err}")))?;

    let major = json.java_version.and_then(|value| value.major_version).unwrap_or(8);

    if let Ok(mut cache) = REQUIRED_CACHE.lock() {
        let map = cache.get_or_insert_with(HashMap::new);
        map.insert(minecraft_version.to_string(), major);
    }

    Ok(major)
}

/// Verilen listeye gore en uygun Java'yi secer.
pub fn choose(list: &[JavaInfo], required: u32, preferred: Option<&str>) -> Option<JavaInfo> {
    if let Some(path) = preferred.filter(|value| !value.trim().is_empty()) {
        if let Some(found) = list
            .iter()
            .find(|info| info.path.eq_ignore_ascii_case(path))
        {
            return Some(found.clone());
        }
        if let Some(version) = version_from_binary(Path::new(path)) {
            return Some(JavaInfo {
                path: path.to_string(),
                major: version_major(&version),
                version,
                vendor: "Ozel".to_string(),
                bundled: false,
            });
        }
    }

    // Tam eslesme, sonra gerekli surumden buyuk en kucuk, sonra en buyuk.
    if let Some(exact) = list.iter().find(|info| info.major == required) {
        return Some(exact.clone());
    }
    // Uygun surum yoksa None: cagiran taraf Mojang runtime'ini indirir.
    list.iter()
        .filter(|info| info.major > required)
        .min_by_key(|info| info.major)
        .cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_version_majors() {
        assert_eq!(version_major("1.8.0_402"), 8);
        assert_eq!(version_major("17.0.10"), 17);
        assert_eq!(version_major("21.0.4+7-LTS"), 21);
    }

    #[test]
    fn prefers_exact_major() {
        let list = vec![
            JavaInfo {
                path: "b".into(),
                version: "21".into(),
                major: 21,
                vendor: "x".into(),
                bundled: false,
            },
            JavaInfo {
                path: "a".into(),
                version: "17".into(),
                major: 17,
                vendor: "y".into(),
                bundled: false,
            },
        ];
        assert_eq!(choose(&list, 17, None).unwrap().path, "a");
        assert_eq!(choose(&list, 18, None).unwrap().path, "b");
    }
}
