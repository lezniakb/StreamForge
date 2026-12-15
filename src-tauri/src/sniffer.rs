use crate::models::SniffedStream;
use crate::state::AppState;
use std::collections::HashMap;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

fn classify_media(url: &str, mime: Option<&str>) -> Option<String> {
    let lower = url.to_lowercase();
    let mime_l = mime.unwrap_or("").to_lowercase();

    if lower.contains(".m3u8") || mime_l.contains("mpegurl") || mime_l.contains("x-mpegurl") {
        return Some("HLS".to_string());
    }
    if lower.contains(".mpd") || mime_l.contains("dash+xml") {
        return Some("DASH".to_string());
    }
    if lower.contains(".mp4") || mime_l.contains("video/mp4") {
        return Some("MP4".to_string());
    }
    if lower.contains(".webm") || mime_l.contains("video/webm") {
        return Some("WebM".to_string());
    }
    if lower.contains(".mkv") || mime_l.contains("x-matroska") {
        return Some("MKV".to_string());
    }
    if lower.contains(".mov") || mime_l.contains("quicktime") {
        return Some("MOV".to_string());
    }
    if lower.contains(".flv") || mime_l.contains("x-flv") {
        return Some("FLV".to_string());
    }
    if lower.contains("videoplayback") || lower.contains("mime=video") || mime_l.starts_with("video/") {
        return Some("Video".to_string());
    }
    if lower.contains(".mp3")
        || lower.contains(".m4a")
        || lower.contains(".opus")
        || lower.contains(".flac")
        || mime_l.starts_with("audio/")
    {
        return Some("Audio".to_string());
    }
    None
}

async fn record_sniffed_stream(
    app: &AppHandle,
    state: &Arc<AppState>,
    url: String,
    page_url: String,
    page_title: String,
    mime_type: Option<String>,
    user_agent: Option<String>,
) {
    if !url.starts_with("http://") && !url.starts_with("https://") {
        return;
    }
    // Skip tiny HLS/DASH individual segments (.ts / .m4s / range=) unless it's a master/playlist or full file
    let lower = url.to_lowercase();
    if (lower.contains(".ts?") || lower.ends_with(".ts") || lower.contains(".m4s") || lower.contains("init.mp4"))
        && !lower.contains(".m3u8")
        && !lower.contains(".mpd")
    {
        return;
    }

    let Some(media_type) = classify_media(&url, mime_type.as_deref()) else {
        return;
    };

    let mut headers = HashMap::new();
    if !page_url.is_empty() {
        headers.insert("Referer".to_string(), page_url.clone());
    }
    if let Some(ua) = user_agent {
        if !ua.is_empty() {
            headers.insert("User-Agent".to_string(), ua);
        }
    }

    let stream = SniffedStream {
        id: uuid::Uuid::new_v4().to_string(),
        url: url.clone(),
        page_url,
        page_title: if page_title.trim().is_empty() {
            "Detected Web Stream".to_string()
        } else {
            page_title
        },
        media_type,
        mime_type,
        headers,
        detected_at: chrono::Utc::now().to_rfc3339(),
    };

    let list_clone = {
        let mut list = state.sniffed_streams.write().await;
        if list.iter().any(|s| s.url == url) {
            return;
        }
        list.insert(0, stream);
        if list.len() > 200 {
            list.truncate(200);
        }
        list.clone()
    };

    let _ = app.emit("sniffed-streams-updated", list_clone);
}

