use crate::downloader::{pause_all_downloads, resume_all_downloads};
use crate::engines::make_hidden_command;
use crate::models::{DownloadStatus, EncodeStatus, PostQueueAction};
use crate::state::AppState;
use std::sync::Arc;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::NotificationExt;

pub async fn send_notification(app: &AppHandle, state: &AppState, title: &str, body: &str) {
    let show = state.settings.read().await.show_notifications;
    if !show {
        return;
    }
    let _ = app.notification().builder().title(title).body(body).show();
}

pub async fn check_post_queue_action(app: &AppHandle, state: &AppState) {
    let action = state.settings.read().await.post_queue_action.clone();
    if action == PostQueueAction::None {
        return;
    }

    let downloads = state.downloads.read().await;
    let encodes = state.encodes.read().await;

    let any_active_dl = downloads.iter().any(|d| {
        matches!(
            d.status,
            DownloadStatus::Queued
                | DownloadStatus::Fetching
                | DownloadStatus::Downloading
                | DownloadStatus::Merging
        )
    });
    let any_active_enc = encodes
        .iter()
        .any(|e| matches!(e.status, EncodeStatus::Queued | EncodeStatus::Encoding));

    let any_completed = downloads.iter().any(|d| d.status == DownloadStatus::Completed)
        || encodes.iter().any(|e| e.status == EncodeStatus::Completed);

    if !any_active_dl && !any_active_enc && any_completed {
        let mut guard = state.post_action_triggered.lock().await;
        if !*guard {
            *guard = true;
            let _ = app.emit("post-queue-countdown", action);
        }
    }
}

pub async fn execute_power_action(action: &PostQueueAction) -> Result<(), String> {
    match action {
        PostQueueAction::None => Ok(()),
        PostQueueAction::Shutdown => {
            make_hidden_command("shutdown")
                .args(["/s", "/t", "5"])
                .spawn()
                .map_err(|e| format!("Shutdown command failed: {e}"))?;
            Ok(())
        }
        PostQueueAction::Hibernate => {
            make_hidden_command("shutdown")
                .args(["/h"])
                .spawn()
                .map_err(|e| format!("Hibernate command failed: {e}"))?;
            Ok(())
        }
        PostQueueAction::Sleep => {
            make_hidden_command("powershell")
                .args([
                    "-NoProfile",
                    "-NonInteractive",
                    "-Command",
                    "Add-Type -AssemblyName System.Windows.Forms; [System.Windows.Forms.Application]::SetSuspendState('Suspend', $false, $false)",
                ])
                .spawn()
                .map_err(|e| format!("Sleep command failed: {e}"))?;
            Ok(())
        }
    }
}

pub fn setup_tray(app: &AppHandle, state: Arc<AppState>) -> tauri::Result<()> {
    let show_i = MenuItem::with_id(app, "show", "Open StreamForge", true, None::<&str>)?;
    let pause_i = MenuItem::with_id(app, "pause_all", "Pause All Downloads", true, None::<&str>)?;
    let resume_i = MenuItem::with_id(app, "resume_all", "Resume All Downloads", true, None::<&str>)?;
    let quit_i = MenuItem::with_id(app, "quit", "Quit StreamForge", true, None::<&str>)?;

    let menu = Menu::with_items(app, &[&show_i, &pause_i, &resume_i, &quit_i])?;

    let state_menu = state.clone();
    let mut builder = TrayIconBuilder::with_id("streamforge-tray")
        .menu(&menu)
        .tooltip("StreamForge — Web Video Downloader & Encoder")
        .show_menu_on_left_click(false)
        .on_menu_event(move |app_h, event| match event.id.as_ref() {
            "show" => {
                if let Some(w) = app_h.get_webview_window("main") {
                    let _ = w.unminimize();
                    let _ = w.show();
                    let _ = w.set_focus();
                }
            }
            "pause_all" => {
                let a = app_h.clone();
                let s = state_menu.clone();
                tauri::async_runtime::spawn(async move {
                    pause_all_downloads(&a, &s).await;
                });
            }
            "resume_all" => {
                let a = app_h.clone();
                let s = state_menu.clone();
                tauri::async_runtime::spawn(async move {
                    resume_all_downloads(&a, &s).await;
                });
            }
            "quit" => {
                app_h.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let app_h = tray.app_handle();
                if let Some(w) = app_h.get_webview_window("main") {
                    let _ = w.unminimize();
                    let _ = w.show();
                    let _ = w.set_focus();
                }
            }
        });

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }

    let _ = builder.build(app)?;
    Ok(())
}

pub fn apply_window_theme(app: &AppHandle, is_dark: bool) {
    #[cfg(target_os = "windows")]
    if let Some(win) = app.get_webview_window("main") {
        let _ = window_vibrancy::apply_mica(&win, Some(is_dark))
            .or_else(|_| window_vibrancy::apply_acrylic(&win, Some(if is_dark { (18, 22, 30, 200) } else { (245, 247, 250, 210) })));
    }
}
