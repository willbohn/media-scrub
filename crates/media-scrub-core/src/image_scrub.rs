use std::io::Cursor;

use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::PngEncoder;
use image::imageops::{self, FilterType};
use image::{ColorType, DynamicImage, ImageEncoder, ImageFormat, RgbaImage};

use crate::{
    BinaryScrubResult, DetectedArtifact, MediaKind, ScrubError, ScrubOptions, ScrubPreset,
    ScrubReport,
};

/// Scrub an image (PNG, JPEG, WebP, GIF, BMP, TIFF):
/// 1. Inspects raw bytes for provenance/metadata chunks (C2PA/JUMBF, EXIF, XMP,
///    IPTC, PNG text chunks, JPEG comments, ICC profiles).
/// 2. Fully decodes pixels and discards all non-pixel metadata/provenance.
/// 3. Applies preset-configured signal attenuation passes (Balanced or
///    Aggressive) targeting invisible watermarks (SynthID, Stable Signature,
///    Tree-Ring) before cleanly re-encoding.
pub fn scrub_image(bytes: &[u8], opts: &ScrubOptions) -> Result<BinaryScrubResult, ScrubError> {
    if bytes.is_empty() {
        return Err(ScrubError::InvalidInput("empty image input".to_string()));
    }

    let detected_artifacts = inspect_image_metadata(bytes);
    let format = image::guess_format(bytes)
        .map_err(|e| ScrubError::UnsupportedFormat(format!("image format: {e}")))?;

    let decoded = image::load_from_memory_with_format(bytes, format)
        .map_err(|e| ScrubError::Image(e.to_string()))?;

    let seed = opts.seed.unwrap_or_else(|| fnv1a_64(bytes));
    let mut applied_transforms = vec!["full_pixel_decode_strip_metadata".to_string()];

    let processed = match opts.preset {
        ScrubPreset::MetadataOnly => decoded,
        ScrubPreset::Balanced => {
            let mut rgba = decoded.to_rgba8();
            rgba = subtle_crop_and_resample(&rgba, 0.005, FilterType::Lanczos3);
            applied_transforms.push("subtle_edge_crop_lanczos_resample_0.5pct".to_string());
            apply_ycbcr_micro_perturbation(&mut rgba, 2, seed);
            applied_transforms.push("ycbcr_micro_perturbation_amp2".to_string());
            DynamicImage::ImageRgba8(rgba)
        }
        ScrubPreset::Aggressive => {
            let mut rgba = decoded.to_rgba8();
            rgba = subtle_crop_and_resample(&rgba, 0.015, FilterType::CatmullRom);
            applied_transforms.push("edge_crop_bicubic_resample_1.5pct".to_string());
            rgba = double_resample(&rgba, 0.96);
            applied_transforms.push("double_resample_96pct_roundtrip".to_string());
            apply_gamma_jitter(&mut rgba, 1.02);
            applied_transforms.push("gamma_jitter_1.02".to_string());
            apply_ycbcr_micro_perturbation(&mut rgba, 5, seed);
            applied_transforms.push("ycbcr_micro_perturbation_amp5".to_string());
            let blurred = imageops::blur(&rgba, 0.45);
            let sharpened = unsharp_blend(&rgba, &blurred, 0.35);
            applied_transforms.push("mild_gaussian_unsharp_pass".to_string());
            DynamicImage::ImageRgba8(sharpened)
        }
    };

    let (encoded, mime_type, extension) = encode_clean(&processed, format, opts)?;
    applied_transforms.push(format!("clean_reencode_{extension}"));

    let report = ScrubReport {
        kind: MediaKind::Image,
        preset: opts.preset,
        input_bytes: bytes.len(),
        output_bytes: encoded.len(),
        detected_artifacts,
        applied_transforms,
    };

    Ok(BinaryScrubResult {
        bytes: encoded,
        mime_type,
        extension,
        report,
    })
}