pub fn start_sniffer_server(app: AppHandle, state: Arc<AppState>) {
    tauri::async_runtime::spawn(async move {
        let Ok(listener) = TcpListener::bind("127.0.0.1:0").await else {
            return;
        };
        let port = listener.local_addr().map(|a| a.port()).unwrap_or(0);
        *state.sniffer_port.write().await = port;

        loop {
            let Ok((mut socket, _)) = listener.accept().await else {
                continue;
            };
            let app_c = app.clone();
            let state_c = state.clone();

            tokio::spawn(async move {
                let mut buf = vec![0u8; 32768];
                let Ok(n) = socket.read(&mut buf).await else {
                    return;
                };
                if n == 0 {
                    return;
                }
                let req = String::from_utf8_lossy(&buf[..n]);
                let first_line = req.lines().next().unwrap_or("");

                if first_line.starts_with("OPTIONS ") {
                    let resp = "HTTP/1.1 204 No Content\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Methods: POST, GET, OPTIONS\r\nAccess-Control-Allow-Headers: Content-Type\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
                    let _ = socket.write_all(resp.as_bytes()).await;
                    return;
                }

                if first_line.starts_with("POST /sniff") {
                    if let Some((_, body)) = req.split_once("\r\n\r\n") {
                        if let Ok(val) = serde_json::from_str::<serde_json::Value>(body.trim()) {
                            let tok = val["token"].as_str().unwrap_or("");
                            if tok == state_c.sniffer_token {
                                let url = val["url"].as_str().unwrap_or("").to_string();
                                let page_url = val["pageUrl"].as_str().unwrap_or("").to_string();
                                let page_title = val["pageTitle"].as_str().unwrap_or("").to_string();
                                let mime = val["mimeType"].as_str().map(|s| s.to_string());
                                let ua = val["userAgent"].as_str().map(|s| s.to_string());
                                record_sniffed_stream(&app_c, &state_c, url, page_url, page_title, mime, ua).await;
                            }
                        }
                    }
                    let resp = "HTTP/1.1 200 OK\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok";
                    let _ = socket.write_all(resp.as_bytes()).await;
                    return;
                }

                // Image beacon fallback for CSP-strict sites: GET /p?t=...&u=...&p=...&ti=...
                if first_line.starts_with("GET /p?") {
                    if let Some(path) = first_line.split_whitespace().nth(1) {
                        if let Ok(parsed) = url::Url::parse(&format!("http://127.0.0.1{path}")) {
                            let params: HashMap<String, String> = parsed.query_pairs().into_owned().collect();
                            if params.get("t").map(|s| s.as_str()) == Some(state_c.sniffer_token.as_str()) {
                                let media_url = params.get("u").cloned().unwrap_or_default();
                                let page_url = params.get("p").cloned().unwrap_or_default();
                                let page_title = params.get("ti").cloned().unwrap_or_default();
                                let mime = params.get("m").cloned();
                                record_sniffed_stream(&app_c, &state_c, media_url, page_url, page_title, mime, None).await;
                            }
                        }
                    }
                    // 1x1 transparent GIF
                    let gif: [u8; 35] = [
                        0x47, 0x49, 0x46, 0x38, 0x39, 0x61, 0x01, 0x00, 0x01, 0x00, 0x80, 0x00,
                        0x00, 0x00, 0x00, 0x00, 0xff, 0xff, 0xff, 0x21, 0xf9, 0x04, 0x01, 0x00,
                        0x00, 0x00, 0x00, 0x2c, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x01,
                    ];
                    let header = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: image/gif\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
                        gif.len()
                    );
                    let _ = socket.write_all(header.as_bytes()).await;
                    let _ = socket.write_all(&gif).await;
                    return;
                }

                let _ = socket
                    .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                    .await;
            });
        }
    });
}

