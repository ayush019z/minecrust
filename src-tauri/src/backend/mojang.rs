use crate::backend::models::{DownloadProgress, LauncherPaths, VersionSummary};
use serde::Deserialize;
use serde_json::Value;
use sha1::{Digest, Sha1};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use tokio::sync::mpsc::UnboundedSender;

pub const MANIFEST_URL: &str = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";

#[derive(Debug, Deserialize)]
struct VersionManifest {
    versions: Vec<VersionSummary>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct VersionDetails {
    pub id: String,
    #[serde(rename = "mainClass")]
    pub main_class: String,
    #[serde(rename = "assetIndex")]
    pub asset_index: AssetIndexRef,
    pub downloads: VersionDownloads,
    pub libraries: Vec<Library>,
    #[serde(rename = "minecraftArguments")]
    pub minecraft_arguments: Option<String>,
    pub arguments: Option<Arguments>,
    #[allow(dead_code)]
    #[serde(rename = "javaVersion")]
    pub java_version: Option<JavaVersionReq>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct JavaVersionReq {
    #[allow(dead_code)]
    #[serde(rename = "majorVersion")]
    pub major_version: u32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AssetIndexRef {
    pub id: String,
    pub sha1: String,
    pub url: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct VersionDownloads {
    pub client: DownloadArtifact,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DownloadArtifact {
    pub path: Option<String>,
    pub sha1: String,
    pub url: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Library {
    pub name: String,
    pub downloads: Option<LibraryDownloads>,
    pub rules: Option<Vec<Rule>>,
    pub natives: Option<HashMap<String, String>>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct LibraryDownloads {
    pub artifact: Option<DownloadArtifact>,
    pub classifiers: Option<HashMap<String, DownloadArtifact>>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Rule {
    pub action: String,
    pub os: Option<OsRule>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct OsRule {
    pub name: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Arguments {
    pub game: Option<Vec<Value>>,
    pub jvm: Option<Vec<Value>>,
}

#[derive(Debug, Deserialize)]
struct AssetIndexFile {
    objects: HashMap<String, AssetObject>,
}

#[derive(Debug, Deserialize)]
struct AssetObject {
    hash: String,
}

pub async fn fetch_version_manifest() -> Result<Vec<VersionSummary>, String> {
    let client = http_client()?;
    let manifest: VersionManifest = client
        .get(MANIFEST_URL)
        .send()
        .await
        .map_err(|e| format!("Failed to fetch Mojang manifest: {e}"))?
        .error_for_status()
        .map_err(|e| format!("Mojang manifest returned error: {e}"))?
        .json()
        .await
        .map_err(|e| format!("Invalid manifest JSON: {e}"))?;
    Ok(manifest.versions)
}

pub fn cached_versions(paths: &LauncherPaths) -> Vec<String> {
    let mut out = Vec::new();
    if let Ok(entries) = std::fs::read_dir(&paths.versions_dir) {
        for entry in entries.flatten() {
            let id = entry.file_name().to_string_lossy().to_string();
            let json_path = entry.path().join(format!("{id}.json"));
            let jar_path = entry.path().join(format!("{id}.jar"));
            if json_path.is_file() && jar_path.is_file() {
                out.push(id);
            }
        }
    }
    out.sort();
    out.reverse();
    out
}

pub fn rule_allows_windows(rules: Option<&[Rule]>) -> bool {
    let Some(rules) = rules else {
        return true;
    };
    let mut allowed = false;
    for rule in rules {
        let matches = match &rule.os {
            None => true,
            Some(os) => match os.name.as_deref() {
                None => true,
                Some("windows") => true,
                Some(_) => false,
            },
        };
        if matches {
            allowed = rule.action == "allow";
        }
    }
    allowed
}

pub fn http_client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .user_agent("Minecrust/0.1.0 (Rust Minecraft Launcher)")
        .build()
        .map_err(|e| format!("Failed to build HTTP client: {e}"))
}

pub async fn ensure_version_installed(
    paths: &LauncherPaths,
    version_id: &str,
    manifest_url: Option<&str>,
    progress_tx: Option<UnboundedSender<DownloadProgress>>,
) -> Result<(VersionDetails, Vec<PathBuf>, PathBuf), String> {
    paths.ensure_dirs().map_err(|e| e.to_string())?;
    let client = http_client()?;

    let version_dir = paths.versions_dir.join(version_id);
    let natives_dir = version_dir.join("natives");
    tokio::fs::create_dir_all(&version_dir)
        .await
        .map_err(|e| e.to_string())?;
    tokio::fs::create_dir_all(&natives_dir)
        .await
        .map_err(|e| e.to_string())?;

    let json_path = version_dir.join(format!("{version_id}.json"));
    let details: VersionDetails = if json_path.is_file() {
        let data = tokio::fs::read_to_string(&json_path)
            .await
            .map_err(|e| e.to_string())?;
        serde_json::from_str(&data).map_err(|e| format!("Corrupt version JSON: {e}"))?
    } else {
        send_progress(&progress_tx, "Fetching version metadata", 0, 1, version_id);
        let url = match manifest_url {
            Some(u) => u.to_string(),
            None => {
                let all = fetch_version_manifest().await?;
                all.into_iter()
                    .find(|v| v.id == version_id)
                    .map(|v| v.url)
                    .ok_or_else(|| format!("Version '{version_id}' not found in Mojang manifest"))?
            }
        };
        let raw = client
            .get(&url)
            .send()
            .await
            .map_err(|e| format!("Failed to download version metadata: {e}"))?
            .error_for_status()
            .map_err(|e| e.to_string())?
            .text()
            .await
            .map_err(|e| e.to_string())?;
        tokio::fs::write(&json_path, &raw)
            .await
            .map_err(|e| e.to_string())?;
        serde_json::from_str(&raw).map_err(|e| format!("Invalid version JSON: {e}"))?
    };

    // 1. Client JAR
    let jar_path = version_dir.join(format!("{version_id}.jar"));
    send_progress(&progress_tx, "Verifying client JAR", 0, 1, &format!("{version_id}.jar"));
    ensure_file_sha1(
        &client,
        &details.downloads.client.url,
        &jar_path,
        &details.downloads.client.sha1,
    )
    .await?;

    // 2. Libraries + natives
    let mut classpath: Vec<PathBuf> = Vec::new();
    let mut lib_tasks: Vec<(String, PathBuf, String, bool)> = Vec::new();

    for lib in &details.libraries {
        if !rule_allows_windows(lib.rules.as_deref()) {
            continue;
        }
        let Some(downloads) = &lib.downloads else {
            continue;
        };
        if let Some(artifact) = &downloads.artifact {
            let rel = artifact
                .path
                .clone()
                .unwrap_or_else(|| maven_path(&lib.name));
            let target = paths.libraries_dir.join(rel);
            classpath.push(target.clone());
            lib_tasks.push((artifact.url.clone(), target, artifact.sha1.clone(), false));
        }
        if let (Some(natives), Some(classifiers)) = (&lib.natives, &downloads.classifiers)
            && let Some(classifier_key) = natives.get("windows")
        {
            let key = classifier_key.replace("${arch}", "64");
            if let Some(native_art) = classifiers.get(&key) {
                let rel = native_art
                    .path
                    .clone()
                    .unwrap_or_else(|| format!("natives/{key}-{}.jar", lib.name.replace(':', "_")));
                let target = paths.libraries_dir.join(rel);
                lib_tasks.push((native_art.url.clone(), target, native_art.sha1.clone(), true));
            }
        }
    }

    let total_libs = lib_tasks.len();
    for (idx, (url, target, sha, is_native)) in lib_tasks.into_iter().enumerate() {
        let label = target
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        send_progress(&progress_tx, "Downloading libraries", idx + 1, total_libs, &label);
        ensure_file_sha1(&client, &url, &target, &sha).await?;
        if is_native {
            extract_native_jar(&target, &natives_dir)?;
        }
    }

    // 3. Asset index & objects
    let index_path = paths
        .assets_dir
        .join("indexes")
        .join(format!("{}.json", details.asset_index.id));
    send_progress(
        &progress_tx,
        "Fetching asset index",
        0,
        1,
        &format!("{}.json", details.asset_index.id),
    );
    ensure_file_sha1(
        &client,
        &details.asset_index.url,
        &index_path,
        &details.asset_index.sha1,
    )
    .await?;

    let index_text = tokio::fs::read_to_string(&index_path)
        .await
        .map_err(|e| e.to_string())?;
    let index_file: AssetIndexFile =
        serde_json::from_str(&index_text).map_err(|e| format!("Invalid asset index: {e}"))?;

    let missing: Vec<(String, PathBuf, String)> = index_file
        .objects
        .into_iter()
        .filter_map(|(name, obj)| {
            let prefix = &obj.hash[..2];
            let target = paths.assets_dir.join("objects").join(prefix).join(&obj.hash);
            if target.is_file() {
                None
            } else {
                let url = format!(
                    "https://resources.download.minecraft.net/{prefix}/{}",
                    obj.hash
                );
                Some((name, target, url))
            }
        })
        .collect();

    let total_assets = missing.len();
    if total_assets > 0 {
        let sem = std::sync::Arc::new(tokio::sync::Semaphore::new(12));
        let done = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let mut handles = Vec::with_capacity(total_assets);

        for (name, target, url) in missing {
            let client = client.clone();
            let sem = sem.clone();
            let done = done.clone();
            let tx = progress_tx.clone();
            handles.push(tokio::spawn(async move {
                let _permit = sem.acquire_owned().await.map_err(|e| e.to_string())?;
                download_raw(&client, &url, &target).await?;
                let n = done.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
                if n == 1 || n == total_assets || n % 25 == 0 {
                    send_progress(&tx, "Downloading assets", n, total_assets, &name);
                }
                Ok::<(), String>(())
            }));
        }

        for h in handles {
            h.await.map_err(|e| e.to_string())??;
        }
    }

    classpath.push(jar_path);
    send_progress(&progress_tx, "Ready", 1, 1, version_id);
    Ok((details, classpath, natives_dir))
}

fn send_progress(
    tx: &Option<UnboundedSender<DownloadProgress>>,
    stage: &str,
    done: usize,
    total: usize,
    current_file: &str,
) {
    if let Some(tx) = tx {
        let _ = tx.send(DownloadProgress {
            stage: stage.to_string(),
            done,
            total,
            current_file: current_file.to_string(),
        });
    }
}

async fn ensure_file_sha1(
    client: &reqwest::Client,
    url: &str,
    target: &Path,
    expected_sha1: &str,
) -> Result<(), String> {
    if target.is_file()
        && let Ok(bytes) = tokio::fs::read(target).await
        && sha1_hex(&bytes).eq_ignore_ascii_case(expected_sha1)
    {
        return Ok(());
    }

    if let Some(parent) = target.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|e| e.to_string())?;
    }

    let bytes = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("Download failed ({url}): {e}"))?
        .error_for_status()
        .map_err(|e| format!("HTTP error ({url}): {e}"))?
        .bytes()
        .await
        .map_err(|e| e.to_string())?;

    let actual = sha1_hex(&bytes);
    if !actual.eq_ignore_ascii_case(expected_sha1) {
        return Err(format!(
            "SHA-1 mismatch for {}: expected {expected_sha1}, got {actual}",
            target.display()
        ));
    }

    tokio::fs::write(target, &bytes)
        .await
        .map_err(|e| e.to_string())
}

async fn download_raw(client: &reqwest::Client, url: &str, target: &Path) -> Result<(), String> {
    if let Some(parent) = target.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|e| e.to_string())?;
    }
    let bytes = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("Asset download failed ({url}): {e}"))?
        .error_for_status()
        .map_err(|e| format!("Asset HTTP error ({url}): {e}"))?
        .bytes()
        .await
        .map_err(|e| e.to_string())?;
    tokio::fs::write(target, &bytes)
        .await
        .map_err(|e| e.to_string())
}

fn sha1_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha1::new();
    hasher.update(bytes);
    hex::encode(hasher.finalize())
}

fn maven_path(coords: &str) -> String {
    let parts: Vec<&str> = coords.split(':').collect();
    if parts.len() < 3 {
        return coords.to_string();
    }
    let group = parts[0].replace('.', "/");
    let artifact = parts[1];
    let version = parts[2];
    if parts.len() >= 4 {
        format!("{group}/{artifact}/{version}/{artifact}-{version}-{}.jar", parts[3])
    } else {
        format!("{group}/{artifact}/{version}/{artifact}-{version}.jar")
    }
}

fn extract_native_jar(jar_path: &Path, natives_dir: &Path) -> Result<(), String> {
    let file = std::fs::File::open(jar_path).map_err(|e| e.to_string())?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
        let name = entry.name().to_string();
        if entry.is_dir() || name.starts_with("META-INF/") {
            continue;
        }
        let out_path = natives_dir.join(name);
        if let Some(parent) = out_path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut out_file = std::fs::File::create(&out_path).map_err(|e| e.to_string())?;
        std::io::copy(&mut entry, &mut out_file).map_err(|e| e.to_string())?;
    }
    Ok(())
}
