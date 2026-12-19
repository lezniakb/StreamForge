use crate::encoder::enqueue_encode_internal;
use crate::engines::{detect_js_runtimes, make_hidden_command, resolve_binary};
use crate::models::{
    AnalyzedMedia, AuthConfig, AuthSource, DownloadRequest, DownloadStatus, DownloadTask,
    EncodeRequest, MediaFormat, PlaylistEntry, SubtitleTrack,
};
use crate::state::{AppState, ControlSignal, ProcessControl};
use crate::system::{check_post_queue_action, send_notification};
use regex::Regex;
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::Arc;
use tauri::{AppHandle, Emitter};
use tokio::io::{AsyncBufReadExt, AsyncRead, BufReader};
use tokio::sync::watch;

async fn pump_lines_lossy<R: AsyncRead + Unpin>(
    reader: R,
    tx: tokio::sync::mpsc::UnboundedSender<String>,
) {
    let mut buf_reader = BufReader::new(reader);
    let mut buf = Vec::with_capacity(512);
    loop {
        buf.clear();
        match buf_reader.read_until(b'\n', &mut buf).await {
            Ok(0) => break,
            Ok(_) => {
                let text = String::from_utf8_lossy(&buf);
                for segment in text.split('\r') {
                    let s = segment.trim_end_matches('\n');
                    if !s.is_empty() {
                        let _ = tx.send(s.to_string());
                    }
                }
            }
            Err(_) => break,
        }
    }
}

pub fn kill_process_tree(pid: u32) {
    #[cfg(target_os = "windows")]
    {
        let mut cmd = std::process::Command::new("taskkill");
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(crate::engines::CREATE_NO_WINDOW);
        let _ = cmd.args(["/PID", &pid.to_string(), "/T", "/F"]).output();
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = std::process::Command::new("kill")
            .args(["-TERM", &pid.to_string()])
            .output();
    }
}

pub fn apply_auth_args(args: &mut Vec<String>, auth: &AuthConfig, state: &AppState) {
    match auth.source {
        AuthSource::None => {}
        AuthSource::BrowserCookies => {
            let browser = auth.browser.trim();
            if !browser.is_empty() {
                let spec = match &auth.browser_profile {
                    Some(p) if !p.trim().is_empty() => format!("{}:{}", browser, p.trim()),
                    _ => browser.to_string(),
                };
                args.push("--cookies-from-browser".to_string());
                args.push(spec);
            }
        }
        AuthSource::WebViewSession => {
            if state.webview_cookies_path.exists() {
                args.push("--cookies".to_string());
                args.push(state.webview_cookies_path.to_string_lossy().to_string());
            }
        }
        AuthSource::CookieFile => {
            if let Some(ref file) = auth.cookie_file {
                if !file.trim().is_empty() {
                    args.push("--cookies".to_string());
                    args.push(file.trim().to_string());
                }
            }
        }
    }

    for (k, v) in &auth.headers {
        if k.eq_ignore_ascii_case("user-agent") {
            args.push("--user-agent".to_string());
            args.push(v.clone());
        } else if !k.eq_ignore_ascii_case("cookie") && !v.trim().is_empty() {
            args.push("--add-header".to_string());
            args.push(format!("{}: {}", k, v));
        }
    }
}

pub fn apply_js_runtime_args(args: &mut Vec<String>, state: &AppState) {
    let runtimes = detect_js_runtimes(&state.bin_dir);
    for (name, path) in runtimes {
        args.push("--js-runtimes".to_string());
        args.push(format!("{}:{}", name, path.to_string_lossy()));
    }
}

fn is_youtube_url(url: &str) -> bool {
    let lower = url.to_lowercase();
    lower.contains("youtube.com") || lower.contains("youtu.be")
}

/// Extracts an 11-character YouTube video ID from standard watch, short, shorts, live, or embed URLs.
fn extract_youtube_video_id(raw_url: &str) -> Option<String> {
    let parsed = url::Url::parse(raw_url.trim()).ok()?;
    let host = parsed.host_str()?.to_lowercase();

    if host == "youtu.be" || host.ends_with(".youtu.be") {
        let seg = parsed.path_segments()?.next()?;
        if seg.len() == 11 {
            return Some(seg.to_string());
        }
        return None;
    }

    if host == "youtube.com" || host.ends_with(".youtube.com") {
        if let Some((_, v)) = parsed.query_pairs().find(|(k, _)| k == "v") {
            let id = v.trim();
            if id.len() == 11 {
                return Some(id.to_string());
            }
        }
        let segs: Vec<&str> = parsed.path_segments()?.collect();
        if segs.len() >= 2 && matches!(segs[0], "shorts" | "embed" | "live" | "v") {
            if segs[1].len() == 11 {
                return Some(segs[1].to_string());
            }
        }
    }
    None
}

/// Fetches the creator's original, untranslated YouTube title using the unauthenticated oEmbed endpoint
/// (immune to browser cookie / Google account language auto-translation).
async fn fetch_youtube_original_title(raw_url: &str) -> Option<String> {
    let video_id = extract_youtube_video_id(raw_url)?;
    let endpoint = format!(
        "https://www.youtube.com/oembed?url=https://www.youtube.com/watch?v={video_id}&format=json"
    );
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(4))
        .user_agent("StreamForge/1.0")
        .build()
        .ok()?;
    let resp = client.get(endpoint).send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let val: serde_json::Value = resp.json().await.ok()?;
    let title = val.get("title")?.as_str()?.trim();
    if title.is_empty() {
        None
    } else {
        Some(title.to_string())
    }
}

/// Sanitizes a title for safe Windows filenames and escapes `%` as `%%` for yt-dlp output templates.
fn sanitize_title_for_ytdlp_template(title: &str) -> String {
    let mut cleaned = String::with_capacity(title.len());
    for ch in title.chars() {
        if ch.is_control() {
            continue;
        }
        match ch {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => cleaned.push(' '),
            '%' => cleaned.push_str("%%"),
            _ => cleaned.push(ch),
        }
    }
    // Collapse consecutive spaces and strip Windows-disallowed trailing dots/spaces
    let collapsed = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    let trimmed = collapsed.trim_end_matches(|c| c == '.' || c == ' ');
    let truncated: String = trimmed.chars().take(150).collect();
    let final_str = truncated.trim_end_matches(|c| c == '.' || c == ' ').to_string();
    if final_str.is_empty() {
        "video".to_string()
    } else {
        final_str
    }
}