fn build_sniffer_init_script(port: u16, token: &str) -> String {
    format!(
        r#"(function() {{
  if (window.__STREAMFORGE_SNIFFER__) return;
  window.__STREAMFORGE_SNIFFER__ = true;
  const PORT = {port};
  const TOKEN = "{token}";
  const SEEN = new Set();
  const MEDIA_RE = /\.(m3u8|mpd|mp4|webm|mkv|mov|flv|mp3|m4a|opus)(\?|$|#)|videoplayback|mime=video|playlist\.m3u8|master\.m3u8|manifest\.mpd/i;

  function report(rawUrl, mimeType) {{
    try {{
      if (!rawUrl || typeof rawUrl !== 'string') return;
      const absUrl = new URL(rawUrl, window.location.href).href;
      if (!absUrl.startsWith('http://') && !absUrl.startsWith('https://')) return;
      if (absUrl.startsWith('http://127.0.0.1:' + PORT)) return;
      const m = (mimeType || '').toLowerCase();
      if (!MEDIA_RE.test(absUrl) && !m.startsWith('video/') && !m.startsWith('audio/') && !m.includes('mpegurl') && !m.includes('dash+xml')) return;
      if (SEEN.has(absUrl)) return;
      SEEN.add(absUrl);

      const payload = JSON.stringify({{
        token: TOKEN,
        url: absUrl,
        pageUrl: window.location.href,
        pageTitle: document.title || window.location.hostname,
        mimeType: mimeType || null,
        userAgent: navigator.userAgent
      }});

      fetch('http://127.0.0.1:' + PORT + '/sniff', {{
        method: 'POST',
        mode: 'cors',
        headers: {{ 'Content-Type': 'application/json' }},
        body: payload
      }}).catch(function() {{
        try {{
          const img = new Image();
          img.src = 'http://127.0.0.1:' + PORT + '/p?t=' + encodeURIComponent(TOKEN)
            + '&u=' + encodeURIComponent(absUrl)
            + '&p=' + encodeURIComponent(window.location.href)
            + '&ti=' + encodeURIComponent(document.title || '')
            + (mimeType ? '&m=' + encodeURIComponent(mimeType) : '');
        }} catch (_) {{}}
      }});
    }} catch (_) {{}}
  }}

  // 1. Hook fetch
  const origFetch = window.fetch;
  if (origFetch) {{
    window.fetch = function(input, init) {{
      try {{
        const u = typeof input === 'string' ? input : (input && input.url);
        if (u) report(u, null);
      }} catch (_) {{}}
      return origFetch.apply(this, arguments).then(function(resp) {{
        try {{
          const ct = resp && resp.headers && resp.headers.get('content-type');
          if (ct && (ct.includes('video/') || ct.includes('audio/') || ct.includes('mpegurl') || ct.includes('dash+xml'))) {{
            report(resp.url, ct);
          }}
        }} catch (_) {{}}
        return resp;
      }});
    }};
  }}

  // 2. Hook XMLHttpRequest
  const origOpen = XMLHttpRequest.prototype.open;
  XMLHttpRequest.prototype.open = function(method, url) {{
    try {{
      this.__sf_url = url;
      if (url) report(url, null);
      this.addEventListener('readystatechange', function() {{
        if (this.readyState === 2) {{
          try {{
            const ct = this.getResponseHeader('content-type');
            if (ct && (ct.includes('video/') || ct.includes('audio/') || ct.includes('mpegurl') || ct.includes('dash+xml'))) {{
              report(this.responseURL || this.__sf_url, ct);
            }}
          }} catch (_) {{}}
        }}
      }});
    }} catch (_) {{}}
    return origOpen.apply(this, arguments);
  }};

  // 3. Scan video/source elements & PerformanceObserver
  function scanMediaElements() {{
    try {{
      document.querySelectorAll('video, audio, source').forEach(function(el) {{
        if (el.currentSrc) report(el.currentSrc, el.type || 'video/mp4');
        if (el.src) report(el.src, el.type || 'video/mp4');
      }});
    }} catch (_) {{}}
  }}

  try {{
    const po = new PerformanceObserver(function(list) {{
      list.getEntries().forEach(function(e) {{
        if (e && e.name) report(e.name, null);
      }});
    }});
    po.observe({{ type: 'resource', buffered: true }});
  }} catch (_) {{}}

  setInterval(scanMediaElements, 2000);
  window.addEventListener('DOMContentLoaded', scanMediaElements);
}})();"#
    )
}

