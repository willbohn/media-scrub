use std::process::Command;

use image::{ImageBuffer, ImageFormat, Rgba};
use media_scrub_core::{
    inspect_image_metadata, scrub_audio, scrub_bundle, scrub_image, scrub_text,
    scrub_text_with_rewriter, scrub_video, BundleItem, BundleOutputItem, MediaKind, ScrubError,
    ScrubOptions, ScrubPreset, TextRewriter,
};
use tempfile::TempDir;

struct UppercaseRewriter;
impl TextRewriter for UppercaseRewriter {
    fn rewrite(&self, text: &str) -> Result<String, ScrubError> {
        Ok(text.to_uppercase())
    }
}

#[test]
fn text_strips_invisible_bidi_tags_and_homoglyphs() {
    // Mix zero-width space, bidi override, variation selector, Unicode tag, NBSP, and Cyrillic 'а'/'\u{043E}'
    let dirty = "H\u{200B}e\u{202E}l\u{FE0F}l\u{043E}\u{00A0}w\u{043E}rld\u{E0041}!";
    let opts = ScrubOptions::default();
    let res = scrub_text(dirty, &opts).expect("text scrub failed");

    assert_eq!(res.text, "Hello world!");
    assert_eq!(res.report.kind, MediaKind::Text);

    let cats: Vec<&str> = res
        .report
        .detected_artifacts
        .iter()
        .map(|a| a.category.as_str())
        .collect();
    assert!(cats.contains(&"zero_width"), "missing zero_width: {cats:?}");
    assert!(
        cats.contains(&"bidi_override"),
        "missing bidi_override: {cats:?}"
    );
    assert!(
        cats.contains(&"variation_selector"),
        "missing variation_selector: {cats:?}"
    );
    assert!(
        cats.contains(&"unicode_tag"),
        "missing unicode_tag: {cats:?}"
    );
    assert!(
        cats.contains(&"suspicious_whitespace"),
        "missing suspicious_whitespace: {cats:?}"
    );
    assert!(cats.contains(&"homoglyph"), "missing homoglyph: {cats:?}");

    // Test custom TextRewriter hook
    let rewritten =
        scrub_text_with_rewriter(dirty, &opts, Some(&UppercaseRewriter)).expect("rewriter failed");
    assert_eq!(rewritten.text, "HELLO WORLD!");
    assert!(rewritten
        .report
        .applied_transforms
        .iter()
        .any(|t| t == "custom_text_rewriter"));
}

fn make_png_with_injected_metadata() -> Vec<u8> {
    let img: ImageBuffer<Rgba<u8>, Vec<u8>> = ImageBuffer::from_fn(64, 64, |x, y| {
        Rgba([(x * 4) as u8, (y * 4) as u8, ((x + y) * 2) as u8, 255])
    });
    let mut png = Vec::new();
    let mut cursor = std::io::Cursor::new(&mut png);
    image::DynamicImage::ImageRgba8(img)
        .write_to(&mut cursor, ImageFormat::Png)
        .expect("encode png");

    // Insert synthetic tEXt (AI prompt) and caBX (C2PA/JUMBF) chunks right before IEND (last 12 bytes)
    let iend_start = png.len() - 12;
    let iend = png.split_off(iend_start);

    append_png_chunk(&mut png, b"tEXt", b"Software\0Adobe Photoshop 2026 Blur");
    append_png_chunk(&mut png, b"caBX", b"jumbc2pa_manifest_payload");
    append_png_chunk(&mut png, b"eXIf", b"Exif\0\0fake_exif_header");
    png.extend_from_slice(&iend);
    png
}

fn append_png_chunk(buf: &mut Vec<u8>, ctype: &[u8; 4], data: &[u8]) {
    buf.extend_from_slice(&(data.len() as u32).to_be_bytes());
    buf.extend_from_slice(ctype);
    buf.extend_from_slice(data);
    let crc = crc32(ctype, data);
    buf.extend_from_slice(&crc.to_be_bytes());
}

fn crc32(ctype: &[u8; 4], data: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &b in ctype.iter().chain(data.iter()) {
        crc ^= b as u32;
        for _ in 0..8 {
            if (crc & 1) != 0 {
                crc = (crc >> 1) ^ 0xEDB8_8320;
            } else {
                crc >>= 1;
            }
        }
    }
    !crc
}

