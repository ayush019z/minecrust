use crate::backend::auth::AuthAccount;
use crate::backend::fabric::ensure_fabric_installed;
use crate::backend::forge::ensure_forge_installed;
use crate::backend::models::{DownloadProgress, Instance, LauncherPaths, Loader, Settings};
use crate::backend::mojang::{VersionDetails, ensure_version_installed, rule_allows_windows};
use crate::backend::neoforge::ensure_neoforge_installed;
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;
use tokio::sync::mpsc::UnboundedSender;

#[derive(Debug, Clone)]
pub enum LaunchEvent {
    Progress(DownloadProgress),
    Log(String),
    Started(u32),
    Exited(Option<i32>),
    Failed(String),
}

pub fn offline_uuid(username: &str) -> String {
    let namespace = uuid::Uuid::NAMESPACE_DNS;
    let seed = format!("OfflinePlayer:{username}");
    uuid::Uuid::new_v3(&namespace, seed.as_bytes()).to_string()
}

pub async fn prepare_and_launch(
    paths: LauncherPaths,
    instance: Instance,
    settings: Settings,
    account: Option<AuthAccount>,
    java_exe: PathBuf,
    event_tx: UnboundedSender<LaunchEvent>,
) {
    let _ = event_tx.send(LaunchEvent::Log(format!(
        "[Minecrust] Preparing '{}' (Minecraft {} · {})",
        instance.name, instance.version_id, instance.loader
    )));

    let (prog_tx, mut prog_rx) = tokio::sync::mpsc::unbounded_channel();
    let fwd_tx = event_tx.clone();
    let forwarder = tokio::spawn(async move {
        while let Some(p) = prog_rx.recv().await {
            let _ = fwd_tx.send(LaunchEvent::Progress(p));
        }
    });

    let prepared = ensure_version_installed(
        &paths,
        &instance.version_id,
        None,
        Some(prog_tx),
    )
    .await;
    let _ = forwarder.await;

    let (mut details, mut classpath, natives_dir) = match prepared {
        Ok(v) => v,
        Err(err) => {
            let _ = event_tx.send(LaunchEvent::Failed(err));
            return;
        }
    };

    // Real Fabric auto-installer when instance loader is Fabric
    if instance.loader == Loader::Fabric {
        let _ = event_tx.send(LaunchEvent::Log(format!(
            "[Minecrust] Installing Fabric loader for Minecraft {}...",
            instance.version_id
        )));
        let (ftx, mut frx) = tokio::sync::mpsc::unbounded_channel();
        let fwd_tx = event_tx.clone();
        let fwd = tokio::spawn(async move {
            while let Some(p) = frx.recv().await {
                let _ = fwd_tx.send(LaunchEvent::Progress(p));
            }
        });
        let fabric_res = ensure_fabric_installed(&paths, &instance.version_id, &Some(ftx)).await;
        let _ = fwd.await;
        match fabric_res {
            Ok((fabric_main, extra_cp)) => {
                details.main_class = fabric_main;
                // Prepend Fabric libraries so they override vanilla classes cleanly
                let mut combined = extra_cp;
                combined.extend(classpath);
                classpath = combined;
                let _ = event_tx.send(LaunchEvent::Log(
                    "[Minecrust] Fabric loader ready.".to_string(),
                ));
            }
            Err(err) => {
                let _ = event_tx.send(LaunchEvent::Failed(err));
                return;
            }
        }
    } else if instance.loader == Loader::NeoForge {
        let _ = event_tx.send(LaunchEvent::Log(format!(
            "[Minecrust] Preparing NeoForge for Minecraft {}...",
            instance.version_id
        )));
        let (ntx, mut nrx) = tokio::sync::mpsc::unbounded_channel();
        let fwd_tx = event_tx.clone();
        let fwd = tokio::spawn(async move {
            while let Some(p) = nrx.recv().await {
                let _ = fwd_tx.send(LaunchEvent::Progress(p));
            }
        });
        let nf_res = ensure_neoforge_installed(&paths, &instance.version_id, &java_exe, &Some(ntx)).await;
        let _ = fwd.await;
        match nf_res {
            Ok((nf_main, extra_cp)) => {
                details.main_class = nf_main;
                let mut combined = extra_cp;
                combined.extend(classpath);
                classpath = combined;
                let _ = event_tx.send(LaunchEvent::Log(
                    "[Minecrust] NeoForge loader ready.".to_string(),
                ));
            }
            Err(err) => {
                let _ = event_tx.send(LaunchEvent::Failed(err));
                return;
            }
        }
    } else if instance.loader == Loader::Forge {
        let _ = event_tx.send(LaunchEvent::Log(format!(
            "[Minecrust] Preparing Forge for Minecraft {}...",
            instance.version_id
        )));
        let (ftx, mut frx) = tokio::sync::mpsc::unbounded_channel();
        let fwd_tx = event_tx.clone();
        let fwd = tokio::spawn(async move {
            while let Some(p) = frx.recv().await {
                let _ = fwd_tx.send(LaunchEvent::Progress(p));
            }
        });
        let fg_res = ensure_forge_installed(&paths, &instance.version_id, &java_exe, &Some(ftx)).await;
        let _ = fwd.await;
        match fg_res {
            Ok((fg_main, extra_cp)) => {
                details.main_class = fg_main;
                let mut combined = extra_cp;
                combined.extend(classpath);
                classpath = combined;
                let _ = event_tx.send(LaunchEvent::Log(
                    "[Minecrust] Forge loader ready.".to_string(),
                ));
            }
            Err(err) => {
                let _ = event_tx.send(LaunchEvent::Failed(err));
                return;
            }
        }
    }

    let game_dir = paths.instance_dir(&instance.id);
    if let Err(e) = tokio::fs::create_dir_all(&game_dir).await {
        let _ = event_tx.send(LaunchEvent::Failed(format!(
            "Failed to create instance directory: {e}"
        )));
        return;
    }

    let args = build_args(
        &details,
        &instance,
        &settings,
        account.as_ref(),
        &paths,
        &game_dir,
        &classpath,
        &natives_dir,
    );

    let mode_label = if let Some(acc) = &account {
        format!("Online ({})", acc.username)
    } else {
        format!("Offline ({})", settings.username)
    };
    let _ = event_tx.send(LaunchEvent::Log(format!(
        "[Minecrust] Spawning Java: {} ({} MB heap · {})",
        java_exe.display(),
        instance.ram_mb,
        mode_label
    )));

    let mut cmd = Command::new(&java_exe);
    cmd.current_dir(&game_dir)
        .args(&args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            let _ = event_tx.send(LaunchEvent::Failed(format!(
                "Failed to spawn Java process: {e}"
            )));
            return;
        }
    };

    if let Some(pid) = child.id() {
        let _ = event_tx.send(LaunchEvent::Started(pid));
    }

    if let Some(stdout) = child.stdout.take() {
        let tx = event_tx.clone();
        tokio::spawn(async move {
            let mut lines = BufReader::new(stdout).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                let _ = tx.send(LaunchEvent::Log(line));
            }
        });
    }

    if let Some(stderr) = child.stderr.take() {
        let tx = event_tx.clone();
        tokio::spawn(async move {
            let mut lines = BufReader::new(stderr).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                let _ = tx.send(LaunchEvent::Log(format!("[STDERR] {line}")));
            }
        });
    }

    match child.wait().await {
        Ok(status) => {
            let _ = event_tx.send(LaunchEvent::Exited(status.code()));
        }
        Err(e) => {
            let _ = event_tx.send(LaunchEvent::Failed(format!("Process wait error: {e}")));
        }
    }
}