pub async fn open_login_browser(
    app: &AppHandle,
    state: &Arc<AppState>,
    target_url: &str,
) -> Result<(), String> {
    let url_str = if target_url.trim().is_empty() {
        "https://www.youtube.com".to_string()
    } else if !target_url.starts_with("http://") && !target_url.starts_with("https://") {
        format!("https://{}", target_url.trim())
    } else {
        target_url.trim().to_string()
    };

    let parsed = url::Url::parse(&url_str).map_err(|e| format!("Invalid URL: {e}"))?;

    if let Some(win) = app.get_webview_window("browser_login") {
        let _ = win.navigate(parsed.clone());
        let _ = win.show();
        let _ = win.set_focus();
        *state.browser_current_url.write().await = Some(url_str.clone());
        let _ = app.emit("browser-url-changed", url_str);
        return Ok(());
    }

    let port = *state.sniffer_port.read().await;
    let init_script = build_sniffer_init_script(port, &state.sniffer_token);
    let profile_dir = state.data_dir.join("webview_profile");
    let _ = std::fs::create_dir_all(&profile_dir);

    let app_for_nav = app.clone();
    let state_for_nav = state.clone();

    WebviewWindowBuilder::new(app, "browser_login", WebviewUrl::External(parsed))
        .title("StreamForge Browser — Sign in & Play Video to Capture Streams")
        .inner_size(1160.0, 760.0)
        .center()
        .data_directory(profile_dir)
        .initialization_script(&init_script)
        .on_navigation(move |nav_url| {
            let u = nav_url.to_string();
            let app_c = app_for_nav.clone();
            let st_c = state_for_nav.clone();
            tauri::async_runtime::spawn(async move {
                *st_c.browser_current_url.write().await = Some(u.clone());
                let _ = app_c.emit("browser-url-changed", u);
            });
            true
        })
        .build()
        .map_err(|e| format!("Failed to open WebView2 login browser: {e}"))?;

    *state.browser_current_url.write().await = Some(url_str.clone());
    let _ = app.emit("browser-url-changed", url_str);
    Ok(())
}

/// Extracts all cookies (including HttpOnly & Secure) directly from the embedded WebView2 session
/// and writes them into a standard Netscape cookies.txt file usable by yt-dlp & aria2c.
pub async fn sync_webview_cookies(app: &AppHandle, state: &AppState) -> Result<usize, String> {
    let win = app.get_webview_window("browser_login").ok_or_else(|| {
        "Login browser is not open. Open the Built-in Browser first and sign in.".to_string()
    })?;

    let cookies = win
        .cookies()
        .map_err(|e| format!("Failed to read WebView2 cookies: {e}"))?;

    let mut lines = Vec::with_capacity(cookies.len() + 2);
    lines.push("# Netscape HTTP Cookie File".to_string());
    lines.push("# Generated automatically by StreamForge WebView2 Session Sync".to_string());

    let mut count = 0usize;
    for cookie in cookies {
        let domain = cookie.domain().unwrap_or("");
        if domain.is_empty() {
            continue;
        }
        let include_subdomains = if domain.starts_with('.') { "TRUE" } else { "FALSE" };
        let path = cookie.path().unwrap_or("/");
        let secure = if cookie.secure().unwrap_or(false) { "TRUE" } else { "FALSE" };
        let expiry: i64 = match cookie.expires() {
            Some(exp) => exp
                .datetime()
                .map(|dt| dt.unix_timestamp())
                .unwrap_or(0),
            None => 0,
        };
        let name = cookie.name();
        let value = cookie.value();
        lines.push(format!(
            "{domain}\t{include_subdomains}\t{path}\t{secure}\t{expiry}\t{name}\t{value}"
        ));
        count += 1;
    }

    tokio::fs::write(&state.webview_cookies_path, lines.join("\n"))
        .await
        .map_err(|e| format!("Failed to write cookies file: {e}"))?;

    *state.browser_cookie_count.write().await = count;
    let _ = app.emit("webview-cookies-synced", count);
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_common_web_video_streams() {
        assert_eq!(
            classify_media("https://cdn.example.com/live/master.m3u8?token=abc", None).as_deref(),
            Some("HLS")
        );
        assert_eq!(
            classify_media("https://cdn.example.com/dash/manifest.mpd", None).as_deref(),
            Some("DASH")
        );
        assert_eq!(
            classify_media("https://cdn.example.com/movie_1080p.mp4", None).as_deref(),
            Some("MP4")
        );
        assert_eq!(
            classify_media("https://cdn.example.com/stream", Some("video/webm")).as_deref(),
            Some("WebM")
        );
        assert_eq!(
            classify_media("https://cdn.example.com/logo.png", Some("image/png")),
            None
        );
    }
}

