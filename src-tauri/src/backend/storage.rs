use crate::backend::models::{Instance, LauncherPaths, Loader, Settings};

pub fn load_instances(paths: &LauncherPaths) -> Vec<Instance> {
    if let Ok(data) = std::fs::read_to_string(&paths.instances_file)
        && let Ok(list) = serde_json::from_str::<Vec<Instance>>(&data)
        && !list.is_empty()
    {
        return list;
    }

    // Seed with a clean Latest Release profile (auto-updated to Mojang's live latest on launch)
    let mut latest = Instance::new(
        "Latest Release".to_string(),
        "latest".to_string(),
        Loader::Vanilla,
        4096,
    );
    latest.notes = "Always tracks the newest Minecraft release".to_string();

    let mut fabric = Instance::new(
        "Fabric Mods".to_string(),
        "latest".to_string(),
        Loader::Fabric,
        6144,
    );
    fabric.notes = "Modded profile ready for Sodium, Lithium & Iris".to_string();

    let list = vec![latest, fabric];
    let _ = save_instances(paths, &list);
    list
}

pub fn save_instances(paths: &LauncherPaths, instances: &[Instance]) -> Result<(), String> {
    paths.ensure_dirs().map_err(|e| e.to_string())?;
    let json = serde_json::to_string_pretty(instances).map_err(|e| e.to_string())?;
    std::fs::write(&paths.instances_file, json).map_err(|e| e.to_string())
}

pub fn load_settings(paths: &LauncherPaths) -> Settings {
    if let Ok(data) = std::fs::read_to_string(&paths.settings_file)
        && let Ok(settings) = serde_json::from_str::<Settings>(&data)
    {
        return settings;
    }
    let settings = Settings::default();
    let _ = save_settings(paths, &settings);
    settings
}

pub fn save_settings(paths: &LauncherPaths, settings: &Settings) -> Result<(), String> {
    paths.ensure_dirs().map_err(|e| e.to_string())?;
    let json = serde_json::to_string_pretty(settings).map_err(|e| e.to_string())?;
    std::fs::write(&paths.settings_file, json).map_err(|e| e.to_string())
}
