use crate::backend::models::{DownloadProgress, Instance, LauncherPaths, Loader};
use crate::backend::mojang::http_client;
use crate::backend::storage::{load_instances, save_instances};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use tokio::sync::mpsc::UnboundedSender;

const MODRINTH_API: &str = "https://api.modrinth.com/v2";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModProject {
    pub project_id: String,
    pub slug: String,
    pub title: String,
    pub description: String,
    pub author: String,
    pub downloads: u64,
    pub icon_url: Option<String>,
    pub project_type: String,
}

#[derive(Debug, Deserialize)]
struct SearchResponse {
    hits: Vec<ModProject>,
}

#[derive(Debug, Deserialize)]
struct ModVersion {
    id: String,
    files: Vec<ModFile>,
}

#[derive(Debug, Deserialize)]
struct ModFile {
    url: String,
    filename: String,
    primary: bool,
}

pub async fn search_modrinth(
    query: &str,
    game_version: &str,
    loader: &str,
    project_type: &str,
) -> Result<Vec<ModProject>, String> {
    let client = http_client()?;

    let mut facets: Vec<Vec<String>> = vec![vec![format!("project_type:{project_type}")]];
    if !game_version.trim().is_empty() {
        facets.push(vec![format!("versions:{}", game_version.trim())]);
    }
    if project_type == "mod" {
        let loader_key = loader.to_lowercase();
        if matches!(loader_key.as_str(), "fabric" | "neoforge" | "forge") {
            facets.push(vec![format!("categories:{loader_key}")]);
        }
    }
    // For modpacks, don't restrict by current instance's version/loader so users can find any pack
    if project_type == "modpack" {
        facets.retain(|f| !f.iter().any(|s| s.starts_with("versions:")));
    }

    let facets_json = serde_json::to_string(&facets).map_err(|e| e.to_string())?;
    let resp = client
        .get(format!("{MODRINTH_API}/search"))
        .query(&[
            ("query", query),
            ("facets", &facets_json),
            ("limit", "20"),
            ("index", "relevance"),
        ])
        .send()
        .await
        .map_err(|e| format!("Modrinth search failed: {e}"))?
        .error_for_status()
        .map_err(|e| format!("Modrinth API error: {e}"))?;

    let data: SearchResponse = resp
        .json()
        .await
        .map_err(|e| format!("Invalid Modrinth response: {e}"))?;
    Ok(data.hits)
}

pub async fn install_modrinth_project(
    paths: &LauncherPaths,
    instance_id: &str,
    project_id: &str,
    game_version: &str,
    loader: &str,
    project_type: &str,
) -> Result<String, String> {
    let client = http_client()?;

    let loaders_param = if project_type == "mod" {
        let l = loader.to_lowercase();
        if matches!(l.as_str(), "fabric" | "neoforge" | "forge") {
            Some(format!("[\"{l}\"]"))
        } else {
            None
        }
    } else {
        None
    };

    let versions_param = format!("[\"{}\"]", game_version.trim());
    let mut req = client
        .get(format!("{MODRINTH_API}/project/{project_id}/version"))
        .query(&[("game_versions", versions_param.as_str())]);
    if let Some(lp) = &loaders_param {
        req = req.query(&[("loaders", lp.as_str())]);
    }

    let versions: Vec<ModVersion> = req
        .send()
        .await
        .map_err(|e| format!("Failed to fetch mod versions: {e}"))?
        .error_for_status()
        .map_err(|e| format!("Modrinth version error: {e}"))?
        .json()
        .await
        .map_err(|e| format!("Invalid version JSON: {e}"))?;

    let version = versions
        .into_iter()
        .next()
        .ok_or_else(|| format!("No compatible release found for {game_version} ({loader})"))?;
    let _ = version.id;

    let file = version
        .files
        .iter()
        .find(|f| f.primary)
        .or_else(|| version.files.first())
        .ok_or_else(|| "Version contains no downloadable files".to_string())?;

    let subfolder = match project_type {
        "shader" => "shaderpacks",
        "resourcepack" => "resourcepacks",
        _ => "mods",
    };
    let target_dir = paths.instance_dir(instance_id).join(subfolder);
    tokio::fs::create_dir_all(&target_dir)
        .await
        .map_err(|e| e.to_string())?;

    let bytes = client
        .get(&file.url)
        .send()
        .await
        .map_err(|e| format!("Download failed: {e}"))?
        .error_for_status()
        .map_err(|e| format!("Download HTTP error: {e}"))?
        .bytes()
        .await
        .map_err(|e| e.to_string())?;

    let target = target_dir.join(&file.filename);
    tokio::fs::write(&target, &bytes)
        .await
        .map_err(|e| e.to_string())?;

    Ok(file.filename.clone())
}