fn make_jpeg_with_exif_xmp_com() -> Vec<u8> {
    let img: ImageBuffer<image::Rgb<u8>, Vec<u8>> = ImageBuffer::from_fn(64, 64, |x, y| {
        image::Rgb([(x * 3) as u8, (y * 3) as u8, 128])
    });
    let mut jpg = Vec::new();
    let mut cursor = std::io::Cursor::new(&mut jpg);
    image::DynamicImage::ImageRgb8(img)
        .write_to(&mut cursor, ImageFormat::Jpeg)
        .expect("encode jpeg");

    // Inject APP1 EXIF, APP1 XMP, and COM segments right after SOI (FF D8)
    let mut injected = Vec::new();
    injected.extend_from_slice(&jpg[..2]);
    append_jpeg_segment(&mut injected, 0xE1, b"Exif\0\0MM\0*fake_exif");
    append_jpeg_segment(
        &mut injected,
        0xE1,
        b"http://ns.adobe.com/xap/1.0/\0<x:xmpmeta>Photoshop</x:xmpmeta>",
    );
    append_jpeg_segment(&mut injected, 0xFE, b"Generated with SynthID test");
    injected.extend_from_slice(&jpg[2..]);
    injected
}

fn append_jpeg_segment(buf: &mut Vec<u8>, marker: u8, payload: &[u8]) {
    let len = (payload.len() + 2) as u16;
    buf.push(0xFF);
    buf.push(marker);
    buf.extend_from_slice(&len.to_be_bytes());
    buf.extend_from_slice(payload);
}

#[test]
fn image_png_and_jpeg_strip_metadata_across_all_presets() {
    let dirty_png = make_png_with_injected_metadata();
    let pre = inspect_image_metadata(&dirty_png);
    let pre_cats: Vec<&str> = pre.iter().map(|a| a.category.as_str()).collect();
    assert!(pre_cats.contains(&"c2pa"), "expected c2pa: {pre_cats:?}");
    assert!(pre_cats.contains(&"exif"), "expected exif: {pre_cats:?}");
    assert!(
        pre_cats.contains(&"png_text"),
        "expected png_text: {pre_cats:?}"
    );

    for preset in [
        ScrubPreset::MetadataOnly,
        ScrubPreset::Balanced,
        ScrubPreset::Aggressive,
    ] {
        let mut opts = ScrubOptions::with_preset(preset);
        opts.seed = Some(42);
        let res = scrub_image(&dirty_png, &opts).expect("png scrub failed");
        assert!(
            inspect_image_metadata(&res.bytes).is_empty(),
            "metadata remained after PNG scrub ({preset:?})"
        );
        let decoded = image::load_from_memory(&res.bytes).expect("scrubbed PNG must decode");
        assert_eq!(decoded.width(), 64);
        assert_eq!(decoded.height(), 64);
    }

    let dirty_jpg = make_jpeg_with_exif_xmp_com();
    let pre_jpg = inspect_image_metadata(&dirty_jpg);
    let pre_jpg_cats: Vec<&str> = pre_jpg.iter().map(|a| a.category.as_str()).collect();
    assert!(pre_jpg_cats.contains(&"exif"));
    assert!(pre_jpg_cats.contains(&"xmp"));
    assert!(pre_jpg_cats.contains(&"jpeg_com"));

    for preset in [
        ScrubPreset::MetadataOnly,
        ScrubPreset::Balanced,
        ScrubPreset::Aggressive,
    ] {
        let res =
            scrub_image(&dirty_jpg, &ScrubOptions::with_preset(preset)).expect("jpeg scrub failed");
        assert!(
            inspect_image_metadata(&res.bytes).is_empty(),
            "metadata remained after JPEG scrub ({preset:?})"
        );
        let decoded = image::load_from_memory(&res.bytes).expect("scrubbed JPEG must decode");
        assert_eq!(decoded.width(), 64);
        assert_eq!(decoded.height(), 64);
    }
}

fn generate_test_audio(dir: &std::path::Path, ext: &str) -> Vec<u8> {
    let path = dir.join(format!("sample.{ext}"));
    let status = Command::new("ffmpeg")
        .args([
            "-y",
            "-hide_banner",
            "-loglevel",
            "error",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440:duration=0.5",
            "-metadata",
            "title=AI_Generated_Track",
            "-metadata",
            "artist=SynthID_Bot",
            "-metadata",
            "comment=WatermarkTest",
        ])
        .arg(&path)
        .status()
        .expect("ffmpeg must be installed for audio tests");
    assert!(status.success(), "ffmpeg failed to generate {ext}");
    std::fs::read(&path).expect("read audio fixture")
}

