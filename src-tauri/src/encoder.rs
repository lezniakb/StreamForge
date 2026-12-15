use crate::downloader::{emit_queue_update, kill_process_tree};
use crate::engines::{make_hidden_command, resolve_binary, resolve_ffprobe};
use crate::models::{
    EncodeConfig, EncodeRequest, EncodeStatus, EncodeTask, GpuCapabilities, MediaProbeResult,
    ProbeStreamInfo,
};
use crate::state::{AppState, ControlSignal, ProcessControl};
use crate::system::{check_post_queue_action, send_notification};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use tauri::AppHandle;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::sync::watch;

fn parse_fps(raw: Option<&str>) -> Option<f64> {
    let s = raw?;
    if let Some((n, d)) = s.split_once('/') {
        let num: f64 = n.parse().ok()?;
        let den: f64 = d.parse().ok()?;
        if den > 0.0 {
            Some((num / den * 100.0).round() / 100.0)
        } else {
            None
        }
    } else {
        s.parse::<f64>().ok()
    }
}

pub async fn probe_media_file(state: &AppState, path: &str) -> Result<MediaProbeResult, String> {
    let settings = state.settings.read().await.clone();
    let (fp_opt, _) = resolve_ffprobe(&settings, &state.bin_dir);
    let fp_path = fp_opt.ok_or_else(|| {
        "ffprobe is not installed. Install FFmpeg from Settings -> Engines.".to_string()
    })?;

    let out = make_hidden_command(fp_path.to_string_lossy().as_ref())
        .args([
            "-v",
            "quiet",
            "-print_format",
            "json",
            "-show_format",
            "-show_streams",
            path,
        ])
        .output()
        .await
        .map_err(|e| format!("Failed to run ffprobe: {e}"))?;

    if !out.status.success() {
        return Err("ffprobe could not read this media file.".to_string());
    }

    let val: serde_json::Value =
        serde_json::from_slice(&out.stdout).map_err(|e| format!("Invalid ffprobe JSON: {e}"))?;

    let fmt = &val["format"];
    let duration_seconds = fmt["duration"]
        .as_str()
        .and_then(|s| s.parse::<f64>().ok())
        .unwrap_or(0.0);
    let size_bytes = fmt["size"]
        .as_str()
        .and_then(|s| s.parse::<u64>().ok())
        .or_else(|| std::fs::metadata(path).ok().map(|m| m.len()))
        .unwrap_or(0);
    let bitrate = fmt["bit_rate"]
        .as_str()
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(0);
    let format_name = fmt["format_long_name"]
        .as_str()
        .or_else(|| fmt["format_name"].as_str())
        .unwrap_or("Unknown")
        .to_string();

    let mut streams = Vec::new();
    if let Some(arr) = val["streams"].as_array() {
        for s in arr {
            let codec_type = s["codec_type"].as_str().unwrap_or("unknown").to_string();
            let codec_name = s["codec_name"].as_str().unwrap_or("unknown").to_string();
            let tags = &s["tags"];
            streams.push(ProbeStreamInfo {
                index: s["index"].as_u64().unwrap_or(0) as u32,
                codec_type,
                codec_name,
                width: s["width"].as_u64().map(|v| v as u32),
                height: s["height"].as_u64().map(|v| v as u32),
                fps: parse_fps(s["avg_frame_rate"].as_str())
                    .or_else(|| parse_fps(s["r_frame_rate"].as_str())),
                bitrate: s["bit_rate"].as_str().and_then(|v| v.parse::<u64>().ok()),
                channels: s["channels"].as_u64().map(|v| v as u32),
                sample_rate: s["sample_rate"].as_str().map(|v| v.to_string()),
                language: tags["language"].as_str().map(|v| v.to_string()),
                title: tags["title"].as_str().map(|v| v.to_string()),
                pix_fmt: s["pix_fmt"].as_str().map(|v| v.to_string()),
            });
        }
    }

    let filename = Path::new(path)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(path)
        .to_string();

    Ok(MediaProbeResult {
        path: path.to_string(),
        filename,
        format_name,
        duration_seconds,
        size_bytes,
        bitrate,
        streams,
    })
}

