mod backend;

use backend::auth::{
    AuthAccount, DeviceCodePrompt, complete_device_login, delete_account, load_account,
    refresh_account, save_account, start_device_code,
};
use backend::java::{detect_java_runtimes, install_temurin_jdk, pick_best_java};
use backend::launch::{LaunchEvent, prepare_and_launch};
use backend::models::{
    DownloadProgress, Instance, JavaRuntime, LauncherPaths, Loader, Settings, VersionSummary,
};
use backend::modrinth::{
    ModProject, install_local_mrpack, install_modpack_from_modrinth, install_modrinth_project,
    list_installed_files, remove_installed_file, search_modrinth,
};
use backend::mojang::{cached_versions, ensure_version_installed, fetch_version_manifest, http_client};
use backend::storage::{load_instances, load_settings, save_instances, save_settings};
use serde::Serialize;
use std::process::Command;
use std::sync::Mutex;
use sysinfo::System;
use tauri::{AppHandle, Emitter, Manager, State};

struct AppState {
    paths: LauncherPaths,
    sys: Mutex<System>,
}

#[derive(Serialize)]
struct BootstrapData {
    instances: Vec<Instance>,
    settings: Settings,
    java_runtimes: Vec<JavaRuntime>,
    cached_versions: Vec<String>,
    account: Option<AuthAccount>,
    data_dir: String,
}

#[derive(Serialize)]
struct SystemMetrics {
    cpu_pct: f32,
    mem_used_gb: f32,
    mem_total_gb: f32,
}

#[tauri::command]
fn bootstrap(state: State<'_, AppState>) -> BootstrapData {
    let _ = state.paths.ensure_dirs();
    BootstrapData {
        instances: load_instances(&state.paths),
        settings: load_settings(&state.paths),
        java_runtimes: detect_java_runtimes(),
        cached_versions: cached_versions(&state.paths),
        account: load_account(&state.paths.auth_file),
        data_dir: state.paths.root.to_string_lossy().to_string(),
    }
}

#[tauri::command]
fn get_system_metrics(state: State<'_, AppState>) -> SystemMetrics {
    let mut sys = state.sys.lock().unwrap_or_else(|e| e.into_inner());
    sys.refresh_cpu_usage();
    sys.refresh_memory();
    SystemMetrics {
        cpu_pct: sys.global_cpu_usage(),
        mem_used_gb: (sys.used_memory() as f64 / 1_073_741_824.0) as f32,
        mem_total_gb: (sys.total_memory() as f64 / 1_073_741_824.0) as f32,
    }
}

#[tauri::command]
fn create_instance(
    state: State<'_, AppState>,
    name: String,
    version_id: String,
    loader: Loader,
    ram_mb: u32,
) -> Result<Vec<Instance>, String> {
    let mut list = load_instances(&state.paths);
    let clean_name = if name.trim().is_empty() {
        format!("Minecraft {version_id}")
    } else {
        name.trim().to_string()
    };
    list.insert(0, Instance::new(clean_name, version_id, loader, ram_mb));
    save_instances(&state.paths, &list)?;
    Ok(list)
}

#[tauri::command]
fn update_instance(
    state: State<'_, AppState>,
    instance: Instance,
) -> Result<Vec<Instance>, String> {
    let mut list = load_instances(&state.paths);
    if let Some(slot) = list.iter_mut().find(|i| i.id == instance.id) {
        *slot = instance;
    }
    save_instances(&state.paths, &list)?;
    Ok(list)
}

#[tauri::command]
fn delete_instance(state: State<'_, AppState>, id: String) -> Result<Vec<Instance>, String> {
    let mut list = load_instances(&state.paths);
    if list.len() <= 1 {
        return Err("At least one instance is required.".to_string());
    }
    list.retain(|i| i.id != id);
    save_instances(&state.paths, &list)?;
    Ok(list)
}

#[tauri::command]
fn duplicate_instance(state: State<'_, AppState>, id: String) -> Result<Vec<Instance>, String> {
    let mut list = load_instances(&state.paths);
    let Some(orig) = list.iter().find(|i| i.id == id).cloned() else {
        return Err("Instance not found.".to_string());
    };
    let mut copy = Instance::new(
        format!("{} (Copy)", orig.name),
        orig.version_id,
        orig.loader,
        orig.ram_mb,
    );
    copy.java_path = orig.java_path;
    copy.jvm_args = orig.jvm_args;
    copy.notes = orig.notes;
    list.insert(0, copy);
    save_instances(&state.paths, &list)?;
    Ok(list)
}

