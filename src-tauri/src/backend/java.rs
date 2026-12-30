use crate::backend::models::{DownloadProgress, JavaRuntime, LauncherPaths};
use crate::backend::mojang::http_client;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::Command;
use tokio::sync::mpsc::UnboundedSender;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

pub fn detect_java_runtimes() -> Vec<JavaRuntime> {
    let managed = LauncherPaths::resolve().root.join("java");
    detect_java_runtimes_with_managed(Some(&managed))
}

pub fn detect_java_runtimes_with_managed(managed_root: Option<&Path>) -> Vec<JavaRuntime> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    let mut seen: HashSet<PathBuf> = HashSet::new();

    let mut push_unique = |p: PathBuf| {
        let normalized = std::fs::canonicalize(&p).unwrap_or(p);
        let cleaned = strip_windows_prefix(normalized);
        if cleaned.is_file() && seen.insert(cleaned.clone()) {
            candidates.push(cleaned);
        }
    };

    if let Some(managed) = managed_root
        && let Ok(entries) = std::fs::read_dir(managed)
    {
        for entry in entries.flatten() {
            let exe = entry.path().join("bin").join("java.exe");
            if exe.is_file() {
                push_unique(exe);
            }
        }
    }

    if let Ok(java_home) = std::env::var("JAVA_HOME") {
        let exe = Path::new(&java_home).join("bin").join("java.exe");
        push_unique(exe);
    }

    if let Ok(path_var) = std::env::var("PATH") {
        for entry in std::env::split_paths(&path_var) {
            let exe = entry.join("java.exe");
            if exe.is_file() {
                push_unique(exe);
            }
        }
    }

    let roots = [
        r"C:\Program Files\Java",
        r"C:\Program Files\Microsoft",
        r"C:\Program Files\Eclipse Adoptium",
        r"C:\Program Files\Zulu",
        r"C:\Program Files\BellSoft",
        r"C:\Program Files\Amazon Corretto",
        r"C:\Program Files\Semeru",
    ];

    for root in roots {
        if let Ok(entries) = std::fs::read_dir(root) {
            for entry in entries.flatten() {
                let exe = entry.path().join("bin").join("java.exe");
                if exe.is_file() {
                    push_unique(exe);
                }
            }
        }
    }

    let mut runtimes: Vec<JavaRuntime> = candidates
        .into_iter()
        .filter_map(|path| probe_java(&path))
        .collect();

    runtimes.sort_by(|a, b| b.major.cmp(&a.major).then_with(|| a.path.cmp(&b.path)));
    runtimes
}

fn probe_java(path: &Path) -> Option<JavaRuntime> {
    let mut cmd = Command::new(path);
    cmd.arg("-version");
    #[cfg(target_os = "windows")]
    cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW

    let output = cmd.output().ok()?;
    let text = format!(
        "{}\n{}",
        String::from_utf8_lossy(&output.stderr),
        String::from_utf8_lossy(&output.stdout)
    );

    let version = extract_quoted_version(&text).unwrap_or_else(|| "unknown".to_string());
    let major = parse_major(&version);
    let vendor = if text.contains("Microsoft") {
        "Microsoft OpenJDK"
    } else if text.contains("Temurin") || path.to_string_lossy().contains("Adoptium") {
        "Eclipse Temurin"
    } else if text.contains("Zulu") {
        "Azul Zulu"
    } else if text.contains("Corretto") {
        "Amazon Corretto"
    } else if text.contains("Liberica") {
        "BellSoft Liberica"
    } else if text.contains("Java HotSpot") {
        "Oracle HotSpot"
    } else {
        "OpenJDK"
    }
    .to_string();

    Some(JavaRuntime {
        path: path.to_path_buf(),
        version,
        major,
        vendor,
    })
}