pub fn resolve_video_encoder(config: &EncodeConfig, gpu: &GpuCapabilities) -> String {
    let audio_only_containers = ["mp3", "m4a", "flac", "opus", "wav"];
    if audio_only_containers.contains(&config.container.as_str()) || config.video_codec == "none" {
        return "none".to_string();
    }
    if config.video_codec == "copy" {
        return "copy".to_string();
    }

    let hw = config.hw_accel.as_str();
    match config.video_codec.as_str() {
        "hevc" => {
            if (hw == "nvenc" || hw == "auto") && gpu.nvenc_hevc {
                "hevc_nvenc".to_string()
            } else if (hw == "amf" || hw == "auto") && gpu.amf_hevc {
                "hevc_amf".to_string()
            } else if (hw == "qsv" || hw == "auto") && gpu.qsv_hevc {
                "hevc_qsv".to_string()
            } else {
                "libx265".to_string()
            }
        }
        "h264" => {
            if (hw == "nvenc" || hw == "auto") && gpu.nvenc_h264 {
                "h264_nvenc".to_string()
            } else if (hw == "amf" || hw == "auto") && gpu.amf_h264 {
                "h264_amf".to_string()
            } else if (hw == "qsv" || hw == "auto") && gpu.qsv_h264 {
                "h264_qsv".to_string()
            } else {
                "libx264".to_string()
            }
        }
        "av1" => {
            if (hw == "nvenc" || hw == "auto") && gpu.nvenc_av1 {
                "av1_nvenc".to_string()
            } else if (hw == "amf" || hw == "auto") && gpu.amf_av1 {
                "av1_amf".to_string()
            } else if (hw == "qsv" || hw == "auto") && gpu.qsv_av1 {
                "av1_qsv".to_string()
            } else {
                "libsvtav1".to_string()
            }
        }
        "vp9" => "libvpx-vp9".to_string(),
        "prores" => "prores_ks".to_string(),
        _ => "libx264".to_string(),
    }
}

fn escape_ffmpeg_filter_path(path: &str) -> String {
    path.replace('\\', "/")
        .replace(':', "\\:")
        .replace('\'', "\\'")
}

fn split_shell_args(raw: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    let mut quote_char = '"';

    for c in raw.chars() {
        if in_quotes {
            if c == quote_char {
                in_quotes = false;
            } else {
                current.push(c);
            }
        } else if c == '"' || c == '\'' {
            in_quotes = true;
            quote_char = c;
        } else if c.is_whitespace() {
            if !current.is_empty() {
                args.push(std::mem::take(&mut current));
            }
        } else {
            current.push(c);
        }
    }
    if !current.is_empty() {
        args.push(current);
    }
    args
}