/// Ensures at least one instance is always pinned to Mojang's current latest release.
#[tauri::command]
fn sync_latest_instance(
    state: State<'_, AppState>,
    latest_version: String,
) -> Result<Vec<Instance>, String> {
    let mut list = load_instances(&state.paths);
    let mut changed = false;

    // Resolve any placeholder "latest" seed versions immediately
    for inst in &mut list {
        if inst.version_id == "latest" {
            inst.version_id = latest_version.clone();
            changed = true;
        }
    }

    // Keep any unplayed default "Latest Release" / "Survival World" tracking the newest release
    if let Some(tracked) = list
        .iter_mut()
        .find(|i| i.name == "Latest Release" || (i.name == "Survival World" && i.last_played.is_none()))
    {
        if tracked.version_id != latest_version {
            tracked.name = "Latest Release".to_string();
            tracked.version_id = latest_version.clone();
            tracked.notes = "Always tracks the newest Minecraft release".to_string();
            changed = true;
        }
    } else if !list.iter().any(|i| i.version_id == latest_version) {
        let mut latest = Instance::new(
            "Latest Release".to_string(),
            latest_version,
            Loader::Vanilla,
            4096,
        );
        latest.notes = "Always tracks the newest Minecraft release".to_string();
        list.insert(0, latest);
        changed = true;
    }

    if changed {
        save_instances(&state.paths, &list)?;
    }
    Ok(list)
}

