# StreamForge — Windows 11 Web Video Downloader & Encoder

A high-performance, native Windows 11 desktop application built with **Tauri v2 (Rust)** and **React + TypeScript (Windows 11 Fluent Design with Mica)**, combining the power of **yt-dlp**, **aria2c**, **FFmpeg**, and a **built-in WebView2 Login Browser & Stream Sniffer**.

## Key Features

- **Paste Any Video or Playlist Link**: Direct quick-paste bar and multi-line batch URL modal supporting 1,000+ sites plus raw HLS (`.m3u8`), DASH (`.mpd`), MP4, WebM, MKV, MOV, and audio streams.
- **Recognizes Every Format**: Full stream inspector listing every resolution, FPS, video/audio codec, container, bitrate, file size, and protocol, alongside smart quality presets (4K, 1440p, 1080p, 720p, Best, Audio-Only).
- **Hybrid Logged-in Session & Stream Sniffer**:
  - **Built-in WebView2 Login Browser**: Sign into any website in a persistent profile; extracts all session cookies (including `HttpOnly`) cleanly into a Netscape cookie file (bypassing Chromium Windows App-Bound Encryption) AND sniffs live `.m3u8` / `.mpd` / `.mp4` / `.webm` streams like VideoDownloadHelper & Ant Video Downloader.
  - **Desktop Browser Cookie Import**: Direct support for Firefox, Edge, Chrome, Brave, Opera, Vivaldi, or `cookies.txt`.
- **Automatic Post-Download Re-Encoding**: When adding any video download, StreamForge asks whether to automatically re-encode it right after the download finishes with full codec/resolution/FPS/audio/subtitle options.
- **Dedicated FFmpeg Encoding Studio & Queue**:
  - Auto-detects working GPU hardware encoders (**NVIDIA NVENC**, **AMD AMF**, **Intel QuickSync**) with CPU fallback (`libx265`, `libx264`, `libsvtav1`, `libvpx-vp9`).
  - Full controls for Container (MP4/MKV/WebM/MOV/AVI/MP3/M4A/FLAC/Opus), Video Codec (HEVC/H.264/AV1/VP9/ProRes/Copy), CRF/CQ or Bitrate, Preset, 10-bit, Resolution, FPS, Audio Codec/Bitrate/Channels, Subtitles (Keep/Burn-in/Attach External/Strip), Metadata & FastStart, plus live FFmpeg command preview.
  - **Custom Encoding Presets**: Save, apply, overwrite, and delete your own reusable FFmpeg presets across both the Encoding tab and the post-download auto-encode panel.
  - Separate Encoding Queue with live FPS, speed multiplier, ETA, and file-size savings.
- **Efficiency, Stability & Windows 11 Integration**:
  - Multi-slot concurrent download & encode queues with Pause/Resume, Priority, Global Speed Limit, `aria2c` 16-connection acceleration, and HLS/DASH concurrent fragments.
  - Persistent queues across restarts, Windows 11 Fluent Dark/Light Mica UI, System Tray controls, Windows Toast Notifications, and optional Sleep/Hibernate/Shutdown when all jobs complete.
  - One-click & automatic Engine Installer/Updater for `yt-dlp`, `ffmpeg`/`ffprobe`, and `aria2c`: checks `C:\Tools\...` first, installs missing tools into `C:\Tools\<tool>\`, and automatically falls back to `%LOCALAPPDATA%\StreamForge\bin` on error.

## Development & Packaging

```powershell
# Install frontend dependencies
npm install

# Run in development mode (auto-initializes Visual Studio MSVC environment if needed)
powershell -ExecutionPolicy Bypass -File scripts/dev.ps1

# Build Windows release executable + NSIS (.exe) & MSI installers
npm run tauri:build

# Build standalone portable single-folder ZIP package
npm run package:portable
```