pub fn build_ffmpeg_args(
    input_path: &str,
    output_path: &str,
    config: &EncodeConfig,
    gpu: &GpuCapabilities,
    for_execution: bool,
) -> (Vec<String>, String) {
    let encoder = resolve_video_encoder(config, gpu);
    let mut args = vec!["-hide_banner".to_string(), "-y".to_string()];

    if for_execution {
        args.push("-loglevel".to_string());
        args.push("error".to_string());
        args.push("-progress".to_string());
        args.push("pipe:1".to_string());
        args.push("-nostats".to_string());
    }

    args.push("-i".to_string());
    args.push(input_path.to_string());

    let attach_ext_sub = config.subtitle_mode == "attach"
        && config
            .external_subtitle_path
            .as_deref()
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false);

    if attach_ext_sub {
        if let Some(ref sub_p) = config.external_subtitle_path {
            args.push("-i".to_string());
            args.push(sub_p.clone());
        }
    }

    // Stream mapping
    if encoder == "none" {
        args.push("-vn".to_string());
    } else {
        args.push("-map".to_string());
        args.push("0:v:0?".to_string());
        if config.audio_codec != "none" {
            args.push("-map".to_string());
            args.push("0:a?".to_string());
        }
        if config.subtitle_mode == "copy" {
            args.push("-map".to_string());
            args.push("0:s?".to_string());
        } else if attach_ext_sub {
            args.push("-map".to_string());
            args.push("1:0".to_string());
        }
    }

    // Video filters & encoding parameters
    if encoder != "none" {
        let mut vfilters: Vec<String> = Vec::new();
        match config.resolution.as_str() {
            "2160p" => vfilters.push("scale=-2:2160".to_string()),
            "1440p" => vfilters.push("scale=-2:1440".to_string()),
            "1080p" => vfilters.push("scale=-2:1080".to_string()),
            "720p" => vfilters.push("scale=-2:720".to_string()),
            "480p" => vfilters.push("scale=-2:480".to_string()),
            "custom" => {
                let w = config.custom_width.map(|v| v.to_string()).unwrap_or_else(|| "-2".to_string());
                let h = config.custom_height.map(|v| v.to_string()).unwrap_or_else(|| "-2".to_string());
                vfilters.push(format!("scale={w}:{h}"));
            }
            _ => {}
        }

        if config.subtitle_mode == "burn" {
            let sub_src = config
                .external_subtitle_path
                .as_deref()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or(input_path);
            let escaped = escape_ffmpeg_filter_path(sub_src);
            vfilters.push(format!("subtitles='{escaped}'"));
        }

        // If filters are requested but user picked copy, force h264 software fallback so ffmpeg doesn't error
        let effective_encoder = if encoder == "copy" && (!vfilters.is_empty() || config.fps != "original") {
            "libx264".to_string()
        } else {
            encoder.clone()
        };

        args.push("-c:v".to_string());
        args.push(effective_encoder.clone());

        if !vfilters.is_empty() {
            args.push("-vf".to_string());
            args.push(vfilters.join(","));
        }

        match config.fps.as_str() {
            "original" => {}
            "custom" => {
                if let Some(fps_val) = config.custom_fps {
                    if fps_val > 0.0 {
                        args.push("-r".to_string());
                        args.push(format!("{fps_val}"));
                    }
                }
            }
            fixed => {
                args.push("-r".to_string());
                args.push(fixed.to_string());
            }
        }

        if effective_encoder != "copy" {
            let is_bitrate = config.rate_control == "bitrate";
            if effective_encoder.ends_with("_nvenc") {
                let nv_preset = match config.preset.as_str() {
                    "ultrafast" => "p1",
                    "fast" => "p3",
                    "medium" => "p4",
                    "slow" => "p6",
                    "veryslow" => "p7",
                    _ => "p4",
                };
                args.push("-preset".to_string());
                args.push(nv_preset.to_string());
                if is_bitrate {
                    args.push("-rc".to_string());
                    args.push("vbr".to_string());
                    args.push("-b:v".to_string());
                    args.push(format!("{}k", config.video_bitrate_kbps));
                } else {
                    args.push("-rc".to_string());
                    args.push("vbr".to_string());
                    args.push("-cq".to_string());
                    args.push(config.crf.to_string());
                    args.push("-b:v".to_string());
                    args.push("0".to_string());
                }
                if config.ten_bit {
                    args.push("-pix_fmt".to_string());
                    args.push("p010le".to_string());
                } else {
                    args.push("-pix_fmt".to_string());
                    args.push("yuv420p".to_string());
                }
            } else if effective_encoder.ends_with("_amf") {
                let amf_q = match config.preset.as_str() {
                    "ultrafast" | "fast" => "speed",
                    "slow" | "veryslow" => "quality",
                    _ => "balanced",
                };
                args.push("-quality".to_string());
                args.push(amf_q.to_string());
                if is_bitrate {
                    args.push("-b:v".to_string());
                    args.push(format!("{}k", config.video_bitrate_kbps));
                } else {
                    args.push("-rc".to_string());
                    args.push("cqp".to_string());
                    args.push("-qp_i".to_string());
                    args.push(config.crf.to_string());
                    args.push("-qp_p".to_string());
                    args.push(config.crf.to_string());
                }
            } else if effective_encoder.ends_with("_qsv") {
                args.push("-preset".to_string());
                args.push(config.preset.clone());
                if is_bitrate {
                    args.push("-b:v".to_string());
                    args.push(format!("{}k", config.video_bitrate_kbps));
                } else {
                    args.push("-global_quality".to_string());
                    args.push(config.crf.to_string());
                }
            } else if effective_encoder == "libsvtav1" {
                let svt_p = match config.preset.as_str() {
                    "ultrafast" => "10",
                    "fast" => "8",
                    "medium" => "6",
                    "slow" => "4",
                    "veryslow" => "2",
                    _ => "6",
                };
                args.push("-preset".to_string());
                args.push(svt_p.to_string());
                if is_bitrate {
                    args.push("-b:v".to_string());
                    args.push(format!("{}k", config.video_bitrate_kbps));
                } else {
                    args.push("-crf".to_string());
                    args.push(config.crf.to_string());
                }
                args.push("-pix_fmt".to_string());
                args.push(if config.ten_bit { "yuv420p10le" } else { "yuv420p" }.to_string());
            } else if effective_encoder == "libvpx-vp9" {
                let cpu_u = match config.preset.as_str() {
                    "ultrafast" => "5",
                    "fast" => "4",
                    "medium" => "2",
                    "slow" => "1",
                    "veryslow" => "0",
                    _ => "2",
                };
                args.push("-cpu-used".to_string());
                args.push(cpu_u.to_string());
                if is_bitrate {
                    args.push("-b:v".to_string());
                    args.push(format!("{}k", config.video_bitrate_kbps));
                } else {
                    args.push("-crf".to_string());
                    args.push(config.crf.to_string());
                    args.push("-b:v".to_string());
                    args.push("0".to_string());
                }
            } else if effective_encoder == "prores_ks" {
                args.push("-profile:v".to_string());
                args.push("3".to_string());
            } else {
                // libx264 / libx265
                args.push("-preset".to_string());
                args.push(config.preset.clone());
                if is_bitrate {
                    args.push("-b:v".to_string());
                    args.push(format!("{}k", config.video_bitrate_kbps));
                } else {
                    args.push("-crf".to_string());
                    args.push(config.crf.to_string());
                }
                args.push("-pix_fmt".to_string());
                args.push(if config.ten_bit { "yuv420p10le" } else { "yuv420p" }.to_string());
            }

            // Ensure HEVC in MP4/MOV uses hvc1 tag for universal Windows/macOS/browser playback
            if config.video_codec == "hevc" && (config.container == "mp4" || config.container == "mov") {
                args.push("-tag:v".to_string());
                args.push("hvc1".to_string());
            }
        }
    }

    // Audio settings
    match config.audio_codec.as_str() {
        "none" => {
            args.push("-an".to_string());
        }
        "copy" => {
            args.push("-c:a".to_string());
            args.push("copy".to_string());
        }
        codec => {
            let ff_acodec = match codec {
                "aac" => "aac",
                "opus" => "libopus",
                "mp3" => "libmp3lame",
                "flac" => "flac",
                "ac3" => "ac3",
                other => other,
            };
            args.push("-c:a".to_string());
            args.push(ff_acodec.to_string());
            if ff_acodec != "flac" {
                args.push("-b:a".to_string());
                args.push(format!("{}k", config.audio_bitrate_kbps));
            }
            if config.audio_channels != "original" {
                args.push("-ac".to_string());
                args.push(config.audio_channels.clone());
            }
        }
    }

    // Subtitles codec handling
    if encoder != "none" {
        match config.subtitle_mode.as_str() {
            "none" | "burn" => {
                args.push("-sn".to_string());
            }
            "copy" | "attach" => {
                args.push("-c:s".to_string());
                if config.container == "mp4" || config.container == "mov" {
                    args.push("mov_text".to_string());
                } else if config.container == "webm" {
                    args.push("webvtt".to_string());
                } else {
                    args.push("copy".to_string());
                }
            }
            _ => {}
        }
    }

    if config.preserve_metadata {
        args.push("-map_metadata".to_string());
        args.push("0".to_string());
    }

    if config.faststart && (config.container == "mp4" || config.container == "mov") {
        args.push("-movflags".to_string());
        args.push("+faststart".to_string());
    }

    if !config.extra_args.trim().is_empty() {
        args.extend(split_shell_args(&config.extra_args));
    }

    args.push(output_path.to_string());
    (args, encoder)
}