#[tauri::command]
fn open_instance_folder(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let dir = state.paths.instance_dir(&id);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Command::new("explorer.exe")
        .arg(&dir)
        .spawn()
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn save_app_settings(state: State<'_, AppState>, settings: Settings) -> Result<(), String> {
    save_settings(&state.paths, &settings)
}

#[tauri::command]
fn rescan_java() -> Vec<JavaRuntime> {
    detect_java_runtimes()
}

#[tauri::command]
async fn install_java(
    app: AppHandle,
    state: State<'_, AppState>,
    major: u32,
) -> Result<Vec<JavaRuntime>, String> {
    let paths = state.paths.clone();
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<DownloadProgress>();
    let app_clone = app.clone();
    let forward = tokio::spawn(async move {
        while let Some(prog) = rx.recv().await {
            let _ = app_clone.emit("download-progress", prog);
        }
    });
    let res = install_temurin_jdk(&paths, major, Some(tx)).await;
    let _ = forward.await;
    res?;
    Ok(detect_java_runtimes())
}

#[tauri::command]
async fn modrinth_search(
    query: String,
    game_version: String,
    loader: String,
    project_type: String,
) -> Result<Vec<ModProject>, String> {
    search_modrinth(&query, &game_version, &loader, &project_type).await
}

#[tauri::command]
async fn modrinth_install(
    state: State<'_, AppState>,
    instance_id: String,
    project_id: String,
    game_version: String,
    loader: String,
    project_type: String,
) -> Result<String, String> {
    install_modrinth_project(
        &state.paths,
        &instance_id,
        &project_id,
        &game_version,
        &loader,
        &project_type,
    )
    .await
}

#[derive(Serialize)]
struct UpdateInfo {
    current: String,
    latest: String,
    url: String,
    has_update: bool,
}

#[tauri::command]
async fn check_for_update() -> Result<UpdateInfo, String> {
    let current = env!("CARGO_PKG_VERSION").to_string();
    let client = http_client()?;
    let json: serde_json::Value = client
        .get("https://api.github.com/repos/ayush019z/minecrust/releases/latest")
        .send()
        .await
        .map_err(|e| format!("Update check failed: {e}"))?
        .error_for_status()
        .map_err(|e| format!("GitHub API error: {e}"))?
        .json()
        .await
        .map_err(|e| e.to_string())?;

    let tag = json
        .get("tag_name")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim_start_matches('v')
        .to_string();
    let url = json
        .get("html_url")
        .and_then(|v| v.as_str())
        .unwrap_or("https://github.com/ayush019z/minecrust/releases")
        .to_string();

    let has_update = !tag.is_empty() && is_newer_version(&tag, &current);
    Ok(UpdateInfo {
        current,
        latest: tag,
        url,
        has_update,
    })
}

fn is_newer_version(latest: &str, current: &str) -> bool {
    let parse = |s: &str| -> Vec<u32> {
        s.split('.')
            .map(|p| p.parse::<u32>().unwrap_or(0))
            .collect()
    };
    let l = parse(latest);
    let c = parse(current);
    for i in 0..l.len().max(c.len()) {
        let lv = *l.get(i).unwrap_or(&0);
        let cv = *c.get(i).unwrap_or(&0);
        if lv != cv {
            return lv > cv;
        }
    }
    false
}

#[tauri::command]
async fn import_local_mrpack(
    app: AppHandle,
    state: State<'_, AppState>,
    path: String,
) -> Result<(Instance, Vec<Instance>), String> {
    let paths = state.paths.clone();
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<DownloadProgress>();
    let app_clone = app.clone();
    let forward = tokio::spawn(async move {
        while let Some(prog) = rx.recv().await {
            let _ = app_clone.emit("download-progress", prog);
        }
    });
    let res = install_local_mrpack(&paths, std::path::Path::new(&path), Some(tx)).await;
    let _ = forward.await;
    res
}

#[tauri::command]
async fn modrinth_install_modpack(
    app: AppHandle,
    state: State<'_, AppState>,
    project_id: String,
    title: String,
) -> Result<(Instance, Vec<Instance>), String> {
    let paths = state.paths.clone();
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<DownloadProgress>();
    let app_clone = app.clone();
    let forward = tokio::spawn(async move {
        while let Some(prog) = rx.recv().await {
            let _ = app_clone.emit("download-progress", prog);
        }
    });
    let res = install_modpack_from_modrinth(&paths, &project_id, &title, Some(tx)).await;
    let _ = forward.await;
    res
}

#[tauri::command]
fn list_instance_mods(
    state: State<'_, AppState>,
    instance_id: String,
    subfolder: String,
) -> Vec<String> {
    list_installed_files(&state.paths, &instance_id, &subfolder)
}

#[tauri::command]
fn remove_instance_mod(
    state: State<'_, AppState>,
    instance_id: String,
    subfolder: String,
    filename: String,
) -> Result<(), String> {
    remove_installed_file(&state.paths, &instance_id, &subfolder, &filename)
}

#[tauri::command]
async fn get_versions() -> Result<Vec<VersionSummary>, String> {
    fetch_version_manifest().await
}

#[tauri::command]
async fn download_version(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    url: String,
) -> Result<Vec<String>, String> {
    let paths = state.paths.clone();
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<DownloadProgress>();
    let app_clone = app.clone();
    let forward = tokio::spawn(async move {
        while let Some(prog) = rx.recv().await {
            let _ = app_clone.emit("download-progress", prog);
        }
    });
    let res = ensure_version_installed(&paths, &id, Some(&url), Some(tx)).await;
    let _ = forward.await;
    res?;
    Ok(cached_versions(&paths))
}

#[tauri::command]
fn launch_instance(
    app: AppHandle,
    state: State<'_, AppState>,
    instance_id: String,
) -> Result<(), String> {
    let mut instances = load_instances(&state.paths);
    let Some(idx) = instances.iter().position(|i| i.id == instance_id) else {
        return Err("Instance not found.".to_string());
    };
    let settings = load_settings(&state.paths);
    let account = load_account(&state.paths.auth_file);
    let runtimes = detect_java_runtimes();

    let java_exe = instances[idx]
        .java_path
        .as_deref()
        .filter(|s| !s.is_empty())
        .map(std::path::PathBuf::from)
        .or_else(|| {
            settings
                .selected_java
                .as_deref()
                .filter(|s| !s.is_empty())
                .map(std::path::PathBuf::from)
        })
        .or_else(|| pick_best_java(&runtimes, &instances[idx].version_id).map(|j| j.path.clone()))
        .ok_or_else(|| "No Java runtime found. Install Java 17 or 21.".to_string())?;

    instances[idx].last_played = Some(chrono::Local::now().format("%Y-%m-%d %H:%M").to_string());
    let instance = instances[idx].clone();
    let _ = save_instances(&state.paths, &instances);
    let paths = state.paths.clone();

    let hide_on_launch = settings.close_on_launch;
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<LaunchEvent>();
    let app_events = app.clone();
    tauri::async_runtime::spawn(async move {
        while let Some(ev) = rx.recv().await {
            match ev {
                LaunchEvent::Progress(p) => {
                    let _ = app_events.emit("download-progress", p);
                }
                LaunchEvent::Log(line) => {
                    let _ = app_events.emit("game-log", line);
                }
                LaunchEvent::Started(pid) => {
                    let _ = app_events.emit("game-started", pid);
                    if hide_on_launch
                        && let Some(win) = app_events.get_webview_window("main")
                    {
                        let _ = win.hide();
                    }
                }
                LaunchEvent::Exited(code) => {
                    if hide_on_launch
                        && let Some(win) = app_events.get_webview_window("main")
                    {
                        let _ = win.show();
                        let _ = win.set_focus();
                    }
                    let _ = app_events.emit("game-exited", code);
                }
                LaunchEvent::Failed(err) => {
                    let _ = app_events.emit("game-failed", err);
                }
            }
        }
    });

    tauri::async_runtime::spawn(async move {
        prepare_and_launch(paths, instance, settings, account, java_exe, tx).await;
    });

    Ok(())
}

#[tauri::command]
async fn ms_start_device_code(
    state: State<'_, AppState>,
    client_id: String,
) -> Result<DeviceCodePrompt, String> {
    let mut settings = load_settings(&state.paths);
    settings.azure_client_id = client_id.clone();
    let _ = save_settings(&state.paths, &settings);
    start_device_code(&client_id).await
}

#[tauri::command]
async fn ms_complete_login(
    state: State<'_, AppState>,
    client_id: String,
    prompt: DeviceCodePrompt,
) -> Result<AuthAccount, String> {
    let account = complete_device_login(client_id, prompt).await?;
    save_account(&state.paths.auth_file, &account)?;
    Ok(account)
}

#[tauri::command]
async fn ms_refresh_session(state: State<'_, AppState>) -> Result<AuthAccount, String> {
    let settings = load_settings(&state.paths);
    let current =
        load_account(&state.paths.auth_file).ok_or_else(|| "No active session.".to_string())?;
    let updated = refresh_account(settings.azure_client_id, current.ms_refresh_token).await?;
    save_account(&state.paths.auth_file, &updated)?;
    Ok(updated)
}

#[tauri::command]
fn ms_sign_out(state: State<'_, AppState>) {
    delete_account(&state.paths.auth_file);
}

#[tauri::command]
fn save_offline_skin(state: State<'_, AppState>, base64_png: String) -> Result<String, String> {
    let dir = state.paths.root.join("skins");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let clean = base64_png
        .strip_prefix("data:image/png;base64,")
        .unwrap_or(&base64_png);
    let path = dir.join("offline.b64");
    std::fs::write(&path, clean).map_err(|e| e.to_string())?;
    Ok(format!("data:image/png;base64,{clean}"))
}

#[tauri::command]
fn load_offline_skin(state: State<'_, AppState>) -> Option<String> {
    let path = state.paths.root.join("skins").join("offline.b64");
    let raw = std::fs::read_to_string(path).ok()?;
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(format!("data:image/png;base64,{trimmed}"))
    }
}