fn ffprobe_tags(bytes: &[u8], ext: &str) -> String {
    let tmp = TempDir::new().unwrap();
    let p = tmp.path().join(format!("probe.{ext}"));
    std::fs::write(&p, bytes).unwrap();
    let out = Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-show_entries",
            "format_tags:stream_tags",
            "-of",
            "default=noprint_wrappers=1",
        ])
        .arg(&p)
        .output()
        .expect("ffprobe failed");
    assert!(
        out.status.success(),
        "ffprobe could not read scrubbed {ext}"
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[test]
fn audio_wav_and_mp3_strip_tags_and_attenuate() {
    let tmp = TempDir::new().unwrap();
    let wav = generate_test_audio(tmp.path(), "wav");
    let mp3 = generate_test_audio(tmp.path(), "mp3");

    for (bytes, hint, ext) in [(wav, "sample.wav", "wav"), (mp3, "sample.mp3", "mp3")] {
        for preset in [
            ScrubPreset::MetadataOnly,
            ScrubPreset::Balanced,
            ScrubPreset::Aggressive,
        ] {
            let res = scrub_audio(&bytes, Some(hint), &ScrubOptions::with_preset(preset))
                .expect("audio scrub failed");
            assert!(!res.bytes.is_empty());
            let tags = ffprobe_tags(&res.bytes, ext);
            assert!(
                !tags.contains("AI_Generated_Track") && !tags.contains("SynthID_Bot"),
                "tags leaked in {ext} ({preset:?}): {tags}"
            );
        }
    }
}

fn generate_test_video(dir: &std::path::Path, with_audio: bool) -> Vec<u8> {
    let name = if with_audio {
        "with_audio.mp4"
    } else {
        "silent.mp4"
    };
    let path = dir.join(name);
    let mut cmd = Command::new("ffmpeg");
    cmd.args([
        "-y",
        "-hide_banner",
        "-loglevel",
        "error",
        "-f",
        "lavfi",
        "-i",
        "testsrc=duration=0.5:size=128x96:rate=15",
    ]);
    if with_audio {
        cmd.args(["-f", "lavfi", "-i", "sine=frequency=440:duration=0.5"]);
    }
    cmd.args([
        "-c:v",
        "libx264",
        "-pix_fmt",
        "yuv420p",
        "-metadata",
        "title=AI_Video_Sample",
        "-metadata",
        "comment=SynthID_Video_Watermark",
    ]);
    if with_audio {
        cmd.args(["-c:a", "aac"]);
    }
    cmd.arg(&path);

    let status = cmd
        .status()
        .expect("ffmpeg must be installed for video tests");
    assert!(status.success(), "ffmpeg failed to generate {name}");
    std::fs::read(&path).expect("read video fixture")
}

#[test]
fn video_with_and_without_audio_strips_metadata_and_attenuates() {
    let tmp = TempDir::new().unwrap();
    let vid_audio = generate_test_video(tmp.path(), true);
    let vid_silent = generate_test_video(tmp.path(), false);

    for (bytes, label, expect_audio) in [
        (vid_audio, "with_audio.mp4", true),
        (vid_silent, "silent.mp4", false),
    ] {
        for preset in [
            ScrubPreset::MetadataOnly,
            ScrubPreset::Balanced,
            ScrubPreset::Aggressive,
        ] {
            let res = scrub_video(&bytes, Some(label), &ScrubOptions::with_preset(preset))
                .expect("video scrub failed");
            assert!(!res.bytes.is_empty());
            let tags = ffprobe_tags(&res.bytes, "mp4");
            assert!(
                !tags.contains("AI_Video_Sample") && !tags.contains("SynthID_Video_Watermark"),
                "video tags leaked in {label} ({preset:?}): {tags}"
            );

            if expect_audio && preset != ScrubPreset::MetadataOnly {
                assert!(
                    res.report
                        .applied_transforms
                        .iter()
                        .any(|t| t.contains("embedded_audio_attenuation")),
                    "expected embedded audio attenuation transform"
                );
            }
        }
    }
}

#[test]
fn bundle_scrubs_mixed_text_image_audio_video() {
    let tmp = TempDir::new().unwrap();
    let items = vec![
        BundleItem::Text {
            id: "caption".to_string(),
            content: "Check\u{200B} this\u{00A0}out!".to_string(),
        },
        BundleItem::Image {
            id: "photo".to_string(),
            filename: Some("photo.png".to_string()),
            bytes: make_png_with_injected_metadata(),
        },
        BundleItem::Audio {
            id: "clip".to_string(),
            filename: Some("clip.wav".to_string()),
            bytes: generate_test_audio(tmp.path(), "wav"),
        },
        BundleItem::Video {
            id: "reel".to_string(),
            filename: Some("reel.mp4".to_string()),
            bytes: generate_test_video(tmp.path(), true),
        },
    ];

    let res = scrub_bundle(items, &ScrubOptions::with_preset(ScrubPreset::Balanced))
        .expect("bundle scrub failed");
    assert_eq!(res.items.len(), 4);
    assert_eq!(res.reports.len(), 4);

    match &res.items[0] {
        BundleOutputItem::Text { id, result } => {
            assert_eq!(id, "caption");
            assert_eq!(result.text, "Check this out!");
        }
        _ => panic!("expected text item"),
    }
}