fn resolve_effective_format(format_selector: &str, container_ext: &Option<String>) -> String {
    let ext = container_ext
        .as_deref()
        .map(|s| s.trim().to_lowercase())
        .unwrap_or_default();
    let is_audio_ext = ["mp3", "m4a", "opus", "flac", "wav"].contains(&ext.as_str());
    let sel = format_selector.trim();

    if is_audio_ext {
        // Never download giant video streams when user asked for an audio-only container!
        let is_video_or_default = sel.is_empty()
            || sel.starts_with("bv")
            || sel == "ba/b"
            || sel == "bestaudio/best";
        if is_video_or_default {
            return match ext.as_str() {
                "m4a" => "ba[ext=m4a]/ba/b".to_string(),
                "opus" => "ba[acodec^=opus]/ba/b".to_string(),
                _ => "ba/b".to_string(),
            };
        }
    }

    sel.to_string()
}

pub async fn analyze_url(
    state: &AppState,
    url: &str,
    auth: &AuthConfig,
) -> Result<AnalyzedMedia, String> {
    let settings = state.settings.read().await.clone();
    let (yt_opt, _) = resolve_binary("yt-dlp", &settings.custom_ytdlp_path, &state.bin_dir);
    let yt_path = yt_opt.ok_or_else(|| {
        "yt-dlp is not installed. Go to Settings -> Engines and click Install yt-dlp.".to_string()
    })?;

    let mut args = vec![
        "--dump-single-json".to_string(),
        "--no-warnings".to_string(),
        "--flat-playlist".to_string(),
        "--ignore-errors".to_string(),
        "--force-ipv4".to_string(),
        "--socket-timeout".to_string(),
        "15".to_string(),
    ];
    if is_youtube_url(url) {
        args.push("--extractor-args".to_string());
        args.push("youtube:skip=hls,translated_subs".to_string());
    }
    apply_js_runtime_args(&mut args, state);
    apply_auth_args(&mut args, auth, state);
    args.push(url.trim().to_string());

    let output = tokio::time::timeout(
        std::time::Duration::from_secs(45),
        make_hidden_command(yt_path.to_string_lossy().as_ref())
            .args(&args)
            .output(),
    )
    .await
    .map_err(|_| "Timed out while analyzing URL (45s).".to_string())?
    .map_err(|e| format!("Failed to launch yt-dlp: {e}"))?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    // yt-dlp may output multiple JSON lines on some extractors; parse the first valid JSON object
    let json_line = stdout
        .lines()
        .find(|l| l.trim().starts_with('{'))
        .ok_or_else(|| {
            let err_msg = stderr.trim();
            if err_msg.is_empty() {
                "Could not extract video info from this URL.".to_string()
            } else {
                format!("Analysis failed: {err_msg}")
            }
        })?;

    let val: serde_json::Value =
        serde_json::from_str(json_line).map_err(|e| format!("Invalid metadata JSON: {e}"))?;

    let is_playlist = val.get("_type").and_then(|v| v.as_str()) == Some("playlist")
        && val
            .get("entries")
            .and_then(|v| v.as_array())
            .map(|a| !a.is_empty())
            .unwrap_or(false);

    let mut title = val
        .get("title")
        .and_then(|v| v.as_str())
        .unwrap_or("Untitled Video")
        .to_string();
    if !is_playlist && is_youtube_url(url) {
        if let Some(orig) = fetch_youtube_original_title(url).await {
            title = orig;
        }
    }
    let uploader = val
        .get("uploader")
        .or_else(|| val.get("channel"))
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let duration = val.get("duration").and_then(|v| v.as_f64());
    let thumbnail = val
        .get("thumbnail")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .or_else(|| {
            val.get("thumbnails")
                .and_then(|t| t.as_array())
                .and_then(|arr| arr.last())
                .and_then(|item| item.get("url"))
                .and_then(|u| u.as_str())
                .map(|s| s.to_string())
        });
    let extractor = val
        .get("extractor_key")
        .or_else(|| val.get("extractor"))
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());

    let mut entries = Vec::new();
    if is_playlist {
        if let Some(arr) = val.get("entries").and_then(|v| v.as_array()) {
            for (idx, item) in arr.iter().enumerate() {
                if item.is_null() {
                    continue;
                }
                let entry_url = item
                    .get("url")
                    .or_else(|| item.get("webpage_url"))
                    .and_then(|v| v.as_str())
                    .map(|u| {
                        if u.starts_with("http") {
                            u.to_string()
                        } else if let Some(id) = item.get("id").and_then(|i| i.as_str()) {
                            format!("https://www.youtube.com/watch?v={id}")
                        } else {
                            u.to_string()
                        }
                    })
                    .unwrap_or_default();

                if entry_url.is_empty() {
                    continue;
                }

                let entry_thumb = item
                    .get("thumbnail")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string())
                    .or_else(|| {
                        item.get("thumbnails")
                            .and_then(|t| t.as_array())
                            .and_then(|a| a.first())
                            .and_then(|x| x.get("url"))
                            .and_then(|u| u.as_str())
                            .map(|s| s.to_string())
                    });

                let title_str = item
                    .get("title")
                    .and_then(|v| v.as_str())
                    .unwrap_or("Untitled")
                    .to_string();
                if title_str == "[Deleted video]"
                    || title_str == "[Private video]"
                    || title_str == "[Unavailable video]"
                {
                    continue;
                }

                entries.push(PlaylistEntry {
                    id: item
                        .get("id")
                        .and_then(|v| v.as_str())
                        .map(|s| s.to_string())
                        .unwrap_or_else(|| format!("item-{}", idx + 1)),
                    title: title_str,
                    url: entry_url,
                    duration: item.get("duration").and_then(|v| v.as_f64()),
                    thumbnail: entry_thumb,
                    uploader: item
                        .get("uploader")
                        .or_else(|| item.get("channel"))
                        .and_then(|v| v.as_str())
                        .map(|s| s.to_string()),
                });
            }
        }
    }

    let mut formats = Vec::new();
    if let Some(arr) = val.get("formats").and_then(|v| v.as_array()) {
        for f in arr {
            let format_id = f
                .get("format_id")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            if format_id.is_empty() {
                continue;
            }
            let ext = f
                .get("ext")
                .and_then(|v| v.as_str())
                .unwrap_or("mp4")
                .to_string();
            // Skip storyboards / mhtml
            if ext == "mhtml" || format_id.starts_with("sb") {
                continue;
            }
            let vcodec = f
                .get("vcodec")
                .and_then(|v| v.as_str())
                .unwrap_or("none")
                .to_string();
            let acodec = f
                .get("acodec")
                .and_then(|v| v.as_str())
                .unwrap_or("none")
                .to_string();
            let has_video = vcodec != "none" && !vcodec.is_empty();
            let has_audio = acodec != "none" && !acodec.is_empty();
            let width = f.get("width").and_then(|v| v.as_u64()).map(|v| v as u32);
            let height = f.get("height").and_then(|v| v.as_u64()).map(|v| v as u32);
            let fps = f.get("fps").and_then(|v| v.as_f64());
            let resolution = match (width, height) {
                (Some(w), Some(h)) => format!("{w}x{h}"),
                _ => f
                    .get("resolution")
                    .and_then(|v| v.as_str())
                    .unwrap_or(if has_video { "video" } else { "audio only" })
                    .to_string(),
            };
            let filesize = f
                .get("filesize")
                .or_else(|| f.get("filesize_approx"))
                .and_then(|v| v.as_u64());
            let tbr = f
                .get("tbr")
                .or_else(|| f.get("vbr"))
                .or_else(|| f.get("abr"))
                .and_then(|v| v.as_f64());
            let protocol = f
                .get("protocol")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());
            let format_note = f
                .get("format_note")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());

            formats.push(MediaFormat {
                format_id,
                ext,
                resolution,
                width,
                height,
                fps,
                vcodec,
                acodec,
                filesize,
                tbr,
                protocol,
                format_note,
                has_video,
                has_audio,
            });
        }
    }

    // Sort formats: highest resolution & bitrate first
    formats.sort_by(|a, b| {
        let ha = a.height.unwrap_or(0);
        let hb = b.height.unwrap_or(0);
        hb.cmp(&ha).then_with(|| {
            b.tbr
                .unwrap_or(0.0)
                .partial_cmp(&a.tbr.unwrap_or(0.0))
                .unwrap_or(std::cmp::Ordering::Equal)
        })
    });

    // Extract subtitles (manual + automatic)
    let mut subtitles = Vec::new();
    for (field, is_auto) in [("subtitles", false), ("automatic_captions", true)] {
        if let Some(obj) = val.get(field).and_then(|v| v.as_object()) {
            for (lang, list) in obj {
                let mut exts = Vec::new();
                let mut name = lang.clone();
                if let Some(arr) = list.as_array() {
                    for sub in arr {
                        if let Some(ext) = sub.get("ext").and_then(|e| e.as_str()) {
                            if !exts.contains(&ext.to_string()) {
                                exts.push(ext.to_string());
                            }
                        }
                        if let Some(n) = sub.get("name").and_then(|n| n.as_str()) {
                            name = n.to_string();
                        }
                    }
                }
                subtitles.push(SubtitleTrack {
                    lang: lang.clone(),
                    name,
                    is_auto,
                    exts,
                });
            }
        }
    }

    Ok(AnalyzedMedia {
        url: url.trim().to_string(),
        is_playlist,
        title,
        uploader,
        duration,
        thumbnail,
        extractor,
        formats,
        subtitles,
        entries,
    })
}