fn extract_quoted_version(output: &str) -> Option<String> {
    let start = output.find('"')? + 1;
    let rest = &output[start..];
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

fn strip_windows_prefix(path: PathBuf) -> PathBuf {
    let s = path.to_string_lossy();
    if let Some(rest) = s.strip_prefix(r"\\?\") {
        PathBuf::from(rest)
    } else {
        path
    }
}

fn parse_major(version: &str) -> u32 {
    let mut parts = version.split(|c: char| !c.is_ascii_digit());
    let first = parts.next().and_then(|s| s.parse::<u32>().ok()).unwrap_or(0);
    if first == 1 {
        parts.next().and_then(|s| s.parse::<u32>().ok()).unwrap_or(8)
    } else {
        first
    }
}

/// Returns the recommended Java major version for a given Minecraft version ID.
pub fn required_java_major(mc_version: &str) -> u32 {
    let mut parts = mc_version.split('.');
    let major = parts.next().and_then(|s| s.parse::<u32>().ok()).unwrap_or(1);
    let minor = parts.next().and_then(|s| s.parse::<u32>().ok()).unwrap_or(0);
    let patch = parts.next().and_then(|s| s.parse::<u32>().ok()).unwrap_or(0);

    // Year-based versions like 26.x+ require Java 21+
    if major >= 25 {
        return 21;
    }
    if major == 1 {
        if minor <= 16 {
            return 8;
        }
        if minor <= 19 || (minor == 20 && patch <= 4) {
            return 17;
        }
    }
    21
}

/// Selects the best matching installed Java runtime for `mc_version`.
pub fn pick_best_java<'a>(runtimes: &'a [JavaRuntime], mc_version: &str) -> Option<&'a JavaRuntime> {
    let req = required_java_major(mc_version);
    // 1. Exact major match
    if let Some(exact) = runtimes.iter().find(|r| r.major == req) {
        return Some(exact);
    }
    // 2. Nearest higher version (for modern MC)
    if req >= 17
        && let Some(higher) = runtimes.iter().filter(|r| r.major > req).min_by_key(|r| r.major)
    {
        return Some(higher);
    }
    // 3. Fallback to highest available
    runtimes.first()
}

/// Downloads and extracts Eclipse Temurin JDK (8, 17, or 21) into `%APPDATA%\minecrust\java\`.
pub async fn install_temurin_jdk(
    paths: &LauncherPaths,
    major: u32,
    progress_tx: Option<UnboundedSender<DownloadProgress>>,
) -> Result<JavaRuntime, String> {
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

    let java_root = paths.root.join("java");
    tokio::fs::create_dir_all(&java_root)
        .await
        .map_err(|e| e.to_string())?;

    let url = format!(
        "https://api.adoptium.net/v3/binary/latest/{major}/ga/windows/x64/jdk/hotspot/normal/eclipse?project=jdk"
    );
    let label = format!("Temurin JDK {major}");
    send("Downloading Java", 0, 100, &label);

    let client = http_client()?;
    let bytes = client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("Failed downloading {label}: {e}"))?
        .error_for_status()
        .map_err(|e| format!("Adoptium returned error: {e}"))?
        .bytes()
        .await
        .map_err(|e| e.to_string())?;

    send("Extracting Java", 60, 100, &label);
    let dest = java_root.join(format!("jdk-{major}"));
    if dest.exists() {
        let _ = std::fs::remove_dir_all(&dest);
    }
    std::fs::create_dir_all(&dest).map_err(|e| e.to_string())?;

    let dest_clone = dest.clone();
    let zip_bytes = bytes.to_vec();
    tokio::task::spawn_blocking(move || -> Result<(), String> {
        let cursor = std::io::Cursor::new(zip_bytes);
        let mut archive = zip::ZipArchive::new(cursor).map_err(|e| e.to_string())?;
        for i in 0..archive.len() {
            let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
            let raw_name = entry.name().to_string();
            // Strip top-level jdk-xx.x.x+x/ folder so bin/java.exe lands at dest/bin/java.exe
            let stripped = match raw_name.find('/') {
                Some(idx) => &raw_name[idx + 1..],
                None => continue,
            };
            if stripped.is_empty() {
                continue;
            }
            let out_path = dest_clone.join(stripped);
            if entry.is_dir() {
                std::fs::create_dir_all(&out_path).map_err(|e| e.to_string())?;
            } else {
                if let Some(parent) = out_path.parent() {
                    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                }
                let mut out_file = std::fs::File::create(&out_path).map_err(|e| e.to_string())?;
                std::io::copy(&mut entry, &mut out_file).map_err(|e| e.to_string())?;
            }
        }
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())??;

    let exe = dest.join("bin").join("java.exe");
    send("Java ready", 100, 100, &label);
    probe_java(&exe).ok_or_else(|| format!("Installed JDK {major} could not be probed."))
}
