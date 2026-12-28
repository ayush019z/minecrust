use crate::backend::models::LauncherPaths;
use crate::backend::mojang::http_client;
use serde::{Deserialize, Serialize};
use std::path::Path;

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
