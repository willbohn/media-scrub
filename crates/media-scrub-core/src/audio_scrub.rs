use std::fs;
use std::process::Command;

use tempfile::TempDir;

use crate::image_scrub::count_subslice;
use crate::{
    BinaryScrubResult, DetectedArtifact, MediaKind, ScrubError, ScrubOptions, ScrubPreset,
    ScrubReport,
};

/// Audio attenuation filter chain shared by standalone audio and embedded video audio.
pub(crate) fn audio_filter_chain(preset: ScrubPreset) -> Option<&'static str> {
    match preset {
        ScrubPreset::MetadataOnly => None,
        ScrubPreset::Balanced => Some(
            "highpass=f=22,lowpass=f=19500,asetrate=44100*1.002,aresample=44100:dither_method=triangular,atempo=0.998004",
        ),
        ScrubPreset::Aggressive => Some(
            "highpass=f=35,lowpass=f=17500,asetrate=44100*1.006,aresample=32000,aresample=44100:dither_method=triangular,atempo=0.994036,equalizer=f=3000:t=q:w=1.5:g=0.8",
        ),
    }
}

/// Scrub standalone audio (WAV, MP3, FLAC, OGG, M4A/AAC, Opus):
/// - Strips ID3, Vorbis comments, MP4 atoms, RIFF INFO/bext/iXML, and C2PA markers.
/// - For MetadataOnly WAV inputs, works in pure Rust without requiring ffmpeg.
/// - For Balanced/Aggressive presets and compressed formats, invokes ffmpeg.
pub fn scrub_audio(
    bytes: &[u8],
    filename_hint: Option<&str>,
    opts: &ScrubOptions,
) -> Result<BinaryScrubResult, ScrubError> {
    if bytes.is_empty() {
        return Err(ScrubError::InvalidInput("empty audio input".to_string()));
    }

    let detected_artifacts = inspect_audio_metadata(bytes);
    let (ext, mime, codec_args) = detect_audio_format(bytes, filename_hint);

    if ext == "wav" && opts.preset == ScrubPreset::MetadataOnly {
        if let Some(clean_wav) = strip_wav_metadata_pure_rust(bytes) {
            let report = ScrubReport {
                kind: MediaKind::Audio,
                preset: opts.preset,
                input_bytes: bytes.len(),
                output_bytes: clean_wav.len(),
                detected_artifacts,
                applied_transforms: vec!["strip_riff_wav_metadata_chunks".to_string()],
            };
            return Ok(BinaryScrubResult {
                bytes: clean_wav,
                mime_type: mime.to_string(),
                extension: ext.to_string(),
                report,
            });
        }
    }

    let tmp = TempDir::new()?;
    let in_path = tmp.path().join(format!("input.{ext}"));
    let out_path = tmp.path().join(format!("output.{ext}"));
    fs::write(&in_path, bytes)?;

    let ffmpeg = opts.effective_ffmpeg();
    let mut cmd = Command::new(ffmpeg);
    cmd.arg("-y")
        .arg("-hide_banner")
        .arg("-loglevel")
        .arg("error")
        .arg("-i")
        .arg(&in_path)
        .arg("-map")
        .arg("0:a:0")
        .arg("-map_metadata")
        .arg("-1")
        .arg("-map_chapters")
        .arg("-1")
        .arg("-fflags")
        .arg("+bitexact")
        .arg("-flags:a")
        .arg("+bitexact");

    let mut applied_transforms = vec!["strip_audio_container_and_stream_tags".to_string()];

    if let Some(af) = audio_filter_chain(opts.preset) {
        cmd.arg("-ar").arg("44100").arg("-af").arg(af);
        applied_transforms.push(match opts.preset {
            ScrubPreset::Balanced => "audio_attenuation_balanced_pitch_resample_dither".to_string(),
            ScrubPreset::Aggressive => {
                "audio_attenuation_aggressive_32k_roundtrip_pitch_eq_dither".to_string()
            }
            ScrubPreset::MetadataOnly => unreachable!(),
        });
    }

    for arg in codec_args {
        cmd.arg(arg);
    }
    if ext == "mp3" {
        cmd.arg("-write_id3v1")
            .arg("0")
            .arg("-id3v2_version")
            .arg("0");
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
    applied_transforms.push(format!("clean_reencode_{ext}"));

    let report = ScrubReport {
        kind: MediaKind::Audio,
        preset: opts.preset,
        input_bytes: bytes.len(),
        output_bytes: out_bytes.len(),
        detected_artifacts,
        applied_transforms,
    };

    Ok(BinaryScrubResult {
        bytes: out_bytes,
        mime_type: mime.to_string(),
        extension: ext.to_string(),
        report,
    })
}

/// Inspect raw audio bytes for common metadata and provenance tags.
pub fn inspect_audio_metadata(bytes: &[u8]) -> Vec<DetectedArtifact> {
    let mut found = Vec::new();

    if bytes.starts_with(b"ID3") {
        found.push(DetectedArtifact {
            category: "id3v2".to_string(),
            detail: "ID3v2 audio tag header".to_string(),
            count: 1,
        });
    }
    if bytes.len() >= 128 && &bytes[bytes.len() - 128..bytes.len() - 125] == b"TAG" {
        found.push(DetectedArtifact {
            category: "id3v1".to_string(),
            detail: "ID3v1 trailing audio tag".to_string(),
            count: 1,
        });
    }
    if bytes.starts_with(b"RIFF") && bytes.len() >= 12 && &bytes[8..12] == b"WAVE" {
        let info_hits = count_subslice(bytes, b"LIST")
            + count_subslice(bytes, b"bext")
            + count_subslice(bytes, b"iXML");
        if info_hits > 0 {
            found.push(DetectedArtifact {
                category: "riff_metadata".to_string(),
                detail: "RIFF/WAV LIST/INFO/bext/iXML metadata chunks".to_string(),
                count: info_hits,
            });
        }
    }
    if bytes.starts_with(b"OggS") || bytes.starts_with(b"fLaC") {
        let vorbis_hits = count_subslice(bytes, b"Lavf")
            + count_subslice(bytes, b"ENCODER=")
            + count_subslice(bytes, b"TITLE=")
            + count_subslice(bytes, b"COMMENT=");
        if vorbis_hits > 0 {
            found.push(DetectedArtifact {
                category: "vorbis_comment".to_string(),
                detail: "Vorbis/FLAC comment metadata".to_string(),
                count: vorbis_hits,
            });
        }
    }
    let c2pa_hits = count_subslice(bytes, b"c2pa") + count_subslice(bytes, b"jumb");
    if c2pa_hits > 0 {
        found.push(DetectedArtifact {
            category: "c2pa".to_string(),
            detail: "C2PA / JUMBF provenance box".to_string(),
            count: c2pa_hits,
        });
    }
    let mp4_hits = count_subslice(bytes, b"udta") + count_subslice(bytes, b"\xa9too");
    if mp4_hits > 0 {
        found.push(DetectedArtifact {
            category: "mp4_atoms".to_string(),
            detail: "MP4/M4A metadata atoms (udta/too)".to_string(),
            count: mp4_hits,
        });
    }

    found
}

fn detect_audio_format(
    bytes: &[u8],
    filename_hint: Option<&str>,
) -> (&'static str, &'static str, Vec<&'static str>) {
    if bytes.starts_with(b"RIFF") && bytes.len() >= 12 && &bytes[8..12] == b"WAVE" {
        return ("wav", "audio/wav", vec!["-c:a", "pcm_s16le"]);
    }
    if bytes.starts_with(b"fLaC") {
        return ("flac", "audio/flac", vec!["-c:a", "flac"]);
    }
    if bytes.starts_with(b"OggS") {
        return ("ogg", "audio/ogg", vec!["-c:a", "libvorbis", "-q:a", "5"]);
    }
    if bytes.starts_with(b"ID3")
        || (bytes.len() >= 2 && bytes[0] == 0xFF && (bytes[1] & 0xE0) == 0xE0)
    {
        return (
            "mp3",
            "audio/mpeg",
            vec!["-c:a", "libmp3lame", "-b:a", "192k"],
        );
    }
    if bytes.len() >= 8 && &bytes[4..8] == b"ftyp" {
        return ("m4a", "audio/mp4", vec!["-c:a", "aac", "-b:a", "192k"]);
    }

    if let Some(name) = filename_hint {
        let lower = name.to_ascii_lowercase();
        if lower.ends_with(".wav") {
            return ("wav", "audio/wav", vec!["-c:a", "pcm_s16le"]);
        }
        if lower.ends_with(".mp3") {
            return (
                "mp3",
                "audio/mpeg",
                vec!["-c:a", "libmp3lame", "-b:a", "192k"],
            );
        }
        if lower.ends_with(".flac") {
            return ("flac", "audio/flac", vec!["-c:a", "flac"]);
        }
        if lower.ends_with(".ogg") || lower.ends_with(".oga") {
            return ("ogg", "audio/ogg", vec!["-c:a", "libvorbis", "-q:a", "5"]);
        }
        if lower.ends_with(".m4a") || lower.ends_with(".aac") {
            return ("m4a", "audio/mp4", vec!["-c:a", "aac", "-b:a", "192k"]);
        }
    }

    ("wav", "audio/wav", vec!["-c:a", "pcm_s16le"])
}

/// Pure-Rust RIFF/WAV metadata stripper: keeps only fmt and data chunks.
fn strip_wav_metadata_pure_rust(bytes: &[u8]) -> Option<Vec<u8>> {
    if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return None;
    }

    let mut fmt_chunk: Option<&[u8]> = None;
    let mut data_chunk: Option<&[u8]> = None;
    let mut pos = 12usize;

    while pos + 8 <= bytes.len() {
        let id = &bytes[pos..pos + 4];
        let size = u32::from_le_bytes([
            bytes[pos + 4],
            bytes[pos + 5],
            bytes[pos + 6],
            bytes[pos + 7],
        ]) as usize;
        let payload_start = pos + 8;
        let payload_end = payload_start.checked_add(size)?;
        if payload_end > bytes.len() {
            return None;
        }
        if id == b"fmt " {
            fmt_chunk = Some(&bytes[payload_start..payload_end]);
        } else if id == b"data" {
            data_chunk = Some(&bytes[payload_start..payload_end]);
        }
        pos = payload_end + (size & 1);
    }

    let fmt = fmt_chunk?;
    let data = data_chunk?;

    let fmt_pad = fmt.len() & 1;
    let data_pad = data.len() & 1;
    let riff_size = 4 + (8 + fmt.len() + fmt_pad) + (8 + data.len() + data_pad);

    let mut out = Vec::with_capacity(8 + riff_size);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(riff_size as u32).to_le_bytes());
    out.extend_from_slice(b"WAVE");

    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&(fmt.len() as u32).to_le_bytes());
    out.extend_from_slice(fmt);
    if fmt_pad == 1 {
        out.push(0);
    }

    out.extend_from_slice(b"data");
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(data);
    if data_pad == 1 {
        out.push(0);
    }

    Some(out)
}
