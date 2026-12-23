use thiserror::Error;

/// Errors returned by media-scrub operations.
#[derive(Debug, Error)]
pub enum ScrubError {
    #[error("invalid preset value: {0}")]
    InvalidPreset(String),

    #[error("unsupported or unrecognized media format: {0}")]
    UnsupportedFormat(String),

    #[error("image processing failed: {0}")]
    Image(String),

    #[error(
        "ffmpeg binary not found (tried '{0}'). Install ffmpeg or set ScrubOptions.ffmpeg_path"
    )]
    FfmpegNotFound(String),

    #[error("ffmpeg failed (exit code {code:?}): {stderr}")]
    FfmpegFailed { code: Option<i32>, stderr: String },

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("text rewriter error: {0}")]
    Rewriter(String),

    #[error("invalid input: {0}")]
    InvalidInput(String),
}