pub async fn enqueue_downloads(
    app: &AppHandle,
    state: &Arc<AppState>,
    requests: Vec<DownloadRequest>,
) -> Vec<DownloadTask> {
    let mut created = Vec::new();
    {
        let mut queue = state.downloads.write().await;
        for req in requests {
            let _ = std::fs::create_dir_all(&req.output_dir);
            let task = DownloadTask {
                id: uuid::Uuid::new_v4().to_string(),
                url: req.url,
                title: if req.title.trim().is_empty() {
                    "Video Download".to_string()
                } else {
                    req.title
                },
                thumbnail: req.thumbnail,
                format_selector: req.format_selector,
                format_label: req.format_label,
                container_ext: req.container_ext,
                output_dir: req.output_dir,
                output_file: None,
                status: DownloadStatus::Queued,
                progress: 0.0,
                downloaded_bytes: 0,
                total_bytes: None,
                speed_bps: 0,
                eta_seconds: None,
                fragment_info: None,
                error: None,
                logs: vec![],
                auth: req.auth,
                embed_thumbnail: req.embed_thumbnail,
                embed_metadata: req.embed_metadata,
                embed_chapters: req.embed_chapters,
                download_subtitles: req.download_subtitles,
                embed_subtitles: req.embed_subtitles,
                subtitle_langs: req.subtitle_langs,
                subtitle_format: req.subtitle_format,
                auto_encode: req.auto_encode,
                encode_config: req.encode_config,
                linked_encode_id: None,
                created_at: chrono::Utc::now().to_rfc3339(),
                priority: 0,
            };
            created.push(task.clone());
            queue.push(task);
        }
    }

    // Reset post-action guard whenever new work is added
    *state.post_action_triggered.lock().await = false;

    state.persist_downloads().await;
    emit_queue_update(app, state).await;
    state.download_notify.notify_waiters();
    created
}

pub async fn emit_queue_update(app: &AppHandle, state: &AppState) {
    let snap = state.snapshot().await;
    let _ = app.emit("queue-updated", snap);
}

