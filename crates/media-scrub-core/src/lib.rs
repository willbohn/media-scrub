//! media-scrub-core: Strip AI provenance metadata and attenuate invisible
//! watermarks across text, images, standalone audio, video (including embedded
//! audio), and mixed bundles.

pub mod audio_scrub;
pub mod bundle;
pub mod error;
pub mod image_scrub;
pub mod text;
pub mod types;
pub mod video_scrub;

pub use audio_scrub::{inspect_audio_metadata, scrub_audio};
pub use bundle::scrub_bundle;
pub use error::ScrubError;
pub use image_scrub::{inspect_image_metadata, scrub_image};
pub use text::{scrub_text, scrub_text_with_rewriter, TextRewriter};
pub use types::{
    BinaryScrubResult, BundleItem, BundleOutputItem, BundleResult, DetectedArtifact, MediaKind,
    ScrubOptions, ScrubPreset, ScrubReport, TextScrubResult,
};
pub use video_scrub::{inspect_video_metadata, scrub_video};

/// Crate version string.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