pub fn list_installed_files(paths: &LauncherPaths, instance_id: &str, subfolder: &str) -> Vec<String> {
    let dir = paths.instance_dir(instance_id).join(subfolder);
    let mut out = Vec::new();
    if let Ok(entries) = std::fs::read_dir(&dir) {
        for entry in entries.flatten() {
            if entry.path().is_file() {
                out.push(entry.file_name().to_string_lossy().to_string());
            }
        }
    }
    out.sort();
    out
}

pub fn remove_installed_file(
    paths: &LauncherPaths,
    instance_id: &str,
    subfolder: &str,
    filename: &str,
) -> Result<(), String> {
    let safe = Path::new(filename)
        .file_name()
        .ok_or_else(|| "Invalid filename".to_string())?;
    let target = paths.instance_dir(instance_id).join(subfolder).join(safe);
    if target.is_file() {
        std::fs::remove_file(target).map_err(|e| e.to_string())?;
    }
    Ok(())
}

// --- Modrinth Modpack (.mrpack) Installer ---

#[derive(Debug, Deserialize)]
struct MrpackIndex {
    name: String,
    #[serde(default)]
    summary: Option<String>,
    files: Vec<MrpackFile>,
    dependencies: HashMap<String, String>,
}

#[derive(Debug, Deserialize)]
struct MrpackFile {
    path: String,
    downloads: Vec<String>,
    #[serde(default)]
    env: Option<MrpackEnv>,
}

#[derive(Debug, Deserialize)]
struct MrpackEnv {
    client: Option<String>,
}

pub async fn install_modpack_from_modrinth(
    paths: &LauncherPaths,
    project_id: &str,
    fallback_title: &str,
    progress_tx: Option<UnboundedSender<DownloadProgress>>,
) -> Result<(Instance, Vec<Instance>), String> {
    let send = |stage: &str, done: usize, total: usize, file: &str| {
        if let Some(tx) = &progress_tx {
            let _ = tx.send(DownloadProgress {
                stage: stage.to_string(),
                done,
                total,
                current_file: file.to_string(),
            });
        }
    };

    let client = http_client()?;
    send("Fetching modpack versions", 0, 1, fallback_title);

    let versions: Vec<ModVersion> = client
        .get(format!("{MODRINTH_API}/project/{project_id}/version"))
        .send()
        .await
        .map_err(|e| format!("Failed to fetch modpack versions: {e}"))?
        .error_for_status()
        .map_err(|e| format!("Modrinth version error: {e}"))?
        .json()
        .await
        .map_err(|e| format!("Invalid modpack version JSON: {e}"))?;

    let version = versions
        .into_iter()
        .next()
        .ok_or_else(|| "No downloadable release found for this modpack.".to_string())?;

    let file = version
        .files
        .iter()
        .find(|f| f.primary || f.filename.ends_with(".mrpack"))
        .or_else(|| version.files.first())
        .ok_or_else(|| "Modpack version contains no .mrpack file.".to_string())?;

    send("Downloading modpack", 0, 1, &file.filename);
    let bytes = client
        .get(&file.url)
        .send()
        .await
        .map_err(|e| format!("Failed downloading .mrpack: {e}"))?
        .error_for_status()
        .map_err(|e| format!("HTTP error downloading .mrpack: {e}"))?
        .bytes()
        .await
        .map_err(|e| e.to_string())?
        .to_vec();

    install_mrpack_bytes(paths, bytes, fallback_title, progress_tx).await
}

pub async fn install_local_mrpack(
    paths: &LauncherPaths,
    file_path: &Path,
    progress_tx: Option<UnboundedSender<DownloadProgress>>,
) -> Result<(Instance, Vec<Instance>), String> {
    let fallback_title = file_path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "Imported Modpack".to_string());
    let bytes = tokio::fs::read(file_path)
        .await
        .map_err(|e| format!("Failed reading .mrpack file: {e}"))?;
    install_mrpack_bytes(paths, bytes, &fallback_title, progress_tx).await
}

