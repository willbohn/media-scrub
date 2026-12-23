use crate::{DetectedArtifact, MediaKind, ScrubError, ScrubOptions, ScrubReport, TextScrubResult};

/// Optional pluggable hook for rewriting text (e.g., to attenuate statistical
/// token-distribution watermarks via a local or external paraphraser).
pub trait TextRewriter: Send + Sync {
    fn rewrite(&self, text: &str) -> Result<String, ScrubError>;
}

/// Scrub text using the provided options (without an external rewriter).
pub fn scrub_text(input: &str, opts: &ScrubOptions) -> Result<TextScrubResult, ScrubError> {
    scrub_text_with_rewriter(input, opts, None)
}

/// Scrub text and optionally invoke a pluggable TextRewriter.
pub fn scrub_text_with_rewriter(
    input: &str,
    opts: &ScrubOptions,
    rewriter: Option<&dyn TextRewriter>,
) -> Result<TextScrubResult, ScrubError> {
    let mut out = String::with_capacity(input.len());

    let mut zero_width_count = 0usize;
    let mut bidi_count = 0usize;
    let mut variation_count = 0usize;
    let mut unicode_tag_count = 0usize;
    let mut whitespace_norm_count = 0usize;
    let mut homoglyph_count = 0usize;

    for ch in input.chars() {
        let code = ch as u32;

        if is_bidi_control(code) {
            bidi_count += 1;
            continue;
        }
        if is_unicode_tag(code) {
            unicode_tag_count += 1;
            continue;
        }
        if is_variation_selector(code) {
            variation_count += 1;
            continue;
        }
        if is_zero_width_or_invisible(code) {
            zero_width_count += 1;
            continue;
        }
        if is_suspicious_whitespace(code) {
            whitespace_norm_count += 1;
            out.push(' ');
            continue;
        }
        if opts.normalize_homoglyphs {
            if let Some(ascii) = map_homoglyph(ch) {
                homoglyph_count += 1;
                out.push(ascii);
                continue;
            }
        }
        out.push(ch);
    }

    let mut applied_transforms = vec!["strip_invisible_unicode".to_string()];
    if whitespace_norm_count > 0 {
        applied_transforms.push("normalize_suspicious_whitespace".to_string());
    }
    if opts.normalize_homoglyphs && homoglyph_count > 0 {
        applied_transforms.push("normalize_homoglyphs".to_string());
    }

    if let Some(rw) = rewriter {
        out = rw.rewrite(&out)?;
        applied_transforms.push("custom_text_rewriter".to_string());
    }

    let mut detected_artifacts = Vec::new();
    if zero_width_count > 0 {
        detected_artifacts.push(DetectedArtifact {
            category: "zero_width".to_string(),
            detail: "Zero-width / invisible Unicode format characters".to_string(),
            count: zero_width_count,
        });
    }
    if bidi_count > 0 {
        detected_artifacts.push(DetectedArtifact {
            category: "bidi_override".to_string(),
            detail: "Bidirectional override / isolate control characters".to_string(),
            count: bidi_count,
        });
    }
    if variation_count > 0 {
        detected_artifacts.push(DetectedArtifact {
            category: "variation_selector".to_string(),
            detail: "Unicode variation selectors".to_string(),
            count: variation_count,
        });
    }
    if unicode_tag_count > 0 {
        detected_artifacts.push(DetectedArtifact {
            category: "unicode_tag".to_string(),
            detail: "Unicode Tags block characters (U+E0000..U+E007F)".to_string(),
            count: unicode_tag_count,
        });
    }
    if whitespace_norm_count > 0 {
        detected_artifacts.push(DetectedArtifact {
            category: "suspicious_whitespace".to_string(),
            detail: "Non-ASCII space separators normalized to ASCII space".to_string(),
            count: whitespace_norm_count,
        });
    }
    if homoglyph_count > 0 {
        detected_artifacts.push(DetectedArtifact {
            category: "homoglyph".to_string(),
            detail: "Cyrillic/Greek/fullwidth Latin lookalike characters normalized".to_string(),
            count: homoglyph_count,
        });
    }

    let report = ScrubReport {
        kind: MediaKind::Text,
        preset: opts.preset,
        input_bytes: input.len(),
        output_bytes: out.len(),
        detected_artifacts,
        applied_transforms,
    };

    Ok(TextScrubResult { text: out, report })
}

fn is_bidi_control(code: u32) -> bool {
    matches!(code, 0x202A..=0x202E | 0x2066..=0x2069 | 0x061C)
}

fn is_unicode_tag(code: u32) -> bool {
    matches!(code, 0xE0000..=0xE007F)
}

fn is_variation_selector(code: u32) -> bool {
    matches!(code, 0xFE00..=0xFE0F | 0xE0100..=0xE01EF)
}

fn is_zero_width_or_invisible(code: u32) -> bool {
    matches!(
        code,
        0x00AD
        | 0x034F
        | 0x180E
        | 0x200B..=0x200F
        | 0x2060..=0x2065
        | 0x206A..=0x206F
        | 0xFEFF
    )
}

fn is_suspicious_whitespace(code: u32) -> bool {
    matches!(
        code,
        0x00A0
        | 0x1680
        | 0x2000..=0x200A
        | 0x202F
        | 0x205F
        | 0x3000
    )
}

fn map_homoglyph(ch: char) -> Option<char> {
    match ch {
        '\u{0430}' => Some('a'),
        '\u{0441}' => Some('c'),
        '\u{0435}' => Some('e'),
        '\u{0456}' => Some('i'),
        '\u{0458}' => Some('j'),
        '\u{043E}' => Some('o'),
        '\u{0440}' => Some('p'),
        '\u{0455}' => Some('s'),
        '\u{0445}' => Some('x'),
        '\u{0443}' => Some('y'),
        '\u{0410}' => Some('A'),
        '\u{0412}' => Some('B'),
        '\u{0421}' => Some('C'),
        '\u{0415}' => Some('E'),
        '\u{041D}' => Some('H'),
        '\u{0406}' => Some('I'),
        '\u{0408}' => Some('J'),
        '\u{041A}' => Some('K'),
        '\u{041C}' => Some('M'),
        '\u{041E}' => Some('O'),
        '\u{0420}' => Some('P'),
        '\u{0405}' => Some('S'),
        '\u{0422}' => Some('T'),
        '\u{0425}' => Some('X'),
        '\u{0391}' => Some('A'),
        '\u{0392}' => Some('B'),
        '\u{0395}' => Some('E'),
        '\u{0396}' => Some('Z'),
        '\u{0397}' => Some('H'),
        '\u{0399}' => Some('I'),
        '\u{039A}' => Some('K'),
        '\u{039C}' => Some('M'),
        '\u{039D}' => Some('N'),
        '\u{039F}' => Some('O'),
        '\u{03A1}' => Some('P'),
        '\u{03A4}' => Some('T'),
        '\u{03A5}' => Some('Y'),
        '\u{03A7}' => Some('X'),
        '\u{03BF}' => Some('o'),
        '\u{03BD}' => Some('v'),
        '\u{FF01}'..='\u{FF5E}' => char::from_u32((ch as u32) - 0xFEE0),
        _ => None,
    }
}
