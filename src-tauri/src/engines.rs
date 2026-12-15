use crate::models::{AppSettings, EngineBinaryInfo, EngineInstallProgress, EnginesStatus};
use crate::state::AppState;
use futures_util::StreamExt;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Emitter};
use tokio::process::Command;

#[cfg(target_os = "windows")]
pub const CREATE_NO_WINDOW: u32 = 0x08000000;

pub fn make_hidden_command(program: &str) -> Command {
    let mut cmd = Command::new(program);
    cmd.stdin(std::process::Stdio::null())
        .env("PYTHONUTF8", "1")
        .env("PYTHONIOENCODING", "utf-8:replace");
    #[cfg(target_os = "windows")]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

const TOOLS_ROOT: &str = r"C:\Tools";

/// Returns ordered candidate paths under C:\Tools for a given binary name.
pub fn tools_candidates_for(name: &str) -> Vec<PathBuf> {
    let root = Path::new(TOOLS_ROOT);
    match name.to_lowercase().as_str() {
        "yt-dlp" => vec![
            root.join("yt-dlp").join("yt-dlp.exe"),
            root.join("yt-dlp.exe"),
        ],
        "ffmpeg" => vec![
            root.join("ffmpeg").join("bin").join("ffmpeg.exe"),
            root.join("ffmpeg").join("ffmpeg.exe"),
            root.join("ffmpeg.exe"),
        ],
        "ffprobe" => vec![
            root.join("ffmpeg").join("bin").join("ffprobe.exe"),
            root.join("ffmpeg").join("ffprobe.exe"),
            root.join("ffprobe").join("ffprobe.exe"),
            root.join("ffprobe.exe"),
        ],
        "aria2c" => vec![
            root.join("aria2c").join("aria2c.exe"),
            root.join("aria2").join("aria2c.exe"),
            root.join("aria2c.exe"),
        ],
        other => vec![
            root.join(other).join(format!("{other}.exe")),
            root.join(format!("{other}.exe")),
        ],
    }
}

/// Preferred installation directory inside C:\Tools for a given engine.
pub fn preferred_tools_dir(engine: &str) -> PathBuf {
    let root = Path::new(TOOLS_ROOT);
    match engine {
        "yt-dlp" => root.join("yt-dlp"),
        "ffmpeg" => {
            // If user already has C:\Tools\ffmpeg\ffmpeg.exe directly, keep that layout;
            // otherwise use the standard C:\Tools\ffmpeg\bin layout.
            if root.join("ffmpeg").join("ffmpeg.exe").exists() {
                root.join("ffmpeg")
            } else {
                root.join("ffmpeg").join("bin")
            }
        }
        "aria2c" => root.join("aria2c"),
        other => root.join(other),
    }
}

/// Verifies whether `preferred` can be created and written to; otherwise falls back to `fallback`.
pub fn choose_writable_target_dir(preferred: &Path, fallback: &Path) -> (PathBuf, bool) {
    if std::fs::create_dir_all(preferred).is_ok() {
        let probe = preferred.join(".streamforge_write_test");
        if std::fs::write(&probe, b"ok").is_ok() {
            let _ = std::fs::remove_file(&probe);
            return (preferred.to_path_buf(), false);
        }
    }
    let _ = std::fs::create_dir_all(fallback);
    (fallback.to_path_buf(), true)
}

/// Auto-detects available JavaScript runtimes (deno, node, bun) for yt-dlp YouTube JS challenge solving.
pub fn detect_js_runtimes(bin_dir: &Path) -> Vec<(String, PathBuf)> {
    let mut found = Vec::new();
    let candidates: [(&str, &[&str]); 3] = [
        ("deno", &[]),
        ("node", &[r"C:\Program Files\nodejs\node.exe", r"C:\Program Files (x86)\nodejs\node.exe"]),
        ("bun", &[]),
    ];

    for (name, fallbacks) in candidates {
        if let Some(tools_hit) = tools_candidates_for(name).into_iter().find(|p| p.exists()) {
            found.push((name.to_string(), tools_hit));
            continue;
        }
        let managed = bin_dir.join(format!("{name}.exe"));
        if managed.exists() {
            found.push((name.to_string(), managed));
            continue;
        }
        if let Ok(path) = which::which(name) {
            found.push((name.to_string(), path));
            continue;
        }
        for fb in fallbacks {
            let p = PathBuf::from(fb);
            if p.exists() {
                found.push((name.to_string(), p));
                break;
            }
        }
    }
    found
}

/// Resolves binary path checking: custom user setting -> C:\Tools\... -> app-managed bin_dir -> system PATH
pub fn resolve_binary(
    name: &str,
    custom_path: &Option<String>,
    bin_dir: &Path,
) -> (Option<PathBuf>, String) {
    // 1. Custom user override
    if let Some(custom) = custom_path {
        let trimmed = custom.trim();
        if !trimmed.is_empty() {
            let p = PathBuf::from(trimmed);
            if p.exists() {
                return (Some(p), "custom".to_string());
            }
        }
    }

    // 2. Shared C:\Tools\... directory
    for candidate in tools_candidates_for(name) {
        if candidate.exists() {
            return (Some(candidate), r"C:\Tools".to_string());
        }
    }

    // 3. App-managed StreamForge bin directory
    let exe_name = if cfg!(target_os = "windows") && !name.ends_with(".exe") {
        format!("{name}.exe")
    } else {
        name.to_string()
    };
    let managed = bin_dir.join(&exe_name);
    if managed.exists() {
        return (Some(managed), "managed".to_string());
    }

    // 4. System PATH
    if let Ok(found) = which::which(name) {
        return (Some(found), "system".to_string());
    }

    (None, "missing".to_string())
}

pub fn resolve_ffprobe(settings: &AppSettings, bin_dir: &Path) -> (Option<PathBuf>, String) {
    // If custom ffmpeg is set, check ffprobe beside it first
    if let Some(ref custom_ff) = settings.custom_ffmpeg_path {
        let p = PathBuf::from(custom_ff);
        if let Some(parent) = p.parent() {
            let probe = parent.join("ffprobe.exe");
            if probe.exists() {
                return (Some(probe), "custom".to_string());
            }
        }
    }
    let (res, src) = resolve_binary("ffprobe", &None, bin_dir);
    if res.is_some() {
        return (res, src);
    }
    // Check sibling of resolved ffmpeg
    if let (Some(ff), src) = resolve_binary("ffmpeg", &settings.custom_ffmpeg_path, bin_dir) {
        if let Some(parent) = ff.parent() {
            let probe = parent.join("ffprobe.exe");
            if probe.exists() {
                return (Some(probe), src);
            }
        }
    }
    (None, "missing".to_string())
}

async fn get_version_string(path: &Path, args: &[&str]) -> Option<String> {
    let out = make_hidden_command(path.to_string_lossy().as_ref())
        .args(args)
        .output()
        .await
        .ok()?;
    let stdout = String::from_utf8_lossy(&out.stdout);
    let first_line = stdout.lines().next().unwrap_or("").trim();
    if first_line.is_empty() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        let err_line = stderr.lines().next().unwrap_or("").trim();
        if err_line.is_empty() {
            None
        } else {
            Some(err_line.chars().take(80).collect())
        }
    } else {
        Some(first_line.chars().take(80).collect())
    }
}

