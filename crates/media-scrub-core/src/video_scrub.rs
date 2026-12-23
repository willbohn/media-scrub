use std::fs;
use std::process::Command;

use tempfile::TempDir;

use crate::audio_scrub::audio_filter_chain;
use crate::image_scrub::count_subslice;
use crate::{
    BinaryScrubResult, DetectedArtifact, MediaKind, ScrubError, ScrubOptions, ScrubPreset,
    ScrubReport,
};

/// Scrub a video container (MP4, MOV, MKV, WebM) including any embedded audio track.
pub fn scrub_video(
    bytes: &[u8],
    filename_hint: Option<&str>,
    opts: &ScrubOptions,
) -> Result<BinaryScrubResult, ScrubError> {
    if bytes.is_empty() {
        return Err(ScrubError::InvalidInput("empty video input".to_string()));
    }

    let detected_artifacts = inspect_video_metadata(bytes);
    let (in_ext, out_ext, mime) = detect_video_format(bytes, filename_hint);

    let tmp = TempDir::new()?;
    let in_path = tmp.path().join(format!("input.{in_ext}"));
    let out_path = tmp.path().join(format!("output.{out_ext}"));
    fs::write(&in_path, bytes)?;

    let ffmpeg = opts.effective_ffmpeg();
    let has_audio = probe_has_audio(ffmpeg, &in_path);

    let mut cmd = Command::new(ffmpeg);
    cmd.arg("-y")
        .arg("-hide_banner")
        .arg("-loglevel")
        .arg("error")
        .arg("-i")
        .arg(&in_path)
        .arg("-map")
        .arg("0:v:0");

    if has_audio {
        cmd.arg("-map").arg("0:a:0");
    }

    cmd.arg("-map_metadata")
        .arg("-1")
        .arg("-map_chapters")
        .arg("-1")
        .arg("-fflags")
        .arg("+bitexact")
        .arg("-flags:v")
        .arg("+bitexact");

    if has_audio {
        cmd.arg("-flags:a").arg("+bitexact");
    }

    let mut applied_transforms =
        vec!["strip_video_container_stream_and_chapter_metadata".to_string()];

    match opts.preset {
        ScrubPreset::MetadataOnly => {
            cmd.arg("-c").arg("copy");
            applied_transforms.push("stream_copy_metadata_stripped".to_string());
        }
        ScrubPreset::Balanced => {
            cmd.arg("-vf")
                .arg("crop=iw*0.99:ih*0.99,scale=iw/0.99:ih/0.99:flags=lanczos,scale=trunc(iw/2)*2:trunc(ih/2)*2,noise=alls=2:allf=t")
                .arg("-c:v")
                .arg("libx264")
                .arg("-crf")
                .arg("20")
                .arg("-preset")
                .arg("medium")
                .arg("-pix_fmt")
                .arg("yuv420p")
                .arg("-g")
                .arg("48");
            applied_transforms
                .push("video_attenuation_balanced_crop_resample_noise_h264".to_string());

            if has_audio {
                if let Some(af) = audio_filter_chain(ScrubPreset::Balanced) {
                    cmd.arg("-ar").arg("44100").arg("-af").arg(af);
                }
                cmd.arg("-c:a").arg("aac").arg("-b:a").arg("192k");
                applied_transforms.push("embedded_audio_attenuation_balanced_aac".to_string());
            }
        }
        ScrubPreset::Aggressive => {
            cmd.arg("-vf")
                .arg("crop=iw*0.97:ih*0.97,scale=iw/0.97:ih/0.97:flags=bicubic,scale=trunc(iw/2)*2:trunc(ih/2)*2,eq=gamma=1.02:contrast=1.01,noise=alls=5:allf=t+u,unsharp=3:3:0.3")
                .arg("-c:v")
                .arg("libx264")
                .arg("-crf")
                .arg("23")
                .arg("-preset")
                .arg("medium")
                .arg("-pix_fmt")
                .arg("yuv420p")
                .arg("-g")
                .arg("30");
            applied_transforms
                .push("video_attenuation_aggressive_crop_eq_noise_unsharp_h264".to_string());

            if has_audio {
                if let Some(af) = audio_filter_chain(ScrubPreset::Aggressive) {
                    cmd.arg("-ar").arg("44100").arg("-af").arg(af);
                }
                cmd.arg("-c:a").arg("aac").arg("-b:a").arg("160k");
                applied_transforms.push("embedded_audio_attenuation_aggressive_aac".to_string());
            }
        }
    }

    if out_ext == "mp4" {
        cmd.arg("-movflags").arg("+faststart");
    }

    cmd.arg(&out_path);

    let output = cmd.output().map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            ScrubError::FfmpegNotFound(ffmpeg.to_string())
        } else {
            ScrubError::Io(e)
        }
    })?;

    if !output.status.success() {
        return Err(ScrubError::FfmpegFailed {
            code: output.status.code(),
            stderr: String::from_utf8_lossy(&output.stderr).trim().to_string(),
        });
    }

    let out_bytes = fs::read(&out_path)?;
    applied_transforms.push(format!("clean_remux_{out_ext}"));

    let report = ScrubReport {
        kind: MediaKind::Video,
        preset: opts.preset,
        input_bytes: bytes.len(),
        output_bytes: out_bytes.len(),
        detected_artifacts,
        applied_transforms,
    };

    Ok(BinaryScrubResult {
        bytes: out_bytes,
        mime_type: mime.to_string(),
        extension: out_ext.to_string(),
        report,
    })
}