fn compute_output_path(req: &EncodeRequest) -> String {
    let input = Path::new(&req.input_path);
    let dir = req
        .output_dir
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            input
                .parent()
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("."))
        });

    let _ = std::fs::create_dir_all(&dir);

    let ext = req.config.container.trim().to_lowercase();
    let stem = input
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("output");

    let base_name = if let Some(ref custom) = req.output_filename {
        if !custom.trim().is_empty() {
            custom.trim().to_string()
        } else {
            format!("{stem}_{}_{}.{}", req.config.video_codec, req.config.resolution, ext)
        }
    } else {
        let suffix = if req.config.video_codec == "none" {
            req.config.audio_codec.clone()
        } else {
            req.config.video_codec.clone()
        };
        format!("{stem} [encoded-{suffix}].{ext}")
    };

    let mut candidate = dir.join(&base_name);
    // Avoid overwriting the input file itself
    if candidate == input {
        candidate = dir.join(format!("{stem}_reencoded.{ext}"));
    }
    let mut counter = 1u32;
    while candidate.exists() {
        let s = Path::new(&base_name)
            .file_stem()
            .and_then(|x| x.to_str())
            .unwrap_or("output");
        candidate = dir.join(format!("{s} ({counter}).{ext}"));
        counter += 1;
    }

    candidate.to_string_lossy().to_string()
}