fn encode_clean(
    img: &DynamicImage,
    format: ImageFormat,
    opts: &ScrubOptions,
) -> Result<(Vec<u8>, String, String), ScrubError> {
    let mut out = Vec::new();
    match format {
        ImageFormat::Jpeg => {
            let rgb = img.to_rgb8();
            let quality = opts.effective_jpeg_quality();
            let mut enc = JpegEncoder::new_with_quality(&mut out, quality);
            enc.encode(
                rgb.as_raw(),
                rgb.width(),
                rgb.height(),
                ColorType::Rgb8.into(),
            )
            .map_err(|e| ScrubError::Image(e.to_string()))?;
            Ok((out, "image/jpeg".to_string(), "jpg".to_string()))
        }
        ImageFormat::WebP => {
            let mut cursor = Cursor::new(&mut out);
            img.write_to(&mut cursor, ImageFormat::WebP)
                .map_err(|e| ScrubError::Image(e.to_string()))?;
            Ok((out, "image/webp".to_string(), "webp".to_string()))
        }
        _ => {
            let rgba = img.to_rgba8();
            let enc = PngEncoder::new(&mut out);
            enc.write_image(
                rgba.as_raw(),
                rgba.width(),
                rgba.height(),
                ColorType::Rgba8.into(),
            )
            .map_err(|e| ScrubError::Image(e.to_string()))?;
            Ok((out, "image/png".to_string(), "png".to_string()))
        }
    }
}

fn subtle_crop_and_resample(img: &RgbaImage, frac: f32, filter: FilterType) -> RgbaImage {
    let (w, h) = img.dimensions();
    if w < 16 || h < 16 {
        return img.clone();
    }
    let dx = ((w as f32 * frac).round() as u32).max(1).min(w / 8);
    let dy = ((h as f32 * frac).round() as u32).max(1).min(h / 8);
    let cropped = imageops::crop_imm(img, dx, dy, w - 2 * dx, h - 2 * dy).to_image();
    imageops::resize(&cropped, w, h, filter)
}

fn double_resample(img: &RgbaImage, scale: f32) -> RgbaImage {
    let (w, h) = img.dimensions();
    if w < 32 || h < 32 {
        return img.clone();
    }
    let nw = ((w as f32 * scale).round() as u32).max(16);
    let nh = ((h as f32 * scale).round() as u32).max(16);
    let down = imageops::resize(img, nw, nh, FilterType::Triangle);
    imageops::resize(&down, w, h, FilterType::Lanczos3)
}

fn apply_gamma_jitter(img: &mut RgbaImage, gamma: f32) {
    let mut lut = [0u8; 256];
    for (i, entry) in lut.iter_mut().enumerate() {
        let norm = (i as f32) / 255.0;
        let mapped = (norm.powf(gamma) * 255.0).round().clamp(0.0, 255.0) as u8;
        *entry = mapped;
    }
    for px in img.pixels_mut() {
        px[0] = lut[px[0] as usize];
        px[1] = lut[px[1] as usize];
        px[2] = lut[px[2] as usize];
    }
}

fn apply_ycbcr_micro_perturbation(img: &mut RgbaImage, max_amp: i16, seed: u64) {
    let mut state = seed ^ 0x9E37_79B9_7F4A_7C15;
    let span = (2 * max_amp + 1) as u64;
    for px in img.pixels_mut() {
        let r = px[0] as f32;
        let g = px[1] as f32;
        let b = px[2] as f32;

        let mut y = 0.299 * r + 0.587 * g + 0.114 * b;
        let mut cb = -0.168736 * r - 0.331264 * g + 0.5 * b + 128.0;
        let mut cr = 0.5 * r - 0.418688 * g - 0.081312 * b + 128.0;

        let dy = ((xorshift64(&mut state) % span) as i16 - max_amp) as f32;
        let dcb = ((xorshift64(&mut state) % span) as i16 - max_amp) as f32 * 0.5;
        let dcr = ((xorshift64(&mut state) % span) as i16 - max_amp) as f32 * 0.5;

        y = (y + dy).clamp(0.0, 255.0);
        cb = (cb + dcb).clamp(0.0, 255.0);
        cr = (cr + dcr).clamp(0.0, 255.0);

        let nr = y + 1.402 * (cr - 128.0);
        let ng = y - 0.344136 * (cb - 128.0) - 0.714136 * (cr - 128.0);
        let nb = y + 1.772 * (cb - 128.0);

        px[0] = nr.round().clamp(0.0, 255.0) as u8;
        px[1] = ng.round().clamp(0.0, 255.0) as u8;
        px[2] = nb.round().clamp(0.0, 255.0) as u8;
    }
}

fn unsharp_blend(orig: &RgbaImage, blurred: &RgbaImage, amount: f32) -> RgbaImage {
    let mut out = orig.clone();
    for (o, b) in out.pixels_mut().zip(blurred.pixels()) {
        for c in 0..3 {
            let val = o[c] as f32 + amount * (o[c] as f32 - b[c] as f32);
            o[c] = val.round().clamp(0.0, 255.0) as u8;
        }
    }
    out
}