fn build_args(
    details: &VersionDetails,
    instance: &Instance,
    settings: &Settings,
    account: Option<&AuthAccount>,
    paths: &LauncherPaths,
    game_dir: &Path,
    classpath: &[PathBuf],
    natives_dir: &Path,
) -> Vec<String> {
    let cp = classpath
        .iter()
        .map(|p| p.to_string_lossy().to_string())
        .collect::<Vec<_>>()
        .join(";");

    let mut vars: HashMap<&str, String> = HashMap::new();
    if let Some(acc) = account {
        vars.insert("auth_player_name", acc.username.clone());
        vars.insert("auth_uuid", acc.uuid.clone());
        vars.insert("auth_access_token", acc.mc_access_token.clone());
        vars.insert("user_type", "msa".to_string());
    } else {
        vars.insert("auth_player_name", settings.username.clone());
        vars.insert("auth_uuid", offline_uuid(&settings.username));
        vars.insert("auth_access_token", "0".to_string());
        vars.insert("user_type", "mojang".to_string());
    }
    vars.insert("version_name", details.id.clone());
    vars.insert("game_directory", game_dir.to_string_lossy().to_string());
    vars.insert(
        "assets_root",
        paths.assets_dir.to_string_lossy().to_string(),
    );
    vars.insert("assets_index_name", details.asset_index.id.clone());
    vars.insert("version_type", "release".to_string());
    vars.insert("user_properties", "{}".to_string());
    vars.insert(
        "natives_directory",
        natives_dir.to_string_lossy().to_string(),
    );
    vars.insert("launcher_name", "Minecrust".to_string());
    vars.insert("launcher_version", "0.1.0".to_string());
    vars.insert("classpath", cp.clone());
    vars.insert("classpath_separator", ";".to_string());
    vars.insert(
        "library_directory",
        paths.libraries_dir.to_string_lossy().to_string(),
    );

    let mut args = vec![
        format!("-Xmx{}M", instance.ram_mb),
        format!("-Xms{}M", (instance.ram_mb / 2).max(512)),
    ];

    for token in instance.jvm_args.split_whitespace() {
        args.push(token.to_string());
    }

    let mut has_cp = false;
    if let Some(arg_block) = &details.arguments
        && let Some(jvm_args) = &arg_block.jvm
    {
        for entry in jvm_args {
            for s in expand_arg_value(entry, &vars) {
                if s == "-cp" || s == "-classpath" {
                    has_cp = true;
                }
                args.push(s);
            }
        }
    }

    if !has_cp {
        args.push(format!("-Djava.library.path={}", natives_dir.display()));
        args.push("-cp".to_string());
        args.push(cp);
    }

    args.push(details.main_class.clone());

    if let Some(arg_block) = &details.arguments
        && let Some(game_args) = &arg_block.game
    {
        for entry in game_args {
            args.extend(expand_arg_value(entry, &vars));
        }
    } else if let Some(legacy) = &details.minecraft_arguments {
        for token in legacy.split_whitespace() {
            args.push(substitute(token, &vars));
        }
    }

    args
}

fn expand_arg_value(val: &Value, vars: &HashMap<&str, String>) -> Vec<String> {
    match val {
        Value::String(s) => vec![substitute(s, vars)],
        Value::Object(map) => {
            if let Some(rules_val) = map.get("rules") {
                if let Ok(rules) = serde_json::from_value::<Vec<crate::backend::mojang::Rule>>(
                    rules_val.clone(),
                ) {
                    if !rule_allows_windows(Some(&rules)) {
                        return vec![];
                    }
                    // Skip feature-gated args (demo/resolution/etc.) for clean offline launch
                    if rules_val.to_string().contains("\"features\"") {
                        return vec![];
                    }
                }
            }
            match map.get("value") {
                Some(Value::String(s)) => vec![substitute(s, vars)],
                Some(Value::Array(arr)) => arr
                    .iter()
                    .filter_map(|v| v.as_str().map(|s| substitute(s, vars)))
                    .collect(),
                _ => vec![],
            }
        }
        _ => vec![],
    }
}

fn substitute(input: &str, vars: &HashMap<&str, String>) -> String {
    let mut out = input.to_string();
    for (k, v) in vars {
        out = out.replace(&format!("${{{k}}}"), v);
    }
    out
}