pub async fn get_engines_status(state: &AppState) -> EnginesStatus {
    let settings = state.settings.read().await.clone();

    let (yt_path, yt_src) = resolve_binary("yt-dlp", &settings.custom_ytdlp_path, &state.bin_dir);
    let (ff_path, ff_src) = resolve_binary("ffmpeg", &settings.custom_ffmpeg_path, &state.bin_dir);
    let (fp_path, fp_src) = resolve_ffprobe(&settings, &state.bin_dir);
    let (ar_path, ar_src) = resolve_binary("aria2c", &settings.custom_aria2c_path, &state.bin_dir);

    let yt_ver = match &yt_path {
        Some(p) => get_version_string(p, &["--version"]).await,
        None => None,
    };
    let ff_ver = match &ff_path {
        Some(p) => get_version_string(p, &["-version"]).await,
        None => None,
    };
    let fp_ver = match &fp_path {
        Some(p) => get_version_string(p, &["-version"]).await,
        None => None,
    };
    let ar_ver = match &ar_path {
        Some(p) => get_version_string(p, &["--version"]).await,
        None => None,
    };

    EnginesStatus {
        ytdlp: EngineBinaryInfo {
            name: "yt-dlp".to_string(),
            installed: yt_path.is_some(),
            path: yt_path.map(|p| p.to_string_lossy().to_string()),
            version: yt_ver,
            source: yt_src,
        },
        ffmpeg: EngineBinaryInfo {
            name: "ffmpeg".to_string(),
            installed: ff_path.is_some(),
            path: ff_path.map(|p| p.to_string_lossy().to_string()),
            version: ff_ver,
            source: ff_src,
        },
        ffprobe: EngineBinaryInfo {
            name: "ffprobe".to_string(),
            installed: fp_path.is_some(),
            path: fp_path.map(|p| p.to_string_lossy().to_string()),
            version: fp_ver,
            source: fp_src,
        },
        aria2c: EngineBinaryInfo {
            name: "aria2c".to_string(),
            installed: ar_path.is_some(),
            path: ar_path.map(|p| p.to_string_lossy().to_string()),
            version: ar_ver,
            source: ar_src,
        },
        bin_dir: state.bin_dir.to_string_lossy().to_string(),
    }
}