pub async fn enqueue_encode_internal(
    app: &AppHandle,
    state: &Arc<AppState>,
    req: EncodeRequest,
) -> Result<EncodeTask, String> {
    if !Path::new(&req.input_path).exists() {
        return Err(format!("Input file does not exist: {}", req.input_path));
    }

    let gpu = state.gpu.read().await.clone();
    let output_path = compute_output_path(&req);
    let resolved_encoder = resolve_video_encoder(&req.config, &gpu);
    let probe = probe_media_file(state, &req.input_path).await.ok();
    let duration_seconds = probe.as_ref().map(|p| p.duration_seconds).filter(|d| *d > 0.0);
    let input_size = std::fs::metadata(&req.input_path).ok().map(|m| m.len());

    let title = Path::new(&req.input_path)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("Media File")
        .to_string();

    let task = EncodeTask {
        id: uuid::Uuid::new_v4().to_string(),
        title,
        input_path: req.input_path,
        output_path,
        config: req.config,
        resolved_encoder,
        status: EncodeStatus::Queued,
        progress: 0.0,
        duration_seconds,
        current_time_seconds: 0.0,
        fps: 0.0,
        speed: "0x".to_string(),
        bitrate: "-".to_string(),
        eta_seconds: None,
        input_size,
        output_size: None,
        error: None,
        logs: vec![],
        source_download_id: req.source_download_id,
        created_at: chrono::Utc::now().to_rfc3339(),
    };

    {
        let mut q = state.encodes.write().await;
        q.push(task.clone());
    }

    *state.post_action_triggered.lock().await = false;
    state.persist_encodes().await;
    emit_queue_update(app, state).await;
    state.encode_notify.notify_waiters();
    Ok(task)
}

pub fn start_encode_scheduler(app: AppHandle, state: Arc<AppState>) {
    tauri::async_runtime::spawn(async move {
        loop {
            let max_slots = state.settings.read().await.max_concurrent_encodes.max(1);
            let mut next_ids = Vec::new();
            {
                let mut q = state.encodes.write().await;
                let in_flight = q
                    .iter()
                    .filter(|e| e.status == EncodeStatus::Encoding)
                    .count();

                if in_flight < max_slots {
                    let slots_free = max_slots - in_flight;
                    for t in q.iter_mut() {
                        if t.status == EncodeStatus::Queued && next_ids.len() < slots_free {
                            t.status = EncodeStatus::Encoding;
                            t.error = None;
                            next_ids.push(t.id.clone());
                        }
                    }
                }
            }

            if !next_ids.is_empty() {
                emit_queue_update(&app, &state).await;
                for task_id in next_ids {
                    let app_c = app.clone();
                    let state_c = state.clone();
                    tauri::async_runtime::spawn(async move {
                        run_encode_task(app_c, state_c, task_id).await;
                    });
                }
            }

            tokio::select! {
                _ = state.encode_notify.notified() => {}
                _ = tokio::time::sleep(std::time::Duration::from_secs(1)) => {}
            }
        }
    });
}

