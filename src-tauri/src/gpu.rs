use crate::engines::{make_hidden_command, resolve_binary};
use crate::models::GpuCapabilities;
use crate::state::AppState;
use std::path::Path;

/// Probes whether a specific FFmpeg hardware encoder actually works on this Windows GPU/driver
/// by running an instantaneous 1-frame null encode.
async fn test_encoder(ffmpeg_path: &Path, encoder: &str) -> bool {
    let result = tokio::time::timeout(
        std::time::Duration::from_secs(6),
        make_hidden_command(ffmpeg_path.to_string_lossy().as_ref())
            .args([
                "-hide_banner",
                "-loglevel",
                "error",
                "-f",
                "lavfi",
                "-i",
                "color=c=black:s=256x256:d=0.05:r=25",
                "-frames:v",
                "1",
                "-c:v",
                encoder,
                "-f",
                "null",
                "-",
            ])
            .output(),
    )
    .await;

    match result {
        Ok(Ok(output)) => output.status.success(),
        _ => false,
    }
}

async fn detect_windows_gpu_names() -> Vec<String> {
    let out = make_hidden_command("powershell")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "Get-CimInstance Win32_VideoController | Select-Object -ExpandProperty Name",
        ])
        .output()
        .await;

    match out {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout)
            .lines()
            .map(|l| l.trim().to_string())
            .filter(|l| !l.is_empty())
            .collect(),
        _ => vec![],
    }
}

pub async fn probe_gpu_capabilities(state: &AppState) -> GpuCapabilities {
    let settings = state.settings.read().await.clone();
    let detected_gpus = detect_windows_gpu_names().await;

    let (ffmpeg_opt, _) = resolve_binary("ffmpeg", &settings.custom_ffmpeg_path, &state.bin_dir);
    let Some(ffmpeg_path) = ffmpeg_opt else {
        return GpuCapabilities {
            detected_gpus,
            recommended_backend: "cpu".to_string(),
            ..Default::default()
        };
    };

    // Quick check of compiled encoders in ffmpeg first to avoid unnecessary process spawns
    let enc_list = make_hidden_command(ffmpeg_path.to_string_lossy().as_ref())
        .args(["-hide_banner", "-encoders"])
        .output()
        .await
        .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
        .unwrap_or_default();

    let has = |name: &str| enc_list.contains(name);

    // Probe candidate hardware encoders concurrently for near-instant startup
    let (
        nvenc_h264,
        nvenc_hevc,
        nvenc_av1,
        amf_h264,
        amf_hevc,
        amf_av1,
        qsv_h264,
        qsv_hevc,
        qsv_av1,
    ) = tokio::join!(
        async { has("h264_nvenc") && test_encoder(&ffmpeg_path, "h264_nvenc").await },
        async { has("hevc_nvenc") && test_encoder(&ffmpeg_path, "hevc_nvenc").await },
        async { has("av1_nvenc") && test_encoder(&ffmpeg_path, "av1_nvenc").await },
        async { has("h264_amf") && test_encoder(&ffmpeg_path, "h264_amf").await },
        async { has("hevc_amf") && test_encoder(&ffmpeg_path, "hevc_amf").await },
        async { has("av1_amf") && test_encoder(&ffmpeg_path, "av1_amf").await },
        async { has("h264_qsv") && test_encoder(&ffmpeg_path, "h264_qsv").await },
        async { has("hevc_qsv") && test_encoder(&ffmpeg_path, "hevc_qsv").await },
        async { has("av1_qsv") && test_encoder(&ffmpeg_path, "av1_qsv").await },
    );

    let recommended_backend = if nvenc_h264 || nvenc_hevc {
        "nvenc"
    } else if amf_h264 || amf_hevc {
        "amf"
    } else if qsv_h264 || qsv_hevc {
        "qsv"
    } else {
        "cpu"
    }
    .to_string();

    let caps = GpuCapabilities {
        nvenc_h264,
        nvenc_hevc,
        nvenc_av1,
        amf_h264,
        amf_hevc,
        amf_av1,
        qsv_h264,
        qsv_hevc,
        qsv_av1,
        detected_gpus,
        recommended_backend,
    };

    *state.gpu.write().await = caps.clone();
    caps
}
