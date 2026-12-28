use crate::backend::models::{DownloadProgress, LauncherPaths};
use crate::backend::mojang::http_client;
use serde::Deserialize;
use std::path::{Path, PathBuf};
use tokio::process::Command;
use tokio::sync::mpsc::UnboundedSender;

const NEOFORGE_META_XML: &str =
    "https://maven.neoforged.net/releases/net/neoforged/neoforge/maven-metadata.xml";
const NEOFORGE_MAVEN: &str = "https://maven.neoforged.net/releases";

#[derive(Debug, Deserialize)]
pub struct GeneratedProfile {
    #[serde(rename = "mainClass")]
    pub main_class: String,
    pub libraries: Vec<GeneratedLib>,
}

#[derive(Debug, Deserialize)]
pub struct GeneratedLib {
    pub name: String,
    pub downloads: Option<GeneratedLibDownloads>,
}

#[derive(Debug, Deserialize)]
pub struct GeneratedLibDownloads {
    pub artifact: Option<GeneratedArtifact>,
}

#[derive(Debug, Deserialize)]
pub struct GeneratedArtifact {
    pub path: Option<String>,
}

/// Ensures NeoForge is installed for `mc_version` (e.g. "1.21.4" -> "21.4.x").
/// Returns `(main_class, extra_classpath_jars)`.
pub async fn ensure_neoforge_installed(
    paths: &LauncherPaths,
    mc_version: &str,
    java_exe: &Path,
    progress_tx: &Option<UnboundedSender<DownloadProgress>>,
) -> Result<(String, Vec<PathBuf>), String> {
    let prefix = neoforge_prefix(mc_version).ok_or_else(|| {
        format!("NeoForge version mapping not supported for Minecraft {mc_version} (requires 1.20.2+)")
    })?;

    send(progress_tx, "Fetching NeoForge versions", 0, 1, mc_version);
    let client = http_client()?;
    let xml = client
        .get(NEOFORGE_META_XML)
        .send()
        .await
        .map_err(|e| format!("Failed to fetch NeoForge metadata: {e}"))?
        .error_for_status()
        .map_err(|e| format!("NeoForge metadata error: {e}"))?
        .text()
        .await
        .map_err(|e| e.to_string())?;

    let versions = parse_xml_versions(&xml);
    let chosen = versions
        .into_iter()
        .rev()
        .find(|v| v.starts_with(&prefix) && !v.contains("beta"))
        .or_else(|| {
            parse_xml_versions(&xml)
                .into_iter()
                .rev()
                .find(|v| v.starts_with(&prefix))
        })
        .ok_or_else(|| format!("No NeoForge builds found for Minecraft {mc_version}"))?;

    let version_id = format!("neoforge-{chosen}");
    let profile_json = paths
        .versions_dir
        .join(&version_id)
        .join(format!("{version_id}.json"));

    if !profile_json.is_file() {
        ensure_launcher_profiles_stub(&paths.root)?;
        let loaders_dir = paths.root.join("loaders");
        tokio::fs::create_dir_all(&loaders_dir)
            .await
            .map_err(|e| e.to_string())?;

        let installer_name = format!("neoforge-{chosen}-installer.jar");
        let installer_path = loaders_dir.join(&installer_name);
        let url = format!("{NEOFORGE_MAVEN}/net/neoforged/neoforge/{chosen}/{installer_name}");

        send(progress_tx, "Downloading NeoForge installer", 1, 3, &installer_name);
        let bytes = client
            .get(&url)
            .send()
            .await
            .map_err(|e| format!("Failed downloading NeoForge installer: {e}"))?
            .error_for_status()
            .map_err(|e| format!("NeoForge download error: {e}"))?
            .bytes()
            .await
            .map_err(|e| e.to_string())?;
        tokio::fs::write(&installer_path, &bytes)
            .await
            .map_err(|e| e.to_string())?;

        send(progress_tx, "Running NeoForge installer", 2, 3, &version_id);
        let output = Command::new(java_exe)
            .arg("-jar")
            .arg(&installer_path)
            .arg("--installClient")
            .arg(&paths.root)
            .output()
            .await
            .map_err(|e| format!("Failed to run NeoForge installer: {e}"))?;

        if !output.status.success() {
            let err = String::from_utf8_lossy(&output.stderr);
            return Err(format!("NeoForge installer failed: {err}"));
        }
    }

    send(progress_tx, "NeoForge ready", 3, 3, &version_id);
    read_generated_profile(paths, &profile_json)
}

fn neoforge_prefix(mc_version: &str) -> Option<String> {
    let mut parts = mc_version.split('.');
    let major = parts.next()?;
    let minor = parts.next()?;
    let patch = parts.next().unwrap_or("0");
    if major != "1" {
        return None;
    }
    Some(format!("{minor}.{patch}."))
}

pub fn parse_xml_versions(xml: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = xml;
    while let Some(start) = rest.find("<version>") {
        let after = &rest[start + 9..];
        if let Some(end) = after.find("</version>") {
            out.push(after[..end].trim().to_string());
            rest = &after[end + 10..];
        } else {
            break;
        }
    }
    out
}

pub fn ensure_launcher_profiles_stub(root: &Path) -> Result<(), String> {
    let stub = root.join("launcher_profiles.json");
    if !stub.is_file() {
        std::fs::write(&stub, r#"{"profiles":{}}"#).map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn read_generated_profile(
    paths: &LauncherPaths,
    profile_json: &Path,
) -> Result<(String, Vec<PathBuf>), String> {
    let raw = std::fs::read_to_string(profile_json)
        .map_err(|e| format!("Missing generated loader profile {}: {e}", profile_json.display()))?;
    let profile: GeneratedProfile =
        serde_json::from_str(&raw).map_err(|e| format!("Invalid loader profile JSON: {e}"))?;

    let mut extra_cp = Vec::new();
    for lib in profile.libraries {
        let rel = lib
            .downloads
            .and_then(|d| d.artifact)
            .and_then(|a| a.path)
            .unwrap_or_else(|| maven_path(&lib.name));
        let path = paths.libraries_dir.join(rel);
        if path.is_file() {
            extra_cp.push(path);
        }
    }
    Ok((profile.main_class, extra_cp))
}

fn maven_path(coords: &str) -> String {
    let parts: Vec<&str> = coords.split(':').collect();
    if parts.len() < 3 {
        return coords.to_string();
    }
    let group = parts[0].replace('.', "/");
    let artifact = parts[1];
    let version = parts[2];
    format!("{group}/{artifact}/{version}/{artifact}-{version}.jar")
}

fn send(
    tx: &Option<UnboundedSender<DownloadProgress>>,
    stage: &str,
    done: usize,
    total: usize,
    file: &str,
) {
    if let Some(tx) = tx {
        let _ = tx.send(DownloadProgress {
            stage: stage.to_string(),
            done,
            total,
            current_file: file.to_string(),
        });
    }
}
