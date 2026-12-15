use crate::downloader::{
    analyze_url, control_download, emit_queue_update, enqueue_downloads, pause_all_downloads,
    resume_all_downloads,
};
use crate::encoder::{
    build_ffmpeg_args, control_encode, enqueue_encode_internal, probe_media_file,
};
use crate::engines::{get_engines_status, install_or_update_engine};
use crate::gpu::probe_gpu_capabilities;
use crate::models::{
    AnalyzedMedia, AppSettings, AuthConfig, DownloadRequest, DownloadStatus, DownloadTask,
    EncodeConfig, EncodeRequest, EncodeStatus, EncodeTask, EnginesStatus, GpuCapabilities,
    MediaProbeResult, PostQueueAction, QueueSnapshot, SniffedStream, ThemeMode,
};
use crate::sniffer::{open_login_browser, sync_webview_cookies};
use crate::state::AppState;
use crate::system::{apply_window_theme, execute_power_action};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager, State};

#[tauri::command]
pub async fn get_settings(state: State<'_, Arc<AppState>>) -> Result<AppSettings, String> {
    Ok(state.settings.read().await.clone())
}

#[tauri::command]
pub async fn save_settings(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    settings: AppSettings,
) -> Result<AppSettings, String> {
    let _ = std::fs::create_dir_all(&settings.download_dir);
    let is_dark = settings.theme != ThemeMode::Light;
    apply_window_theme(&app, is_dark);

    *state.settings.write().await = settings.clone();
    state.persist_settings().await;
    state.download_notify.notify_waiters();
    state.encode_notify.notify_waiters();
    Ok(settings)
}

#[tauri::command]
pub async fn get_queue_snapshot(state: State<'_, Arc<AppState>>) -> Result<QueueSnapshot, String> {
    Ok(state.snapshot().await)
}

#[tauri::command]
pub async fn check_engines(state: State<'_, Arc<AppState>>) -> Result<EnginesStatus, String> {
    Ok(get_engines_status(&state).await)
}

#[tauri::command]
pub async fn install_engine(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    engine: String,
) -> Result<EnginesStatus, String> {
    install_or_update_engine(&app, &state, &engine).await?;
    if engine == "ffmpeg" {
        let caps = probe_gpu_capabilities(&state).await;
        let _ = app.emit("gpu-capabilities-updated", caps);
    }
    Ok(get_engines_status(&state).await)
}

#[tauri::command]
pub async fn get_gpu_capabilities(
    state: State<'_, Arc<AppState>>,
    refresh: Option<bool>,
) -> Result<GpuCapabilities, String> {
    if refresh.unwrap_or(false) {
        Ok(probe_gpu_capabilities(&state).await)
    } else {
        Ok(state.gpu.read().await.clone())
    }
}

#[tauri::command]
pub async fn analyze_media_url(
    state: State<'_, Arc<AppState>>,
    url: String,
    auth: AuthConfig,
) -> Result<AnalyzedMedia, String> {
    analyze_url(&state, &url, &auth).await
}

#[tauri::command]
pub async fn add_downloads(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    requests: Vec<DownloadRequest>,
) -> Result<Vec<DownloadTask>, String> {
    Ok(enqueue_downloads(&app, &state, requests).await)
}

#[tauri::command]
pub async fn download_action(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    task_id: String,
    action: String,
) -> Result<(), String> {
    control_download(&app, &state, &task_id, &action).await
}

#[tauri::command]
pub async fn bulk_download_action(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    action: String,
) -> Result<(), String> {
    match action.as_str() {
        "pause_all" => pause_all_downloads(&app, &state).await,
        "resume_all" => resume_all_downloads(&app, &state).await,
        "clear_completed" => {
            {
                let mut q = state.downloads.write().await;
                q.retain(|t| {
                    !matches!(
                        t.status,
                        DownloadStatus::Completed | DownloadStatus::Cancelled
                    )
                });
            }
            state.persist_downloads().await;
            emit_queue_update(&app, &state).await;
        }
        _ => return Err(format!("Unknown bulk action: {action}")),
    }
    Ok(())
}

