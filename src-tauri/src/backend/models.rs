use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppTab {
    Instances,
    Versions,
    Java,
    Account,
    Console,
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Loader {
    Vanilla,
    Fabric,
    NeoForge,
    Forge,
}

impl Loader {
    pub fn label(self) -> &'static str {
        match self {
            Loader::Vanilla => "Vanilla",
            Loader::Fabric => "Fabric",
            Loader::NeoForge => "NeoForge",
            Loader::Forge => "Forge",
        }
    }

    pub const ALL: [Loader; 4] = [
        Loader::Vanilla,
        Loader::Fabric,
        Loader::NeoForge,
        Loader::Forge,
    ];
}

impl std::fmt::Display for Loader {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.label())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Instance {
    pub id: String,
    pub name: String,
    pub version_id: String,
    pub loader: Loader,
    pub ram_mb: u32,
    pub java_path: Option<String>,
    pub jvm_args: String,
    pub last_played: Option<String>,
    pub total_minutes: u64,
    pub notes: String,
}

impl Instance {
    pub fn new(name: String, version_id: String, loader: Loader, ram_mb: u32) -> Self {
        Self {
            id: uuid::Uuid::new_v4().to_string(),
            name,
            version_id,
            loader,
            ram_mb,
            java_path: None,
            jvm_args: "-XX:+UseG1GC -XX:+UnlockExperimentalVMOptions -XX:G1NewSizePercent=20 -XX:G1ReservePercent=20 -XX:MaxGCPauseMillis=50 -XX:G1HeapRegionSize=32M".to_string(),
            last_played: None,
            total_minutes: 0,
            notes: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Settings {
    pub username: String,
    pub default_ram_mb: u32,
    pub show_snapshots: bool,
    pub close_on_launch: bool,
    pub selected_java: Option<String>,
    #[serde(default)]
    pub azure_client_id: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            username: "Steve".to_string(),
            default_ram_mb: 4096,
            show_snapshots: false,
            close_on_launch: false,
            selected_java: None,
            azure_client_id: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct JavaRuntime {
    pub path: PathBuf,
    pub version: String,
    pub major: u32,
    pub vendor: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VersionSummary {
    pub id: String,
    #[serde(rename = "type")]
    pub version_type: String,
    pub url: String,
    #[serde(rename = "releaseTime")]
    pub release_time: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct DownloadProgress {
    pub stage: String,
    pub done: usize,
    pub total: usize,
    pub current_file: String,
}

#[derive(Debug, Clone)]
pub struct LauncherPaths {
    pub root: PathBuf,
    pub instances_dir: PathBuf,
    pub versions_dir: PathBuf,
    pub libraries_dir: PathBuf,
    pub assets_dir: PathBuf,
    pub instances_file: PathBuf,
    pub settings_file: PathBuf,
    pub auth_file: PathBuf,
}

impl LauncherPaths {
    pub fn resolve() -> Self {
        let root = dirs::data_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("minecrust");
        Self {
            instances_dir: root.join("instances"),
            versions_dir: root.join("versions"),
            libraries_dir: root.join("libraries"),
            assets_dir: root.join("assets"),
            instances_file: root.join("instances.json"),
            settings_file: root.join("settings.json"),
            auth_file: root.join("auth.json"),
            root,
        }
    }

    pub fn ensure_dirs(&self) -> std::io::Result<()> {
        for dir in [
            &self.root,
            &self.instances_dir,
            &self.versions_dir,
            &self.libraries_dir,
            &self.assets_dir,
            &self.assets_dir.join("indexes"),
            &self.assets_dir.join("objects"),
        ] {
            std::fs::create_dir_all(dir)?;
        }
        Ok(())
    }

    pub fn instance_dir(&self, id: &str) -> PathBuf {
        self.instances_dir.join(id)
    }
}