async fn run_encode_task(app: AppHandle, state: Arc<AppState>, task_id: String) {
    let task_opt = {
        let q = state.encodes.read().await;
        q.iter().find(|t| t.id == task_id).cloned()
    };
    let Some(task) = task_opt else { return };

    let settings = state.settings.read().await.clone();
    let (ff_opt, _) = resolve_binary("ffmpeg", &settings.custom_ffmpeg_path, &state.bin_dir);
    let Some(ff_path) = ff_opt else {
        set_encode_error(
            &app,
            &state,
            &task_id,
            "FFmpeg is not installed. Go to Settings -> Engines and install FFmpeg.",
        )
        .await;
        return;
    };

    let gpu = state.gpu.read().await.clone();
    let (args, resolved_enc) =
        build_ffmpeg_args(&task.input_path, &task.output_path, &task.config, &gpu, true);

    {
        let mut q = state.encodes.write().await;
        if let Some(t) = q.iter_mut().find(|x| x.id == task_id) {
            t.resolved_encoder = resolved_enc;
        }
    }

    let mut child = match make_hidden_command(ff_path.to_string_lossy().as_ref())
        .args(&args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(c) => c,
        Err(e) => {
            set_encode_error(&app, &state, &task_id, &format!("Failed to start FFmpeg: {e}")).await;
            return;
        }
    };

    let pid = child.id().unwrap_or(0);
    let (cancel_tx, mut cancel_rx) = watch::channel(ControlSignal::Running);
    {
        let mut procs = state.active_encode_procs.lock().await;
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

    let (prog_tx, mut prog_rx) = tokio::sync::mpsc::unbounded_channel::<(bool, String)>();
    if let Some(out) = stdout {
        let tx = prog_tx.clone();
        tokio::spawn(async move {
            let mut reader = BufReader::new(out);
            let mut buf = Vec::with_capacity(256);
            loop {
                buf.clear();
                match reader.read_until(b'\n', &mut buf).await {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {
                        let s = String::from_utf8_lossy(&buf).trim_end().to_string();
                        if !s.is_empty() {
                            let _ = tx.send((true, s));
                        }
                    }
                }
            }
        });
    }
    if let Some(err) = stderr {
        let tx = prog_tx.clone();
        tokio::spawn(async move {
            let mut reader = BufReader::new(err);
            let mut buf = Vec::with_capacity(256);
            loop {
                buf.clear();
                match reader.read_until(b'\n', &mut buf).await {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {
                        let s = String::from_utf8_lossy(&buf).trim_end().to_string();
                        if !s.is_empty() {
                            let _ = tx.send((false, s));
                        }
                    }
                }
            }
        });
    }
    drop(prog_tx);

    let total_dur = task.duration_seconds.unwrap_or(0.0);
    let mut cur_time_sec = 0.0_f64;
    let mut cur_fps = 0.0_f64;
    let mut cur_speed_str = String::from("0x");
    let mut cur_speed_num = 0.0_f64;
    let mut cur_bitrate = String::from("-");
    let mut last_err: Option<String> = None;
    let mut last_emit = std::time::Instant::now();

    loop {
        tokio::select! {
            maybe = prog_rx.recv() => {
                let Some((is_stdout, line)) = maybe else { break };
                let trimmed = line.trim();
                if trimmed.is_empty() { continue; }

                if is_stdout {
                    if let Some((k, v)) = trimmed.split_once('=') {
                        match k.trim() {
                            "out_time_us" | "out_time_ms" => {
                                if let Ok(us) = v.trim().parse::<i64>() {
                                    if us >= 0 {
                                        cur_time_sec = us as f64 / 1_000_000.0;
                                    }
                                }
                            }
                            "fps" => {
                                if let Ok(f) = v.trim().parse::<f64>() {
                                    cur_fps = f;
                                }
                            }
                            "speed" => {
                                cur_speed_str = v.trim().to_string();
                                cur_speed_num = v.trim().trim_end_matches('x').parse::<f64>().unwrap_or(0.0);
                            }
                            "bitrate" => {
                                cur_bitrate = v.trim().to_string();
                            }
                            "progress" => {
                                let pct = if total_dur > 0.0 {
                                    ((cur_time_sec / total_dur) * 100.0).clamp(0.0, 100.0)
                                } else {
                                    0.0
                                };
                                let eta = if total_dur > cur_time_sec && cur_speed_num > 0.01 {
                                    Some(((total_dur - cur_time_sec) / cur_speed_num) as u64)
                                } else {
                                    None
                                };
                                {
                                    let mut q = state.encodes.write().await;
                                    if let Some(t) = q.iter_mut().find(|x| x.id == task_id) {
                                        t.progress = pct;
                                        t.current_time_seconds = cur_time_sec;
                                        t.fps = cur_fps;
                                        t.speed = cur_speed_str.clone();
                                        t.bitrate = cur_bitrate.clone();
                                        t.eta_seconds = eta;
                                    }
                                }
                                if last_emit.elapsed().as_millis() >= 250 {
                                    emit_queue_update(&app, &state).await;
                                    last_emit = std::time::Instant::now();
                                }
                            }
                            _ => {}
                        }
                    }
                } else {
                    last_err = Some(trimmed.to_string());
                    let mut q = state.encodes.write().await;
                    if let Some(t) = q.iter_mut().find(|x| x.id == task_id) {
                        t.logs.push(trimmed.to_string());
                        if t.logs.len() > 100 {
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
        }
    }

    let exit_status = child.wait().await;
    {
        let mut procs = state.active_encode_procs.lock().await;
        procs.remove(&task_id);
    }

    let final_signal = *cancel_rx.borrow();
    if final_signal == ControlSignal::Cancel || final_signal == ControlSignal::Pause {
        // Remove incomplete output file on cancel/pause
        let _ = std::fs::remove_file(&task.output_path);
        {
            let mut q = state.encodes.write().await;
            if let Some(t) = q.iter_mut().find(|x| x.id == task_id) {
                t.status = if final_signal == ControlSignal::Pause {
                    EncodeStatus::Paused
                } else {
                    EncodeStatus::Cancelled
                };
                t.fps = 0.0;
                t.eta_seconds = None;
            }
        }
        state.persist_encodes().await;
        emit_queue_update(&app, &state).await;
        state.encode_notify.notify_waiters();
        return;
    }

    let succeeded = exit_status.map(|s| s.success()).unwrap_or(false);
    if succeeded {
        let out_size = std::fs::metadata(&task.output_path).ok().map(|m| m.len());
        if task.config.delete_source_after && out_size.unwrap_or(0) > 0 && task.input_path != task.output_path {
            let _ = std::fs::remove_file(&task.input_path);
        }

        {
            let mut q = state.encodes.write().await;
            if let Some(t) = q.iter_mut().find(|x| x.id == task_id) {
                t.status = EncodeStatus::Completed;
                t.progress = 100.0;
                t.output_size = out_size;
                t.eta_seconds = Some(0);
            }
        }
        send_notification(
            &app,
            &state,
            "Encoding Complete",
            &format!("{} finished encoding ({}).", task.title, task.config.container.to_uppercase()),
        )
        .await;
    } else {
        let msg = last_err.unwrap_or_else(|| "FFmpeg exited with an error.".to_string());
        set_encode_error(&app, &state, &task_id, &msg).await;
        send_notification(
            &app,
            &state,
            "Encoding Failed",
            &format!("{}: {}", task.title, msg),
        )
        .await;
    }

    state.persist_encodes().await;
    emit_queue_update(&app, &state).await;
    state.encode_notify.notify_waiters();
    check_post_queue_action(&app, &state).await;
}

async fn set_encode_error(app: &AppHandle, state: &AppState, task_id: &str, msg: &str) {
    {
        let mut q = state.encodes.write().await;
        if let Some(t) = q.iter_mut().find(|x| x.id == task_id) {
            t.status = EncodeStatus::Error;
            t.error = Some(msg.to_string());
            t.fps = 0.0;
            t.eta_seconds = None;
        }
    }
    state.persist_encodes().await;
    emit_queue_update(app, state).await;
    state.encode_notify.notify_waiters();
}

pub async fn control_encode(
    app: &AppHandle,
    state: &AppState,
    task_id: &str,
    action: &str,
) -> Result<(), String> {
    match action {
        "cancel" => {
            if let Some(proc) = state.active_encode_procs.lock().await.get(task_id).cloned() {
                let _ = proc.cancel_tx.send(ControlSignal::Cancel);
            } else {
                let mut q = state.encodes.write().await;
                if let Some(t) = q.iter_mut().find(|x| x.id == task_id) {
                    t.status = EncodeStatus::Cancelled;
                }
            }
        }
        "retry" | "resume" => {
            {
                let mut q = state.encodes.write().await;
                if let Some(t) = q.iter_mut().find(|x| x.id == task_id) {
                    if matches!(
                        t.status,
                        EncodeStatus::Paused | EncodeStatus::Error | EncodeStatus::Cancelled
                    ) {
                        t.status = EncodeStatus::Queued;
                        t.progress = 0.0;
                        t.error = None;
                    }
                }
            }
            *state.post_action_triggered.lock().await = false;
            state.encode_notify.notify_waiters();
        }
        "remove" => {
            if let Some(proc) = state.active_encode_procs.lock().await.get(task_id).cloned() {
                let _ = proc.cancel_tx.send(ControlSignal::Cancel);
            }
            let mut q = state.encodes.write().await;
            q.retain(|x| x.id != task_id);
        }
        _ => return Err(format!("Unknown encode action: {action}")),
    }

    state.persist_encodes().await;
    emit_queue_update(app, state).await;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_nvenc_hevc_and_hvc1_tag() {
        let mut gpu = GpuCapabilities::default();
        gpu.nvenc_hevc = true;
        let cfg = EncodeConfig {
            container: "mp4".into(),
            video_codec: "hevc".into(),
            hw_accel: "auto".into(),
            resolution: "1080p".into(),
            fps: "60".into(),
            ..Default::default()
        };
        let (args, enc) = build_ffmpeg_args("in.mkv", "out.mp4", &cfg, &gpu, false);
        assert_eq!(enc, "hevc_nvenc");
        assert!(args.contains(&"hevc_nvenc".to_string()));
        assert!(args.contains(&"hvc1".to_string()));
        assert!(args.contains(&"scale=-2:1080".to_string()));
        assert!(args.contains(&"-r".to_string()));
        assert!(args.contains(&"60".to_string()));
    }

    #[test]
    fn falls_back_to_cpu_libx265_when_no_gpu() {
        let gpu = GpuCapabilities::default();
        let cfg = EncodeConfig {
            container: "mkv".into(),
            video_codec: "hevc".into(),
            hw_accel: "auto".into(),
            ten_bit: true,
            ..Default::default()
        };
        let (args, enc) = build_ffmpeg_args("in.mp4", "out.mkv", &cfg, &gpu, false);
        assert_eq!(enc, "libx265");
        assert!(args.contains(&"libx265".to_string()));
        assert!(args.contains(&"yuv420p10le".to_string()));
    }

    #[test]
    fn handles_audio_only_mp3_extraction() {
        let gpu = GpuCapabilities::default();
        let cfg = EncodeConfig {
            container: "mp3".into(),
            video_codec: "none".into(),
            audio_codec: "mp3".into(),
            audio_bitrate_kbps: 320,
            ..Default::default()
        };
        let (args, enc) = build_ffmpeg_args("in.webm", "out.mp3", &cfg, &gpu, false);
        assert_eq!(enc, "none");
        assert!(args.contains(&"-vn".to_string()));
        assert!(args.contains(&"libmp3lame".to_string()));
        assert!(args.contains(&"320k".to_string()));
    }
}