#[tauri::command]
pub async fn probe_local_media(
    state: State<'_, Arc<AppState>>,
    path: String,
) -> Result<MediaProbeResult, String> {
    probe_media_file(&state, &path).await
}

#[tauri::command]
pub async fn preview_ffmpeg_command(
    state: State<'_, Arc<AppState>>,
    input_path: String,
    output_path: String,
    config: EncodeConfig,
) -> Result<(String, String), String> {
    let gpu = state.gpu.read().await.clone();
    let in_p = if input_path.trim().is_empty() {
        "input.mp4"
    } else {
        input_path.as_str()
    };
    let out_p = if output_path.trim().is_empty() {
        format!("output.{}", config.container)
    } else {
        output_path
    };
    let (args, resolved) = build_ffmpeg_args(in_p, &out_p, &config, &gpu, false);
    let rendered = std::iter::once("ffmpeg".to_string())
        .chain(args.into_iter().map(|a| {
            if a.contains(' ') {
                format!("\"{a}\"")
            } else {
                a
            }
        }))
        .collect::<Vec<_>>()
        .join(" ");
    Ok((rendered, resolved))
}

#[tauri::command]
pub async fn add_encode_task(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    request: EncodeRequest,
) -> Result<EncodeTask, String> {
    enqueue_encode_internal(&app, &state, request).await
}

#[tauri::command]
pub async fn encode_action(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    task_id: String,
    action: String,
) -> Result<(), String> {
    control_encode(&app, &state, &task_id, &action).await
}

#[tauri::command]
pub async fn clear_completed_encodes(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
) -> Result<(), String> {
    {
        let mut q = state.encodes.write().await;
        q.retain(|t| {
            !matches!(
                t.status,
                EncodeStatus::Completed | EncodeStatus::Cancelled
            )
        });
    }
    state.persist_encodes().await;
    emit_queue_update(&app, &state).await;
    Ok(())
}

#[tauri::command]
pub async fn open_browser_window(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    url: String,
) -> Result<(), String> {
    open_login_browser(&app, &state, &url).await
}

#[tauri::command]
pub async fn close_browser_window(app: AppHandle) -> Result<(), String> {
    if let Some(w) = app.get_webview_window("browser_login") {
        let _ = w.close();
    }
    Ok(())
}

#[tauri::command]
pub async fn sync_browser_session(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
) -> Result<usize, String> {
    sync_webview_cookies(&app, &state).await
}

#[tauri::command]
pub async fn get_browser_state(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
) -> Result<serde_json::Value, String> {
    let is_open = app.get_webview_window("browser_login").is_some();
    let current_url = if let Some(w) = app.get_webview_window("browser_login") {
        w.url()
            .ok()
            .map(|u| u.to_string())
            .or_else(|| state.browser_current_url.try_read().ok().and_then(|g| g.clone()))
    } else {
        state.browser_current_url.read().await.clone()
    };
    let cookie_count = *state.browser_cookie_count.read().await;
    let has_cookie_file = state.webview_cookies_path.exists();
    let streams = state.sniffed_streams.read().await.clone();

    Ok(serde_json::json!({
        "isOpen": is_open,
        "currentUrl": current_url,
        "cookieCount": cookie_count,
        "hasCookieFile": has_cookie_file,
        "streams": streams
    }))
}

#[tauri::command]
pub async fn clear_sniffed_streams(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
) -> Result<(), String> {
    state.sniffed_streams.write().await.clear();
    let _ = app.emit("sniffed-streams-updated", Vec::<SniffedStream>::new());
    Ok(())
}

#[tauri::command]
pub async fn trigger_power_action(action: PostQueueAction) -> Result<(), String> {
    execute_power_action(&action).await
}

#[tauri::command]
pub async fn cancel_power_action(state: State<'_, Arc<AppState>>) -> Result<(), String> {
    *state.post_action_triggered.lock().await = false;
    Ok(())
}