fn emit_progress(app: &AppHandle, engine: &str, stage: &str, progress: f64, message: &str) {
    let _ = app.emit(
        "engine-install-progress",
        EngineInstallProgress {
            engine: engine.to_string(),
            stage: stage.to_string(),
            progress,
            message: message.to_string(),
        },
    );
}

async fn download_file_with_progress(
    app: &AppHandle,
    engine: &str,
    url: &str,
    dest: &Path,
) -> Result<(), String> {
    let client = reqwest::Client::builder()
        .user_agent("StreamForge/1.0")
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))?;

    let resp = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("Failed to fetch {url}: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("Download failed with HTTP {}", resp.status()));
    }

    let total = resp.content_length().unwrap_or(0);
    let mut file = std::fs::File::create(dest).map_err(|e| format!("Create file error: {e}"))?;
    let mut downloaded: u64 = 0;
    let mut stream = resp.bytes_stream();
    let mut last_emit = std::time::Instant::now();

    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| format!("Stream read error: {e}"))?;
        file.write_all(&chunk)
            .map_err(|e| format!("File write error: {e}"))?;
        downloaded += chunk.len() as u64;

        if last_emit.elapsed().as_millis() >= 150 {
            let pct = if total > 0 {
                (downloaded as f64 / total as f64) * 90.0
            } else {
                35.0
            };
            let mb = downloaded as f64 / (1024.0 * 1024.0);
            let msg = if total > 0 {
                format!("Downloading {:.1} / {:.1} MB", mb, total as f64 / (1024.0 * 1024.0))
            } else {
                format!("Downloading {:.1} MB", mb)
            };
            emit_progress(app, engine, "downloading", pct, &msg);
            last_emit = std::time::Instant::now();
        }
    }
    file.flush().map_err(|e| format!("Flush error: {e}"))?;
    Ok(())
}

fn extract_exes_from_zip(
    zip_path: &Path,
    dest_dir: &Path,
    targets: &[&str],
) -> Result<Vec<String>, String> {
    let file = std::fs::File::open(zip_path).map_err(|e| format!("Open zip failed: {e}"))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| format!("Invalid zip archive: {e}"))?;
    let mut extracted = Vec::new();

    for i in 0..archive.len() {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| format!("Zip entry error: {e}"))?;
        let name = entry.name().to_string();
        let file_name = Path::new(&name)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("");

        if targets.iter().any(|t| t.eq_ignore_ascii_case(file_name)) {
            let out_path = dest_dir.join(file_name);
            let mut buf = Vec::new();
            entry
                .read_to_end(&mut buf)
                .map_err(|e| format!("Extract read error: {e}"))?;
            std::fs::write(&out_path, buf)
                .map_err(|e| format!("Write extracted file error: {e}"))?;
            extracted.push(file_name.to_string());
        }
    }

    if extracted.is_empty() {
        return Err("Expected executable not found inside downloaded archive".to_string());
    }
    Ok(extracted)
}