fn probe_has_audio(ffmpeg: &str, path: &std::path::Path) -> bool {
    let ffprobe = if ffmpeg.ends_with("ffmpeg") {
        format!("{}ffprobe", &ffmpeg[..ffmpeg.len() - "ffmpeg".len()])
    } else {
        "ffprobe".to_string()
    };

    if let Ok(out) = Command::new(&ffprobe)
        .arg("-v")
        .arg("error")
        .arg("-select_streams")
        .arg("a")
        .arg("-show_entries")
        .arg("stream=index")
        .arg("-of")
        .arg("csv=p=0")
        .arg(path)
        .output()
    {
        if out.status.success() {
            return !String::from_utf8_lossy(&out.stdout).trim().is_empty();
        }
    }

    if let Ok(out) = Command::new(ffmpeg)
        .arg("-hide_banner")
        .arg("-i")
        .arg(path)
        .output()
    {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return stderr.contains("Audio:");
    }

    false
}

/// Inspect raw video container bytes for metadata, XMP, and C2PA markers.
pub fn inspect_video_metadata(bytes: &[u8]) -> Vec<DetectedArtifact> {
    let mut found = Vec::new();

    let c2pa_hits = count_subslice(bytes, b"c2pa") + count_subslice(bytes, b"jumb");
    if c2pa_hits > 0 {
        found.push(DetectedArtifact {
            category: "c2pa".to_string(),
            detail: "C2PA / JUMBF provenance box".to_string(),
            count: c2pa_hits,
        });
    }

    let xmp_hits = count_subslice(bytes, b"http://ns.adobe.com/xap/1.0/")
        + count_subslice(bytes, b"<x:xmpmeta");
    if xmp_hits > 0 {
        found.push(DetectedArtifact {
            category: "xmp".to_string(),
            detail: "Embedded XMP metadata".to_string(),
            count: xmp_hits,
        });
    }

    let container_hits = count_subslice(bytes, b"udta")
        + count_subslice(bytes, b"\xa9too")
        + count_subslice(bytes, b"\xa9nam")
        + count_subslice(bytes, b"\xa9cmt")
        + count_subslice(bytes, b"Lavf");
    if container_hits > 0 {
        found.push(DetectedArtifact {
            category: "container_metadata".to_string(),
            detail: "Container / encoder / comment metadata atoms".to_string(),
            count: container_hits,
        });
    }

    found
}

fn detect_video_format(
    bytes: &[u8],
    filename_hint: Option<&str>,
) -> (&'static str, &'static str, &'static str) {
    if bytes.starts_with(&[0x1A, 0x45, 0xDF, 0xA3]) {
        if let Some(name) = filename_hint {
            if name.to_ascii_lowercase().ends_with(".webm") {
                return ("webm", "mp4", "video/mp4");
            }
        }
        return ("mkv", "mp4", "video/mp4");
    }
    if bytes.len() >= 8 && &bytes[4..8] == b"ftyp" {
        return ("mp4", "mp4", "video/mp4");
    }
    if let Some(name) = filename_hint {
        let lower = name.to_ascii_lowercase();
        if lower.ends_with(".mov") {
            return ("mov", "mp4", "video/mp4");
        }
        if lower.ends_with(".webm") {
            return ("webm", "mp4", "video/mp4");
        }
        if lower.ends_with(".mkv") {
            return ("mkv", "mp4", "video/mp4");
        }
    }
    ("mp4", "mp4", "video/mp4")
}
