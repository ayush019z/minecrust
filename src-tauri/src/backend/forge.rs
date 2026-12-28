use crate::backend::models::{DownloadProgress, LauncherPaths};
use crate::backend::mojang::http_client;
use crate::backend::neoforge::{ensure_launcher_profiles_stub, read_generated_profile};
use serde::Deserialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use tokio::process::Command;
use tokio::sync::mpsc::UnboundedSender;

const FORGE_PROMOS_URL: &str =
    "https://files.minecraftforge.net/net/minecraftforge/forge/promotions_slim.json";
const FORGE_MAVEN: &str = "https://maven.minecraftforge.net";

#[derive(Debug, Deserialize)]
struct ForgePromotions {
    promos: HashMap<String, String>,
}

/// Ensures Minecraft Forge is installed for `mc_version`.
/// Returns `(main_class, extra_classpath_jars)`.
pub async fn ensure_forge_installed(
    paths: &LauncherPaths,
    mc_version: &str,
    java_exe: &Path,
    progress_tx: &Option<UnboundedSender<DownloadProgress>>,
) -> Result<(String, Vec<PathBuf>), String> {
    send(progress_tx, "Fetching Forge versions", 0, 1, mc_version);
    let client = http_client()?;
    let promos: ForgePromotions = client
        .get(FORGE_PROMOS_URL)
        .send()
        .await
        .map_err(|e| format!("Failed to fetch Forge promotions: {e}"))?
        .error_for_status()
        .map_err(|e| format!("Forge promotions error: {e}"))?
        .json()
        .await
        .map_err(|e| format!("Invalid Forge promotions JSON: {e}"))?;

    let rec_key = format!("{mc_version}-recommended");
    let latest_key = format!("{mc_version}-latest");
    let forge_ver = promos
        .promos
        .get(&rec_key)
        .or_else(|| promos.promos.get(&latest_key))
        .ok_or_else(|| format!("No Forge builds found for Minecraft {mc_version}"))?;

    let full_ver = format!("{mc_version}-{forge_ver}");
    let version_id = format!("{mc_version}-forge-{forge_ver}");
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

        let installer_name = format!("forge-{full_ver}-installer.jar");
        let installer_path = loaders_dir.join(&installer_name);
        let url = format!(
            "{FORGE_MAVEN}/net/minecraftforge/forge/{full_ver}/{installer_name}"
        );

        send(progress_tx, "Downloading Forge installer", 1, 3, &installer_name);
        let bytes = client
            .get(&url)
            .send()
            .await
            .map_err(|e| format!("Failed downloading Forge installer: {e}"))?
            .error_for_status()
            .map_err(|e| format!("Forge download error: {e}"))?
            .bytes()
            .await
            .map_err(|e| e.to_string())?;
        tokio::fs::write(&installer_path, &bytes)
            .await
            .map_err(|e| e.to_string())?;

        send(progress_tx, "Running Forge installer", 2, 3, &version_id);
        let output = Command::new(java_exe)
            .arg("-jar")
            .arg(&installer_path)
            .arg("--installClient")
            .arg(&paths.root)
            .output()
            .await
            .map_err(|e| format!("Failed to run Forge installer: {e}"))?;

        if !output.status.success() {
            let err = String::from_utf8_lossy(&output.stderr);
            return Err(format!("Forge installer failed: {err}"));
        }
    }

    send(progress_tx, "Forge ready", 3, 3, &version_id);
    read_generated_profile(paths, &profile_json)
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