fn install_single_file_with_fallback(
    tmp_file: &Path,
    preferred_dir: &Path,
    fallback_dir: &Path,
    filename: &str,
) -> Result<PathBuf, String> {
    let (target_dir, used_fallback) = choose_writable_target_dir(preferred_dir, fallback_dir);
    let primary_dest = target_dir.join(filename);

    let write_to = |dest: &Path| -> std::io::Result<()> {
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::rename(tmp_file, dest).or_else(|_| std::fs::copy(tmp_file, dest).map(|_| ()))
    };

    match write_to(&primary_dest) {
        Ok(()) => Ok(primary_dest),
        Err(first_err) if !used_fallback => {
            let fallback_dest = fallback_dir.join(filename);
            write_to(&fallback_dest).map_err(|e| {
                format!(
                    "Failed writing to {} ({first_err}) and fallback {} ({e})",
                    primary_dest.display(),
                    fallback_dest.display()
                )
            })?;
            Ok(fallback_dest)
        }
        Err(e) => Err(format!("Failed writing to {}: {e}", primary_dest.display())),
    }
}

fn extract_zip_with_fallback(
    zip_path: &Path,
    preferred_dir: &Path,
    fallback_dir: &Path,
    targets: &[&str],
) -> Result<PathBuf, String> {
    let (target_dir, used_fallback) = choose_writable_target_dir(preferred_dir, fallback_dir);
    match extract_exes_from_zip(zip_path, &target_dir, targets) {
        Ok(_) => Ok(target_dir),
        Err(first_err) if !used_fallback => {
            let _ = std::fs::create_dir_all(fallback_dir);
            extract_exes_from_zip(zip_path, fallback_dir, targets).map_err(|e| {
                format!(
                    "Failed extracting to {} ({first_err}) and fallback {} ({e})",
                    target_dir.display(),
                    fallback_dir.display()
                )
            })?;
            Ok(fallback_dir.to_path_buf())
        }
        Err(e) => Err(e),
    }
}

pub async fn install_or_update_engine(
    app: &AppHandle,
    state: &AppState,
    engine: &str,
) -> Result<String, String> {
    let _ = std::fs::create_dir_all(&state.bin_dir);
    let tmp_dir = state.data_dir.join("tmp");
    let _ = std::fs::create_dir_all(&tmp_dir);
    let preferred_dir = preferred_tools_dir(engine);

    match engine {
        "yt-dlp" => {
            emit_progress(app, "yt-dlp", "downloading", 5.0, "Fetching latest yt-dlp.exe from GitHub...");
            let url = "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe";
            let tmp_file = tmp_dir.join("yt-dlp.exe.part");
            download_file_with_progress(app, "yt-dlp", url, &tmp_file).await?;
            let final_path = install_single_file_with_fallback(
                &tmp_file,
                &preferred_dir,
                &state.bin_dir,
                "yt-dlp.exe",
            )?;
            let _ = std::fs::remove_file(&tmp_file);
            emit_progress(
                app,
                "yt-dlp",
                "done",
                100.0,
                &format!("yt-dlp installed to {}", final_path.display()),
            );
            Ok(final_path.to_string_lossy().to_string())
        }
        "ffmpeg" => {
            emit_progress(app, "ffmpeg", "downloading", 5.0, "Fetching Windows FFmpeg essentials build...");
            let url = "https://www.gyan.dev/ffmpeg/builds/ffmpeg-release-essentials.zip";
            let zip_file = tmp_dir.join("ffmpeg-essentials.zip");
            download_file_with_progress(app, "ffmpeg", url, &zip_file).await?;
            emit_progress(app, "ffmpeg", "extracting", 92.0, "Extracting ffmpeg.exe & ffprobe.exe...");
            let bin_dir = state.bin_dir.clone();
            let pref = preferred_dir.clone();
            let zip_clone = zip_file.clone();
            let installed_dir = tokio::task::spawn_blocking(move || {
                extract_zip_with_fallback(&zip_clone, &pref, &bin_dir, &["ffmpeg.exe", "ffprobe.exe"])
            })
            .await
            .map_err(|e| format!("Extract task error: {e}"))??;
            let _ = std::fs::remove_file(&zip_file);
            let final_ff = installed_dir.join("ffmpeg.exe");
            emit_progress(
                app,
                "ffmpeg",
                "done",
                100.0,
                &format!("FFmpeg & FFprobe installed to {}", installed_dir.display()),
            );
            Ok(final_ff.to_string_lossy().to_string())
        }
        "aria2c" => {
            emit_progress(app, "aria2c", "downloading", 5.0, "Fetching latest aria2c Windows release...");
            // Query GitHub API for latest aria2 release zip asset
            let client = reqwest::Client::builder()
                .user_agent("StreamForge/1.0")
                .build()
                .map_err(|e| format!("HTTP error: {e}"))?;
            let release: serde_json::Value = client
                .get("https://api.github.com/repos/aria2/aria2/releases/latest")
                .send()
                .await
                .map_err(|e| format!("GitHub API error: {e}"))?
                .json()
                .await
                .map_err(|e| format!("JSON parse error: {e}"))?;

            let asset_url = release["assets"]
                .as_array()
                .and_then(|arr| {
                    arr.iter().find_map(|a| {
                        let name = a["name"].as_str()?;
                        if name.contains("win-64bit") && name.ends_with(".zip") {
                            a["browser_download_url"].as_str().map(|s| s.to_string())
                        } else {
                            None
                        }
                    })
                })
                .unwrap_or_else(|| {
                    "https://github.com/aria2/aria2/releases/download/release-1.37.0/aria2-1.37.0-win-64bit-build1.zip".to_string()
                });

            let zip_file = tmp_dir.join("aria2.zip");
            download_file_with_progress(app, "aria2c", &asset_url, &zip_file).await?;
            emit_progress(app, "aria2c", "extracting", 92.0, "Extracting aria2c.exe...");
            let bin_dir = state.bin_dir.clone();
            let pref = preferred_dir.clone();
            let zip_clone = zip_file.clone();
            let installed_dir = tokio::task::spawn_blocking(move || {
                extract_zip_with_fallback(&zip_clone, &pref, &bin_dir, &["aria2c.exe"])
            })
            .await
            .map_err(|e| format!("Extract task error: {e}"))??;
            let _ = std::fs::remove_file(&zip_file);
            let final_ar = installed_dir.join("aria2c.exe");
            emit_progress(
                app,
                "aria2c",
                "done",
                100.0,
                &format!("aria2c installed to {}", installed_dir.display()),
            );
            Ok(final_ar.to_string_lossy().to_string())
        }
        other => Err(format!("Unknown engine: {other}")),
    }
}