pub fn start_download_scheduler(app: AppHandle, state: Arc<AppState>) {
    tauri::async_runtime::spawn(async move {
        loop {
            let max_slots = state.settings.read().await.max_concurrent_downloads.max(1);
            let mut next_ids = Vec::new();
            {
                let mut queue = state.downloads.write().await;
                // Count ALL in-flight tasks (Fetching + Downloading + Merging) under the same lock
                // so concurrent launches can never overshoot max_concurrent_downloads.
                let in_flight = queue
                    .iter()
                    .filter(|t| {
                        matches!(
                            t.status,
                            DownloadStatus::Fetching
                                | DownloadStatus::Downloading
                                | DownloadStatus::Merging
                        )
                    })
                    .count();

                if in_flight < max_slots {
                    let slots_free = max_slots - in_flight;
                    let mut candidates: Vec<(usize, i32)> = queue
                        .iter()
                        .enumerate()
                        .filter(|(_, t)| t.status == DownloadStatus::Queued)
                        .map(|(i, t)| (i, t.priority))
                        .collect();
                    candidates.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

                    for (idx, _) in candidates.into_iter().take(slots_free) {
                        queue[idx].status = DownloadStatus::Fetching;
                        queue[idx].error = None;
                        queue[idx].progress = 0.0;
                        queue[idx].speed_bps = 0;
                        queue[idx].eta_seconds = None;
                        next_ids.push(queue[idx].id.clone());
                    }
                }
            }

            if !next_ids.is_empty() {
                emit_queue_update(&app, &state).await;
                for (slot_idx, task_id) in next_ids.into_iter().enumerate() {
                    let app_c = app.clone();
                    let state_c = state.clone();
                    tauri::async_runtime::spawn(async move {
                        // Gently stagger simultaneous launches to prevent yt-dlp cache lock contention
                        if slot_idx > 0 {
                            tokio::time::sleep(std::time::Duration::from_millis(
                                (slot_idx as u64) * 350,
                            ))
                            .await;
                        }
                        run_download_task(app_c, state_c, task_id).await;
                    });
                }
            }

            tokio::select! {
                _ = state.download_notify.notified() => {}
                _ = tokio::time::sleep(std::time::Duration::from_secs(1)) => {}
            }
        }
    });
}

fn parse_size_unit(val: f64, unit: &str) -> u64 {
    match unit.to_lowercase().as_str() {
        "b" => val as u64,
        "k" | "kb" | "kib" => (val * 1024.0) as u64,
        "m" | "mb" | "mib" => (val * 1024.0 * 1024.0) as u64,
        "g" | "gb" | "gib" => (val * 1024.0 * 1024.0 * 1024.0) as u64,
        _ => val as u64,
    }
}