/// Inspect raw image bytes for known provenance and metadata markers before stripping.
pub fn inspect_image_metadata(bytes: &[u8]) -> Vec<DetectedArtifact> {
    let mut found = Vec::new();

    let c2pa_hits = count_subslice(bytes, b"c2pa")
        + count_subslice(bytes, b"jumb")
        + count_subslice(bytes, b"caBX");
    if c2pa_hits > 0 {
        found.push(DetectedArtifact {
            category: "c2pa".to_string(),
            detail: "C2PA / JUMBF Content Credentials provenance box".to_string(),
            count: c2pa_hits,
        });
    }

    let exif_hits = count_subslice(bytes, b"Exif\0\0") + count_subslice(bytes, b"eXIf");
    if exif_hits > 0 {
        found.push(DetectedArtifact {
            category: "exif".to_string(),
            detail: "EXIF camera/editor metadata".to_string(),
            count: exif_hits,
        });
    }

    let xmp_hits = count_subslice(bytes, b"http://ns.adobe.com/xap/1.0/")
        + count_subslice(bytes, b"<x:xmpmeta");
    if xmp_hits > 0 {
        found.push(DetectedArtifact {
            category: "xmp".to_string(),
            detail: "Adobe XMP / Photoshop history metadata".to_string(),
            count: xmp_hits,
        });
    }

    let iptc_hits = count_subslice(bytes, b"Photoshop 3.0") + count_subslice(bytes, b"8BIM");
    if iptc_hits > 0 {
        found.push(DetectedArtifact {
            category: "iptc".to_string(),
            detail: "IPTC / Photoshop 8BIM metadata".to_string(),
            count: iptc_hits,
        });
    }

    if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        let mut png_text_chunks = 0usize;
        let mut icc_chunks = 0usize;
        let mut pos = 8usize;
        while pos + 12 <= bytes.len() {
            let len = u32::from_be_bytes([
                bytes[pos],
                bytes[pos + 1],
                bytes[pos + 2],
                bytes[pos + 3],
            ]) as usize;
            let ctype = &bytes[pos + 4..pos + 8];
            if ctype == b"tEXt" || ctype == b"zTXt" || ctype == b"iTXt" {
                png_text_chunks += 1;
            } else if ctype == b"iCCP" {
                icc_chunks += 1;
            }
            let next = pos.saturating_add(12).saturating_add(len);
            if next <= pos || next > bytes.len() {
                break;
            }
            pos = next;
        }
        if png_text_chunks > 0 {
            found.push(DetectedArtifact {
                category: "png_text".to_string(),
                detail: "PNG tEXt/zTXt/iTXt metadata chunks".to_string(),
                count: png_text_chunks,
            });
        }
        if icc_chunks > 0 {
            found.push(DetectedArtifact {
                category: "icc_profile".to_string(),
                detail: "Embedded ICC color profile".to_string(),
                count: icc_chunks,
            });
        }
    }

    if bytes.starts_with(&[0xFF, 0xD8]) {
        let mut com_count = 0usize;
        let mut pos = 2usize;
        while pos + 4 <= bytes.len() {
            if bytes[pos] != 0xFF {
                break;
            }
            let marker = bytes[pos + 1];
            if marker == 0xDA || marker == 0xD9 {
                break;
            }
            if marker == 0xFE {
                com_count += 1;
            }
            if matches!(marker, 0xD0..=0xD7 | 0x01) {
                pos += 2;
                continue;
            }
            let seg_len = u16::from_be_bytes([bytes[pos + 2], bytes[pos + 3]]) as usize;
            if seg_len < 2 {
                break;
            }
            pos = pos.saturating_add(2).saturating_add(seg_len);
        }
        if com_count > 0 {
            found.push(DetectedArtifact {
                category: "jpeg_com".to_string(),
                detail: "JPEG COM comment segment".to_string(),
                count: com_count,
            });
        }
    }

    found
}

pub(crate) fn count_subslice(haystack: &[u8], needle: &[u8]) -> usize {
    if needle.is_empty() || haystack.len() < needle.len() {
        return 0;
    }
    let mut count = 0;
    let mut i = 0;
    while i + needle.len() <= haystack.len() {
        if &haystack[i..i + needle.len()] == needle {
            count += 1;
            i += needle.len();
        } else {
            i += 1;
        }
    }
    count
}

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for &b in bytes.iter().take(4096) {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

fn xorshift64(state: &mut u64) -> u64 {
    let mut x = *state;
    if x == 0 {
        x = 0x5555_5555_5555_5555;
    }
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    *state = x;
    x
}
