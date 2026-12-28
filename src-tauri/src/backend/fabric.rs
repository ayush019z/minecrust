use crate::backend::models::{DownloadProgress, LauncherPaths};
use crate::backend::mojang::http_client;
use serde::Deserialize;
use std::path::PathBuf;
use tokio::sync::mpsc::UnboundedSender;

const FABRIC_META: &str = "https://meta.fabricmc.net/v2";

#[derive(Debug, Deserialize)]
struct FabricLoaderEntry {
    loader: FabricLoaderVersion,
}

#[derive(Debug, Deserialize)]
struct FabricLoaderVersion {
    version: String,
    stable: bool,
}

#[derive(Debug, Deserialize)]
struct FabricProfile {
    #[serde(rename = "mainClass")]
    main_class: String,
    libraries: Vec<FabricLib>,
}

#[derive(Debug, Deserialize)]
struct FabricLib {
    name: String,
    url: String,
}

/// Installs the latest stable Fabric loader for `mc_version`, returning `(main_class, extra_classpath)`.
pub async fn ensure_fabric_installed(
    paths: &LauncherPaths,
    mc_version: &str,
    progress_tx: &Option<UnboundedSender<DownloadProgress>>,
) -> Result<(String, Vec<PathBuf>), String> {
    let client = http_client()?;

    send(progress_tx, "Fetching Fabric loader", 0, 1, mc_version);
    let loaders: Vec<FabricLoaderEntry> = client
        .get(format!("{FABRIC_META}/versions/loader/{mc_version}"))
        .send()
        .await
        .map_err(|e| format!("Fabric metadata request failed: {e}"))?
        .error_for_status()
        .map_err(|e| format!("Fabric not available for {mc_version}: {e}"))?
        .json()
        .await
        .map_err(|e| format!("Invalid Fabric loader JSON: {e}"))?;

    let chosen = loaders
        .iter()
        .find(|l| l.loader.stable)
        .or_else(|| loaders.first())
        .ok_or_else(|| format!("No Fabric loader builds found for Minecraft {mc_version}"))?;

    let loader_ver = &chosen.loader.version;
    let profile: FabricProfile = client
        .get(format!(
            "{FABRIC_META}/versions/loader/{mc_version}/{loader_ver}/profile/json"
        ))
        .send()
        .await
        .map_err(|e| format!("Fabric profile request failed: {e}"))?
        .error_for_status()
        .map_err(|e| format!("Fabric profile HTTP error: {e}"))?
        .json()
        .await
        .map_err(|e| format!("Invalid Fabric profile JSON: {e}"))?;

    let mut extra_cp = Vec::new();
    let total = profile.libraries.len();

    for (idx, lib) in profile.libraries.into_iter().enumerate() {
        let rel = maven_to_path(&lib.name);
        let target = paths.libraries_dir.join(&rel);
        let base = if lib.url.ends_with('/') {
            lib.url.clone()
        } else {
            format!("{}/", lib.url)
        };
        let url = format!("{base}{rel}");

        let label = target
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| lib.name.clone());
        send(progress_tx, "Downloading Fabric libraries", idx + 1, total, &label);

        if !target.is_file() {
            if let Some(parent) = target.parent() {
                tokio::fs::create_dir_all(parent)
                    .await
                    .map_err(|e| e.to_string())?;
            }
            let bytes = client
                .get(&url)
                .send()
                .await
                .map_err(|e| format!("Failed downloading {label}: {e}"))?
                .error_for_status()
                .map_err(|e| format!("HTTP error downloading {label}: {e}"))?
                .bytes()
                .await
                .map_err(|e| e.to_string())?;
            tokio::fs::write(&target, &bytes)
                .await
                .map_err(|e| e.to_string())?;
        }
        extra_cp.push(target);
    }

    Ok((profile.main_class, extra_cp))
}

fn maven_to_path(coords: &str) -> String {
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