async fn run_download_task(app: AppHandle, state: Arc<AppState>, task_id: String) {
    let task_opt = {
        let queue = state.downloads.read().await;
        queue.iter().find(|t| t.id == task_id).cloned()
    };
    let Some(task) = task_opt else { return };

    let settings = state.settings.read().await.clone();
    let (yt_opt, _) = resolve_binary("yt-dlp", &settings.custom_ytdlp_path, &state.bin_dir);
    let Some(yt_path) = yt_opt else {
        set_task_error(
            &app,
            &state,
            &task_id,
            "yt-dlp binary not found. Install it from Settings -> Engines.",
        )
        .await;
        return;
    };

    let (ff_opt, _) = resolve_binary("ffmpeg", &settings.custom_ffmpeg_path, &state.bin_dir);
    let (ar_opt, _) = resolve_binary("aria2c", &settings.custom_aria2c_path, &state.bin_dir);

    let _ = std::fs::create_dir_all(&task.output_dir);
    let tmp_dir = state.data_dir.join("tmp");
    let _ = std::fs::create_dir_all(&tmp_dir);
    let filepath_out = tmp_dir.join(format!("sf_file_{}.txt", task_id));
    let effective_fmt = resolve_effective_format(&task.format_selector, &task.container_ext);

    // Resolve the creator's original untranslated title for YouTube videos (unaffected by cookies.txt UI language)
    let original_yt_title = if is_youtube_url(&task.url) {
        fetch_youtube_original_title(&task.url).await
    } else {
        None
    };

    if let Some(ref orig_title) = original_yt_title {
        {
            let mut q = state.downloads.write().await;
            if let Some(t) = q.iter_mut().find(|x| x.id == task_id) {
                t.title = orig_title.clone();
            }
        }
        emit_queue_update(&app, &state).await;
    }

    let mut captured_file: Option<String> = None;
    let mut last_error_line: Option<String> = None;
    let mut final_signal = ControlSignal::Running;
    let mut succeeded = false;

    for attempt in 1..=2u8 {
        let _ = std::fs::remove_file(&filepath_out);

        let mut args: Vec<String> = vec![
            "--newline".to_string(),
            "--progress".to_string(),
            if attempt == 1 {
                "--continue".to_string()
            } else {
                "--no-continue".to_string()
            },
            "--no-playlist".to_string(),
            "--windows-filenames".to_string(),
            "--no-mtime".to_string(),
            "--force-ipv4".to_string(),
            "--socket-timeout".to_string(),
            "15".to_string(),
            "--retries".to_string(),
            "6".to_string(),
            "--fragment-retries".to_string(),
            "6".to_string(),
            "--extractor-retries".to_string(),
            "3".to_string(),
            "--retry-sleep".to_string(),
            "http:2".to_string(),
            "--progress-template".to_string(),
            "download:SF_PROG|%(progress.status)s|%(progress.downloaded_bytes)s|%(progress.total_bytes)s|%(progress.total_bytes_estimate)s|%(progress.speed)s|%(progress.eta)s|%(progress.fragment_index)s|%(progress.fragment_count)s".to_string(),
            "--print-to-file".to_string(),
            "after_move:%(filepath)s".to_string(),
            filepath_out.to_string_lossy().to_string(),
            "--concurrent-fragments".to_string(),
            settings.concurrent_fragments.max(1).to_string(),
        ];

        if is_youtube_url(&task.url) {
            args.push("--extractor-args".to_string());
            args.push("youtube:skip=hls,translated_subs".to_string());
        }

        apply_js_runtime_args(&mut args, &state);

        if let Some(ref ff) = ff_opt {
            if let Some(dir) = ff.parent() {
                args.push("--ffmpeg-location".to_string());
                args.push(dir.to_string_lossy().to_string());
            }
        }

        if !effective_fmt.is_empty() {
            args.push("-f".to_string());
            args.push(effective_fmt.clone());
        }

        if let Some(ref ext) = task.container_ext {
            let ext_clean = ext.trim().to_lowercase();
            if ["mp4", "mkv", "webm", "mov", "avi", "flv"].contains(&ext_clean.as_str()) {
                args.push("--merge-output-format".to_string());
                args.push(ext_clean);
            } else if ["mp3", "m4a", "opus", "flac", "wav"].contains(&ext_clean.as_str()) {
                args.push("-x".to_string());
                args.push("--audio-format".to_string());
                args.push(ext_clean);
                args.push("--audio-quality".to_string());
                args.push("0".to_string());
            }
        }

        // Use aria2c for high-speed multi-connection HTTP/HTTPS downloads on non-YouTube hosts.
        // (YouTube native downloader is faster and avoids 403 throttling caused by 16-connection aria2c bursts.)
        let mut extra_path_dirs: Vec<PathBuf> = vec![state.bin_dir.clone()];
        if settings.use_aria2c && !is_youtube_url(&task.url) {
            if let Some(ref ar_path) = ar_opt {
                if let Some(parent) = ar_path.parent() {
                    extra_path_dirs.push(parent.to_path_buf());
                }
                append_aria2c_downloader_args(
                    &mut args,
                    settings.aria2c_connections,
                    settings.speed_limit_kbps,
                );
            }
        }

        if settings.speed_limit_kbps > 0 {
            args.push("--limit-rate".to_string());
            args.push(format!("{}K", settings.speed_limit_kbps));
        }

        if task.embed_metadata {
            args.push("--embed-metadata".to_string());
            if let Some(ref orig_title) = original_yt_title {
                let escaped_repl = orig_title.replace('\\', r"\\");
                args.push("--replace-in-metadata".to_string());
                args.push("title".to_string());
                args.push("(?s).*".to_string());
                args.push(escaped_repl);
            }
        }
        if task.embed_chapters {
            args.push("--embed-chapters".to_string());
        }
        if task.embed_thumbnail {
            args.push("--embed-thumbnail".to_string());
        }
        if task.download_subtitles {
            args.push("--write-subs".to_string());
            args.push("--write-auto-subs".to_string());
            if !task.subtitle_langs.trim().is_empty() {
                args.push("--sub-langs".to_string());
                args.push(task.subtitle_langs.clone());
            }
            if !task.subtitle_format.trim().is_empty() {
                args.push("--convert-subs".to_string());
                args.push(task.subtitle_format.clone());
            }
            if task.embed_subtitles {
                args.push("--embed-subs".to_string());
            }
        }

        apply_auth_args(&mut args, &task.auth, &state);

        let filename_tmpl = match &original_yt_title {
            Some(orig) => format!("{} [%(id)s].%(ext)s", sanitize_title_for_ytdlp_template(orig)),
            None => "%(title).160B [%(id)s].%(ext)s".to_string(),
        };
        let out_tmpl = PathBuf::from(&task.output_dir)
            .join(filename_tmpl)
            .to_string_lossy()
            .to_string();
        args.push("-o".to_string());
        args.push(out_tmpl);
        args.push(task.url.clone());

        let mut cmd = make_hidden_command(yt_path.to_string_lossy().as_ref());
        if let Ok(cur_path) = std::env::var("PATH") {
            let prefix = extra_path_dirs
                .iter()
                .map(|p| p.to_string_lossy().to_string())
                .collect::<Vec<_>>()
                .join(";");
            cmd.env("PATH", format!("{prefix};{cur_path}"));
        }

        let mut child = match cmd
            .args(&args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
        {
            Ok(c) => c,
            Err(e) => {
                set_task_error(&app, &state, &task_id, &format!("Failed to start yt-dlp: {e}")).await;
                return;
            }
        };

        let pid = child.id().unwrap_or(0);
        let (cancel_tx, mut cancel_rx) = watch::channel(ControlSignal::Running);
        {
            let mut procs = state.active_download_procs.lock().await;
            procs.insert(
                task_id.clone(),
                ProcessControl {
                    pid,
                    cancel_tx: cancel_tx.clone(),
                },
            );
        }

        let stdout = child.stdout.take();
        let stderr = child.stderr.take();

        let (line_tx, mut line_rx) = tokio::sync::mpsc::unbounded_channel::<String>();

        if let Some(out) = stdout {
            let tx = line_tx.clone();
            tokio::spawn(async move {
                pump_lines_lossy(out, tx).await;
            });
        }
        if let Some(err) = stderr {
            let tx = line_tx.clone();
            tokio::spawn(async move {
                pump_lines_lossy(err, tx).await;
            });
        }
        drop(line_tx);

        // Regex to parse aria2c summary progress lines: e.g. [#abc 12MiB/100MiB(12%) CN:16 DL:15MiB ETA:5s]
        let aria_re = Regex::new(
            r"([0-9.]+)([KMG]?i?B)/([0-9.]+)([KMG]?i?B)\((\d+)%\).*?DL:([0-9.]+)([KMG]?i?B)",
        )
        .ok();

        let mut last_emit = std::time::Instant::now();
        let mut stalled = false;
        let stall_timeout = std::time::Duration::from_secs(60);

        loop {
            tokio::select! {
                maybe_line = line_rx.recv() => {
                    let Some(line) = maybe_line else { break };
                    let trimmed = line.trim();
                    if trimmed.is_empty() { continue; }

                    if let Some(rest) = trimmed.strip_prefix("SF_FILE|") {
                        captured_file = Some(rest.trim().to_string());
                        let mut q = state.downloads.write().await;
                        if let Some(t) = q.iter_mut().find(|x| x.id == task_id) {
                            t.output_file = captured_file.clone();
                        }
                        continue;
                    }

                    if let Some(rest) = trimmed.strip_prefix("SF_TITLE|") {
                        let real_title = rest.trim();
                        if !real_title.is_empty() && real_title != "NA" {
                            let mut q = state.downloads.write().await;
                            if let Some(t) = q.iter_mut().find(|x| x.id == task_id) {
                                if t.title == "Video Download" || t.title.starts_with("http") {
                                    t.title = real_title.to_string();
                                }
                            }
                        }
                        continue;
                    }

                    if let Some(rest) = trimmed.strip_prefix("SF_PROG|") {
                        let parts: Vec<&str> = rest.split('|').collect();
                        if parts.len() >= 8 {
                            let status_str = parts[0];
                            let dl_bytes = parts[1].parse::<u64>().unwrap_or(0);
                            let tot_exact = parts[2].parse::<u64>().ok();
                            let tot_est = parts[3].parse::<u64>().ok();
                            let total = tot_exact.or(tot_est);
                            let speed = parts[4].parse::<f64>().unwrap_or(0.0).max(0.0) as u64;
                            let eta = parts[5].parse::<f64>().ok().map(|v| v.max(0.0) as u64);
                            let frag_idx = parts[6];
                            let frag_cnt = parts[7];

                            let pct = match total {
                                Some(tot) if tot > 0 => ((dl_bytes as f64 / tot as f64) * 100.0).clamp(0.0, 100.0),
                                _ => {
                                    if let (Ok(fi), Ok(fc)) = (frag_idx.parse::<f64>(), frag_cnt.parse::<f64>()) {
                                        if fc > 0.0 { ((fi / fc) * 100.0).clamp(0.0, 100.0) } else { 0.0 }
                                    } else {
                                        0.0
                                    }
                                }
                            };

                            let frag_info = if frag_idx != "NA" && frag_cnt != "NA" && !frag_cnt.is_empty() {
                                Some(format!("Frag {frag_idx}/{frag_cnt}"))
                            } else {
                                None
                            };

                            {
                                let mut q = state.downloads.write().await;
                                if let Some(t) = q.iter_mut().find(|x| x.id == task_id) {
                                    t.status = if status_str == "finished" {
                                        DownloadStatus::Merging
                                    } else {
                                        DownloadStatus::Downloading
                                    };
                                    t.downloaded_bytes = dl_bytes;
                                    t.total_bytes = total;
                                    t.speed_bps = speed;
                                    t.eta_seconds = eta;
                                    t.progress = pct;
                                    t.fragment_info = frag_info;
                                }
                            }

                            if status_str == "finished" || last_emit.elapsed().as_millis() >= 200 {
                                emit_queue_update(&app, &state).await;
                                last_emit = std::time::Instant::now();
                            }
                        }
                        continue;
                    }

                    // Check aria2c progress line
                    if let Some(ref re) = aria_re {
                        if let Some(caps) = re.captures(trimmed) {
                            let dl_v: f64 = caps[1].parse().unwrap_or(0.0);
                            let dl_b = parse_size_unit(dl_v, &caps[2]);
                            let tot_v: f64 = caps[3].parse().unwrap_or(0.0);
                            let tot_b = parse_size_unit(tot_v, &caps[4]);
                            let pct: f64 = caps[5].parse().unwrap_or(0.0);
                            let spd_v: f64 = caps[6].parse().unwrap_or(0.0);
                            let spd_b = parse_size_unit(spd_v, &caps[7]);

                            {
                                let mut q = state.downloads.write().await;
                                if let Some(t) = q.iter_mut().find(|x| x.id == task_id) {
                                    t.status = DownloadStatus::Downloading;
                                    t.downloaded_bytes = dl_b;
                                    t.total_bytes = Some(tot_b);
                                    t.progress = pct;
                                    t.speed_bps = spd_b;
                                }
                            }
                            if last_emit.elapsed().as_millis() >= 250 {
                                emit_queue_update(&app, &state).await;
                                last_emit = std::time::Instant::now();
                            }
                            continue;
                        }
                    }

                    // Detect merging / postprocessing phase
                    if trimmed.contains("[Merger]") || trimmed.contains("[ExtractAudio]") || trimmed.contains("[EmbedThumbnail]") || trimmed.contains("[Metadata]") {
                        {
                            let mut q = state.downloads.write().await;
                            if let Some(t) = q.iter_mut().find(|x| x.id == task_id) {
                                t.status = DownloadStatus::Merging;
                                t.speed_bps = 0;
                                t.progress = 99.0;
                            }
                        }
                        emit_queue_update(&app, &state).await;
                    }

                    if trimmed.starts_with("ERROR:") || trimmed.contains(": error:") {
                        last_error_line = Some(trimmed.to_string());
                    }

                    // Append to rolling task log (cap 120 lines)
                    {
                        let mut q = state.downloads.write().await;
                        if let Some(t) = q.iter_mut().find(|x| x.id == task_id) {
                            t.logs.push(trimmed.to_string());
                            if t.logs.len() > 120 {
                                t.logs.remove(0);
                            }
                        }
                    }
                }
                _ = cancel_rx.changed() => {
                    let sig = *cancel_rx.borrow();
                    if sig != ControlSignal::Running {
                        kill_process_tree(pid);
                        let _ = child.kill().await;
                        break;
                    }
                }
                _ = tokio::time::sleep(stall_timeout) => {
                    stalled = true;
                    last_error_line = Some("Download stalled (no activity for 60s).".to_string());
                    kill_process_tree(pid);
                    let _ = child.kill().await;
                    break;
                }
            }
        }

        let exit_status = child.wait().await;
        {
            let mut procs = state.active_download_procs.lock().await;
            procs.remove(&task_id);
        }

        final_signal = *cancel_rx.borrow();
        if final_signal != ControlSignal::Running {
            break;
        }

        succeeded = !stalled && exit_status.map(|s| s.success()).unwrap_or(false);
        if succeeded {
            break;
        }

        if attempt == 1 {
            {
                let mut q = state.downloads.write().await;
                if let Some(t) = q.iter_mut().find(|x| x.id == task_id) {
                    t.status = DownloadStatus::Fetching;
                    t.progress = 0.0;
                    t.speed_bps = 0;
                    t.logs.push(format!(
                        "[StreamForge] Attempt 1 failed ({}); retrying cleanly without partial file...",
                        last_error_line.as_deref().unwrap_or("unknown error")
                    ));
                }
            }
            emit_queue_update(&app, &state).await;
            tokio::time::sleep(std::time::Duration::from_secs(2)).await;
        }
    }

    if final_signal == ControlSignal::Pause {
        {
            let mut q = state.downloads.write().await;
            if let Some(t) = q.iter_mut().find(|x| x.id == task_id) {
                t.status = DownloadStatus::Paused;
                t.speed_bps = 0;
                t.eta_seconds = None;
            }
        }
        state.persist_downloads().await;
        emit_queue_update(&app, &state).await;
        state.download_notify.notify_waiters();
        return;
    }

    if final_signal == ControlSignal::Cancel {
        {
            let mut q = state.downloads.write().await;
            if let Some(t) = q.iter_mut().find(|x| x.id == task_id) {
                t.status = DownloadStatus::Cancelled;
                t.speed_bps = 0;
                t.eta_seconds = None;
            }
        }
        state.persist_downloads().await;
        emit_queue_update(&app, &state).await;
        state.download_notify.notify_waiters();
        return;
    }

    // Read UTF-8 final filepath written by --print-to-file
    if let Ok(content) = std::fs::read_to_string(&filepath_out) {
        if let Some(last_line) = content.lines().rev().find(|l| !l.trim().is_empty()) {
            captured_file = Some(last_line.trim().to_string());
        }
    }
    let _ = std::fs::remove_file(&filepath_out);

    if succeeded {
        let mut auto_encode_req: Option<EncodeRequest> = None;
        let mut finished_title = task.title.clone();

        {
            let mut q = state.downloads.write().await;
            if let Some(t) = q.iter_mut().find(|x| x.id == task_id) {
                t.status = DownloadStatus::Completed;
                t.progress = 100.0;
                t.speed_bps = 0;
                t.eta_seconds = Some(0);
                if let Some(ref f) = captured_file {
                    t.output_file = Some(f.clone());
                    if let Ok(meta) = std::fs::metadata(f) {
                        t.downloaded_bytes = meta.len();
                        t.total_bytes = Some(meta.len());
                    }
                }
                finished_title = t.title.clone();

                if t.auto_encode {
                    if let (Some(ref out_file), Some(ref enc_cfg)) = (&t.output_file, &t.encode_config) {
                        auto_encode_req = Some(EncodeRequest {
                            input_path: out_file.clone(),
                            output_dir: Some(t.output_dir.clone()),
                            output_filename: None,
                            config: enc_cfg.clone(),
                            source_download_id: Some(t.id.clone()),
                        });
                    }
                }
            }
        }

        if let Some(enc_req) = auto_encode_req {
            if let Ok(enc_task) = enqueue_encode_internal(&app, &state, enc_req).await {
                let mut q = state.downloads.write().await;
                if let Some(t) = q.iter_mut().find(|x| x.id == task_id) {
                    t.linked_encode_id = Some(enc_task.id);
                }
            }
            send_notification(
                &app,
                &state,
                "Download Complete — Re-encoding Started",
                &format!("{} finished downloading and was sent to the Encoding queue.", finished_title),
            )
            .await;
        } else {
            send_notification(
                &app,
                &state,
                "Download Complete",
                &format!("{} finished downloading.", finished_title),
            )
            .await;
        }
    } else {
        let msg = last_error_line
            .unwrap_or_else(|| "Download failed with non-zero exit code. Inspect logs for details.".to_string());
        set_task_error(&app, &state, &task_id, &msg).await;
        send_notification(
            &app,
            &state,
            "Download Failed",
            &format!("{}: {}", task.title, msg),
        )
        .await;
    }

    state.persist_downloads().await;
    emit_queue_update(&app, &state).await;
    state.download_notify.notify_waiters();
    check_post_queue_action(&app, &state).await;
}

async fn set_task_error(app: &AppHandle, state: &AppState, task_id: &str, msg: &str) {
    {
        let mut q = state.downloads.write().await;
        if let Some(t) = q.iter_mut().find(|x| x.id == task_id) {
            t.status = DownloadStatus::Error;
            t.error = Some(msg.to_string());
            t.speed_bps = 0;
            t.eta_seconds = None;
        }
    }
    state.persist_downloads().await;
    emit_queue_update(app, state).await;
    state.download_notify.notify_waiters();
}

pub async fn control_download(
    app: &AppHandle,
    state: &AppState,
    task_id: &str,
    action: &str,
) -> Result<(), String> {
    match action {
        "pause" => {
            if let Some(proc) = state.active_download_procs.lock().await.get(task_id).cloned() {
                let _ = proc.cancel_tx.send(ControlSignal::Pause);
            } else {
                let mut q = state.downloads.write().await;
                if let Some(t) = q.iter_mut().find(|x| x.id == task_id) {
                    if t.status == DownloadStatus::Queued {
                        t.status = DownloadStatus::Paused;
                    }
                }
            }
        }
        "resume" | "retry" => {
            {
                let mut q = state.downloads.write().await;
                if let Some(t) = q.iter_mut().find(|x| x.id == task_id) {
                    if matches!(
                        t.status,
                        DownloadStatus::Paused | DownloadStatus::Error | DownloadStatus::Cancelled
                    ) {
                        t.status = DownloadStatus::Queued;
                        t.error = None;
                    }
                }
            }
            *state.post_action_triggered.lock().await = false;
            state.download_notify.notify_waiters();
        }
        "cancel" => {
            if let Some(proc) = state.active_download_procs.lock().await.get(task_id).cloned() {
                let _ = proc.cancel_tx.send(ControlSignal::Cancel);
            } else {
                let mut q = state.downloads.write().await;
                if let Some(t) = q.iter_mut().find(|x| x.id == task_id) {
                    t.status = DownloadStatus::Cancelled;
                    t.speed_bps = 0;
                }
            }
        }
        "remove" => {
            if let Some(proc) = state.active_download_procs.lock().await.get(task_id).cloned() {
                let _ = proc.cancel_tx.send(ControlSignal::Cancel);
            }
            let mut q = state.downloads.write().await;
            q.retain(|x| x.id != task_id);
        }
        "priority_up" => {
            let mut q = state.downloads.write().await;
            if let Some(t) = q.iter_mut().find(|x| x.id == task_id) {
                t.priority += 1;
            }
        }
        "priority_down" => {
            let mut q = state.downloads.write().await;
            if let Some(t) = q.iter_mut().find(|x| x.id == task_id) {
                t.priority -= 1;
            }
        }
        _ => return Err(format!("Unknown action: {action}")),
    }

    state.persist_downloads().await;
    emit_queue_update(app, state).await;
    Ok(())
}

pub async fn pause_all_downloads(app: &AppHandle, state: &AppState) {
    let active: Vec<ProcessControl> = state
        .active_download_procs
        .lock()
        .await
        .values()
        .cloned()
        .collect();
    for proc in active {
        let _ = proc.cancel_tx.send(ControlSignal::Pause);
    }
    {
        let mut q = state.downloads.write().await;
        for t in q.iter_mut() {
            if t.status == DownloadStatus::Queued {
                t.status = DownloadStatus::Paused;
            }
        }
    }
    state.persist_downloads().await;
    emit_queue_update(app, state).await;
}

pub async fn resume_all_downloads(app: &AppHandle, state: &AppState) {
    {
        let mut q = state.downloads.write().await;
        for t in q.iter_mut() {
            if t.status == DownloadStatus::Paused {
                t.status = DownloadStatus::Queued;
            }
        }
    }
    *state.post_action_triggered.lock().await = false;
    state.persist_downloads().await;
    emit_queue_update(app, state).await;
    state.download_notify.notify_waiters();
}

/// Appends aria2c external downloader flags while keeping yt-dlp's native downloader
/// for segmented streaming protocols (`dash` covers `http_dash_segments`; `m3u8` covers
/// both `m3u8` and `m3u8_native` — `m3u8_native` is not a valid `--downloader` protocol key).
fn append_aria2c_downloader_args(args: &mut Vec<String>, connections: u32, speed_limit_kbps: u64) {
    let conns = connections.clamp(1, 16);
    let mut ar_args = format!(
        "aria2c:-x {conns} -s {conns} -k 1M --file-allocation=none --summary-interval=1"
    );
    if speed_limit_kbps > 0 {
        ar_args.push_str(&format!(" --max-download-limit={}K", speed_limit_kbps));
    }
    args.push("--downloader".to_string());
    args.push("aria2c".to_string());
    args.push("--downloader".to_string());
    args.push("dash,m3u8:native".to_string());
    args.push("--downloader-args".to_string());
    args.push(ar_args);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn pump_lines_lossy_survives_cp1250_polish_bytes() {
        // Simulates yt-dlp printing Polish cp1250 bytes (0xF1 = ń, 0x8C = Ś) followed by progress line
        let raw: &[u8] = b"\x8cwie\xe6 gwiazdeczko\r\nJest taki dzie\xf1\nSF_PROG|downloading|2048\n";
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        pump_lines_lossy(raw, tx).await;
        let mut lines = Vec::new();
        while let Some(l) = rx.recv().await {
            lines.push(l);
        }
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[2], "SF_PROG|downloading|2048");
    }

    #[test]
    fn resolves_audio_only_fast_selectors() {
        assert_eq!(
            resolve_effective_format("bv*+ba/b", &Some("m4a".into())),
            "ba[ext=m4a]/ba/b"
        );
        assert_eq!(
            resolve_effective_format("bv*+ba/b", &Some("mp3".into())),
            "ba/b"
        );
        assert_eq!(
            resolve_effective_format("ba/b", &Some("opus".into())),
            "ba[acodec^=opus]/ba/b"
        );
        assert_eq!(
            resolve_effective_format("bv*+ba/b", &Some("mp4".into())),
            "bv*+ba/b"
        );
    }

    #[test]
    fn extracts_youtube_video_ids_and_sanitizes_titles() {
        assert_eq!(
            extract_youtube_video_id("https://www.youtube.com/watch?v=0e3GPea1Tyg&t=10s").as_deref(),
            Some("0e3GPea1Tyg")
        );
        assert_eq!(
            extract_youtube_video_id("https://youtu.be/ZRtdQ81jPUQ?si=abc").as_deref(),
            Some("ZRtdQ81jPUQ")
        );
        assert_eq!(
            extract_youtube_video_id("https://www.youtube.com/shorts/dQw4w9WgXcQ").as_deref(),
            Some("dQw4w9WgXcQ")
        );
        assert_eq!(
            sanitize_title_for_ytdlp_template("100% Real: What? / Test..."),
            "100%% Real What Test"
        );
        assert_eq!(
            sanitize_title_for_ytdlp_template("YOASOBI「アイドル」 Official Music Video"),
            "YOASOBI「アイドル」 Official Music Video"
        );
    }

    #[test]
    fn builds_valid_aria2c_downloader_args() {
        let mut args = Vec::new();
        append_aria2c_downloader_args(&mut args, 16, 512);
        assert_eq!(
            args,
            vec![
                "--downloader",
                "aria2c",
                "--downloader",
                "dash,m3u8:native",
                "--downloader-args",
                "aria2c:-x 16 -s 16 -k 1M --file-allocation=none --summary-interval=1 --max-download-limit=512K",
            ]
        );
    }
}