#[tauri::command]
fn clear_offline_skin(state: State<'_, AppState>) {
    let path = state.paths.root.join("skins").join("offline.b64");
    let _ = std::fs::remove_file(path);
}

#[tauri::command]
fn open_external_url(url: String) -> Result<(), String> {
    Command::new("cmd")
        .args(["/C", "start", "", &url])
        .spawn()
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let mut sys = System::new_all();
    sys.refresh_cpu_all();
    sys.refresh_memory();

    let state = AppState {
        paths: LauncherPaths::resolve(),
        sys: Mutex::new(sys),
    };

    tauri::Builder::default()
        .manage(state)
        .invoke_handler(tauri::generate_handler![
            bootstrap,
            get_system_metrics,
            create_instance,
            update_instance,
            delete_instance,
            duplicate_instance,
            sync_latest_instance,
            open_instance_folder,
            save_app_settings,
            rescan_java,
            install_java,
            modrinth_search,
            modrinth_install,
            modrinth_install_modpack,
            import_local_mrpack,
            check_for_update,
            list_instance_mods,
            remove_instance_mod,
            get_versions,
            download_version,
            launch_instance,
            ms_start_device_code,
            ms_complete_login,
            ms_refresh_session,
            ms_sign_out,
            save_offline_skin,
            load_offline_skin,
            clear_offline_skin,
            open_external_url,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Minecrust");
}