async fn install_mrpack_bytes(
    paths: &LauncherPaths,
    mrpack_bytes: Vec<u8>,
    fallback_title: &str,
    progress_tx: Option<UnboundedSender<DownloadProgress>>,
) -> Result<(Instance, Vec<Instance>), String> {
    let send = |stage: &str, done: usize, total: usize, file: &str| {
        if let Some(tx) = &progress_tx {
            let _ = tx.send(DownloadProgress {
                stage: stage.to_string(),
                done,
                total,
                current_file: file.to_string(),
            });
        }
    };
    let client = http_client()?;

    // Parse modrinth.index.json inside the .mrpack zip
    let index: MrpackIndex = {
        let cursor = std::io::Cursor::new(&mrpack_bytes);
        let mut archive = zip::ZipArchive::new(cursor)
            .map_err(|e| format!("Invalid .mrpack archive: {e}"))?;
        let mut entry = archive
            .by_name("modrinth.index.json")
            .map_err(|e| format!("Missing modrinth.index.json: {e}"))?;
        let mut raw = String::new();
        std::io::Read::read_to_string(&mut entry, &mut raw).map_err(|e| e.to_string())?;
        serde_json::from_str(&raw).map_err(|e| format!("Invalid modrinth.index.json: {e}"))?
    };

    let mc_version = index
        .dependencies
        .get("minecraft")
        .cloned()
        .ok_or_else(|| "Modpack does not specify a Minecraft version.".to_string())?;

    let loader = if index.dependencies.contains_key("fabric-loader") {
        Loader::Fabric
    } else if index.dependencies.contains_key("neoforge") {
        Loader::NeoForge
    } else if index.dependencies.contains_key("forge") {
        Loader::Forge
    } else {
        Loader::Vanilla
    };

    let pack_name = if index.name.trim().is_empty() {
        fallback_title.to_string()
    } else {
        index.name.clone()
    };

    let mut inst = Instance::new(pack_name.clone(), mc_version, loader, 6144);
    inst.notes = index
        .summary
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "Installed from Modrinth".to_string());

    let inst_dir = paths.instance_dir(&inst.id);
    tokio::fs::create_dir_all(&inst_dir)
        .await
        .map_err(|e| e.to_string())?;

    // Download all client-compatible modpack files concurrently
    let client_files: Vec<MrpackFile> = index
        .files
        .into_iter()
        .filter(|f| {
            let unsupported = f
                .env
                .as_ref()
                .and_then(|e| e.client.as_deref())
                .is_some_and(|c| c == "unsupported");
            !unsupported && !f.downloads.is_empty()
        })
        .collect();

    let total = client_files.len();
    let sem = Arc::new(tokio::sync::Semaphore::new(10));
    let done = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let mut handles = Vec::with_capacity(total);

    for f in client_files {
        let client = client.clone();
        let sem = sem.clone();
        let done = done.clone();
        let tx = progress_tx.clone();
        let pack_label = pack_name.clone();
        let rel = f.path.replace('\\', "/");
        let target = inst_dir.join(&rel);
        let url = f.downloads[0].clone();
        handles.push(tokio::spawn(async move {
            let _permit = sem.acquire_owned().await.map_err(|e| e.to_string())?;
            if let Some(parent) = target.parent() {
                tokio::fs::create_dir_all(parent)
                    .await
                    .map_err(|e| e.to_string())?;
            }
            let bytes = client
                .get(&url)
                .send()
                .await
                .map_err(|e| format!("Failed downloading {rel}: {e}"))?
                .error_for_status()
                .map_err(|e| format!("HTTP error downloading {rel}: {e}"))?
                .bytes()
                .await
                .map_err(|e| e.to_string())?;
            tokio::fs::write(&target, &bytes)
                .await
                .map_err(|e| e.to_string())?;
            let n = done.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
            if let Some(tx) = &tx {
                let _ = tx.send(DownloadProgress {
                    stage: format!("Installing {pack_label}"),
                    done: n,
                    total,
                    current_file: rel,
                });
            }
            Ok::<(), String>(())
        }));
    }

    for h in handles {
        h.await.map_err(|e| e.to_string())??;
    }

    // Extract overrides/ and client-overrides/
    send("Extracting overrides", total, total.max(1), &pack_name);
    let inst_dir_clone = inst_dir.clone();
    tokio::task::spawn_blocking(move || -> Result<(), String> {
        let cursor = std::io::Cursor::new(mrpack_bytes);
        let mut archive = zip::ZipArchive::new(cursor).map_err(|e| e.to_string())?;
        for i in 0..archive.len() {
            let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
            let name = entry.name().replace('\\', "/");
            let rel = if let Some(r) = name.strip_prefix("overrides/") {
                r
            } else if let Some(r) = name.strip_prefix("client-overrides/") {
                r
            } else {
                continue;
            };
            if rel.is_empty() {
                continue;
            }
            let out = inst_dir_clone.join(rel);
            if entry.is_dir() {
                std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
            } else {
                if let Some(parent) = out.parent() {
                    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                }
                let mut f = std::fs::File::create(&out).map_err(|e| e.to_string())?;
                std::io::copy(&mut entry, &mut f).map_err(|e| e.to_string())?;
            }
        }
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())??;

    // Save new instance to instances.json
    let mut list = load_instances(paths);
    list.insert(0, inst.clone());
    save_instances(paths, &list)?;

    Ok((inst, list))
}
