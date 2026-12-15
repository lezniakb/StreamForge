mod commands;
mod downloader;
mod encoder;
mod engines;
mod gpu;
mod models;
mod sniffer;
mod state;
mod system;

use crate::downloader::start_download_scheduler;
use crate::encoder::start_encode_scheduler;
use crate::engines::ensure_core_engines_on_startup;
use crate::gpu::probe_gpu_capabilities;
use crate::models::ThemeMode;
use crate::sniffer::start_sniffer_server;
use crate::state::AppState;
use crate::system::{apply_window_theme, setup_tray};
use std::sync::Arc;
use tauri::{Emitter, WindowEvent};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app_state = Arc::new(AppState::new());
    let state_for_setup = app_state.clone();
    let state_for_close = app_state.clone();

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .manage(app_state)
        .setup(move |app| {
            let handle = app.handle().clone();
            let st = state_for_setup.clone();

            // Apply Windows 11 Mica / Acrylic material
            let is_dark = st
                .settings
                .try_read()
                .map(|s| s.theme != ThemeMode::Light)
                .unwrap_or(true);
            apply_window_theme(&handle, is_dark);

            // System tray setup
            let _ = setup_tray(&handle, st.clone());

            // Start local sniffer loopback collector & queue schedulers
            start_sniffer_server(handle.clone(), st.clone());
            start_download_scheduler(handle.clone(), st.clone());
            start_encode_scheduler(handle.clone(), st.clone());

            // Background startup: auto-provision missing core engines (C:\Tools\... -> fallback bin)
            // then probe GPU hardware encoders
            let h_gpu = handle.clone();
            let s_gpu = st.clone();
            tauri::async_runtime::spawn(async move {
                ensure_core_engines_on_startup(&h_gpu, &s_gpu).await;
                let caps = probe_gpu_capabilities(&s_gpu).await;
                let _ = h_gpu.emit("gpu-capabilities-updated", caps);
            });

            Ok(())
        })
        .on_window_event(move |window, event| {
            if window.label() == "main" {
                if let WindowEvent::CloseRequested { api, .. } = event {
                    let minimize = state_for_close
                        .settings
                        .try_read()
                        .map(|s| s.minimize_to_tray)
                        .unwrap_or(true);
                    if minimize {
                        api.prevent_close();
                        let _ = window.hide();
                    }
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_settings,
            commands::save_settings,
            commands::get_queue_snapshot,
            commands::check_engines,
            commands::install_engine,
            commands::get_gpu_capabilities,
            commands::analyze_media_url,
            commands::add_downloads,
            commands::download_action,
            commands::bulk_download_action,
            commands::probe_local_media,
            commands::preview_ffmpeg_command,
            commands::add_encode_task,
            commands::encode_action,
            commands::clear_completed_encodes,
            commands::open_browser_window,
            commands::close_browser_window,
            commands::sync_browser_session,
            commands::get_browser_state,
            commands::clear_sniffed_streams,
            commands::trigger_power_action,
            commands::cancel_power_action,
        ])
        .run(tauri::generate_context!())
        .expect("error while running StreamForge");
}
