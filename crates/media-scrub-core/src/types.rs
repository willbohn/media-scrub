use serde::{Deserialize, Serialize};
use std::str::FromStr;

use crate::ScrubError;

/// Controls the trade-off between pure metadata removal and signal-level
/// watermark attenuation (targeting SynthID, Stable Signature, Tree-Ring,
/// AudioSeal, WavMark, and similar imperceptible watermarks).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScrubPreset {
    /// Deterministic provenance & metadata stripping only (C2PA/JUMBF, EXIF,
    /// XMP, IPTC, container tags, zero-width Unicode). No intentional signal
    /// perturbation.
    MetadataOnly,
    /// Metadata stripping plus subtle signal-level attenuation passes with
    /// minimal perceptible quality impact.
    #[default]
    Balanced,
    /// Metadata stripping plus stronger geometric, spectral, and resampling
    /// attenuation passes for stubborn invisible watermarks.
    Aggressive,
}

impl ScrubPreset {
    pub fn from_u8(value: u8) -> Result<Self, ScrubError> {
        match value {
            0 => Ok(Self::MetadataOnly),
            1 => Ok(Self::Balanced),
            2 => Ok(Self::Aggressive),
            other => Err(ScrubError::InvalidPreset(other.to_string())),
        }
    }

    pub fn as_u8(self) -> u8 {
        match self {
            Self::MetadataOnly => 0,
            Self::Balanced => 1,
            Self::Aggressive => 2,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::MetadataOnly => "metadata",
            Self::Balanced => "balanced",
            Self::Aggressive => "aggressive",
        }
    }
}

impl FromStr for ScrubPreset {
    type Err = ScrubError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "metadata" | "metadata_only" | "metadata-only" | "0" => Ok(Self::MetadataOnly),
            "balanced" | "default" | "1" => Ok(Self::Balanced),
            "aggressive" | "strong" | "2" => Ok(Self::Aggressive),
            other => Err(ScrubError::InvalidPreset(other.to_string())),
        }
    }
}

/// Media category processed by a scrub operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaKind {
    Text,
    Image,
    Audio,
    Video,
}

/// Configuration for scrubbing operations.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScrubOptions {
    pub preset: ScrubPreset,
    /// Replace common Cyrillic/Greek homoglyphs with ASCII equivalents in text.
    pub normalize_homoglyphs: bool,
    /// Output JPEG quality (1..=100). If None, defaults to 92 (MetadataOnly/Balanced) or 85 (Aggressive).
    pub jpeg_quality: Option<u8>,
    /// Optional deterministic seed for micro-noise / dither passes.
    pub seed: Option<u64>,
    /// Optional custom path to the ffmpeg executable (defaults to "ffmpeg" in PATH).
    pub ffmpeg_path: Option<String>,
}

impl Default for ScrubOptions {
    fn default() -> Self {
        Self {
            preset: ScrubPreset::Balanced,
            normalize_homoglyphs: true,
            jpeg_quality: None,
            seed: None,
            ffmpeg_path: None,
        }
    }
}

impl ScrubOptions {
    pub fn with_preset(preset: ScrubPreset) -> Self {
        Self {
            preset,
            ..Self::default()
        }
    }

    pub fn effective_jpeg_quality(&self) -> u8 {
        self.jpeg_quality
            .unwrap_or(match self.preset {
                ScrubPreset::MetadataOnly | ScrubPreset::Balanced => 92,
                ScrubPreset::Aggressive => 85,
            })
            .clamp(1, 100)
    }

    pub fn effective_ffmpeg(&self) -> &str {
        self.ffmpeg_path.as_deref().unwrap_or("ffmpeg")
    }
}

/// A watermark, provenance, or metadata artifact detected before scrubbing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DetectedArtifact {
    pub category: String,
    pub detail: String,
    pub count: usize,
}

/// Structured audit report returned by every scrub call.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScrubReport {
    pub kind: MediaKind,
    pub preset: ScrubPreset,
    pub input_bytes: usize,
    pub output_bytes: usize,
    pub detected_artifacts: Vec<DetectedArtifact>,
    pub applied_transforms: Vec<String>,
}

/// Result of scrubbing UTF-8 text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextScrubResult {
    pub text: String,
    pub report: ScrubReport,
}

/// Result of scrubbing binary media (image, audio, or video).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BinaryScrubResult {
    pub bytes: Vec<u8>,
    pub mime_type: String,
    pub extension: String,
    pub report: ScrubReport,
}

/// One item in a mixed social post / email / document bundle.
#[derive(Debug, Clone)]
pub enum BundleItem {
    Text {
        id: String,
        content: String,
    },
    Image {
        id: String,
        filename: Option<String>,
        bytes: Vec<u8>,
    },
    Audio {
        id: String,
        filename: Option<String>,
        bytes: Vec<u8>,
    },
    Video {
        id: String,
        filename: Option<String>,
        bytes: Vec<u8>,
    },
}

/// Scrubbed output for a single bundle item.
#[derive(Debug, Clone)]
pub enum BundleOutputItem {
    Text {
        id: String,
        result: TextScrubResult,
    },
    Binary {
        id: String,
        kind: MediaKind,
        filename: Option<String>,
        result: BinaryScrubResult,
    },
}

impl BundleOutputItem {
    pub fn id(&self) -> &str {
        match self {
            Self::Text { id, .. } | Self::Binary { id, .. } => id,
        }
    }

    pub fn report(&self) -> &ScrubReport {
        match self {
            Self::Text { result, .. } => &result.report,
            Self::Binary { result, .. } => &result.report,
        }
    }
}

/// Combined result of scrubbing a mixed bundle of text, images, audio, and video.
#[derive(Debug, Clone)]
pub struct BundleResult {
    pub items: Vec<BundleOutputItem>,
    pub reports: Vec<ScrubReport>,
}