/// Automatically ensures core engines (yt-dlp & ffmpeg) exist on startup by downloading any
/// missing binary into C:\Tools\... (falling back to StreamForge's bin folder on error).
pub async fn ensure_core_engines_on_startup(app: &AppHandle, state: &AppState) -> bool {
    let status = get_engines_status(state).await;
    let mut installed_any = false;

    if !status.ytdlp.installed {
        if install_or_update_engine(app, state, "yt-dlp").await.is_ok() {
            installed_any = true;
        }
    }
    if !status.ffmpeg.installed {
        if install_or_update_engine(app, state, "ffmpeg").await.is_ok() {
            installed_any = true;
        }
    }

    if installed_any {
        let updated = get_engines_status(state).await;
        let _ = app.emit("engines-status-updated", updated);
    }
    installed_any
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_tools_candidates_for_core_engines() {
        let yt = tools_candidates_for("yt-dlp");
        assert!(yt.contains(&PathBuf::from(r"C:\Tools\yt-dlp\yt-dlp.exe")));
        let ff = tools_candidates_for("ffmpeg");
        assert!(ff.contains(&PathBuf::from(r"C:\Tools\ffmpeg\bin\ffmpeg.exe")));
        assert!(ff.contains(&PathBuf::from(r"C:\Tools\ffmpeg\ffmpeg.exe")));
    }

    #[test]
    fn falls_back_when_preferred_dir_not_writable() {
        let tmp_fallback = std::env::temp_dir().join("sf_test_fallback_bin");
        // Null byte / invalid Windows drive path cannot be created
        let impossible = Path::new(r"\\?\INVALID_NONEXISTENT_DEVICE_SF\Tools\yt-dlp");
        let (chosen, used_fb) = choose_writable_target_dir(impossible, &tmp_fallback);
        assert!(used_fb);
        assert_eq!(chosen, tmp_fallback);
        let _ = std::fs::remove_dir_all(&tmp_fallback);
    }
}
