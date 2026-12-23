use std::fs;
use std::io::{self, Read, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand, ValueEnum};
use media_scrub_core::{
    scrub_audio, scrub_bundle, scrub_image, scrub_text, scrub_video, BundleItem, BundleOutputItem,
    ScrubOptions, ScrubPreset,
};

#[derive(Debug, Clone, Copy, ValueEnum)]
enum PresetArg {
    Metadata,
    Balanced,
    Aggressive,
}

impl From<PresetArg> for ScrubPreset {
    fn from(value: PresetArg) -> Self {
        match value {
            PresetArg::Metadata => ScrubPreset::MetadataOnly,
            PresetArg::Balanced => ScrubPreset::Balanced,
            PresetArg::Aggressive => ScrubPreset::Aggressive,
        }
    }
}

#[derive(Debug, Parser)]
#[command(
    name = "media-scrub",
    version,
    about = "Strip AI provenance metadata and attenuate invisible watermarks across text, images, audio, and video."
)]
struct Cli {
    /// Scrubbing preset: metadata (deterministic only), balanced (default), or aggressive.
    #[arg(long, short = 'p', value_enum, default_value_t = PresetArg::Balanced, global = true)]
    preset: PresetArg,

    /// Emit JSON audit report to stdout (or stderr when writing scrubbed text to stdout).
    #[arg(long, global = true)]
    json: bool,

    /// Optional custom path to ffmpeg binary.
    #[arg(long, global = true)]
    ffmpeg: Option<String>,

    /// Optional deterministic seed for attenuation micro-noise.
    #[arg(long, global = true)]
    seed: Option<u64>,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Subcommand)]
enum Commands {
    /// Scrub text (invisible Unicode, bidi overrides, tags, homoglyphs).
    Text {
        /// Text string to scrub directly (if omitted, reads --input or stdin).
        text: Option<String>,
        /// Path to input UTF-8 text file.
        #[arg(long, short = 'i')]
        input: Option<PathBuf>,
        /// Path to output UTF-8 text file (defaults to stdout).
        #[arg(long, short = 'o')]
        output: Option<PathBuf>,
        /// Disable Cyrillic/Greek homoglyph normalization.
        #[arg(long)]
        no_homoglyphs: bool,
    },
    /// Scrub an image (PNG, JPEG, WebP, GIF, BMP, TIFF).
    Image {
        #[arg(long, short = 'i')]
        input: PathBuf,
        #[arg(long, short = 'o')]
        output: PathBuf,
        #[arg(long)]
        jpeg_quality: Option<u8>,
    },
    /// Scrub standalone audio (WAV, MP3, FLAC, OGG, M4A).
    Audio {
        #[arg(long, short = 'i')]
        input: PathBuf,
        #[arg(long, short = 'o')]
        output: PathBuf,
    },
    /// Scrub video including embedded audio tracks (MP4, MOV, MKV, WebM).
    Video {
        #[arg(long, short = 'i')]
        input: PathBuf,
        #[arg(long, short = 'o')]
        output: PathBuf,
    },
    /// Scrub a mixed bundle of text, images, audio, and video into an output directory.
    Bundle {
        #[arg(long)]
        text: Option<String>,
        #[arg(long = "image")]
        images: Vec<PathBuf>,
        #[arg(long = "audio")]
        audios: Vec<PathBuf>,
        #[arg(long = "video")]
        videos: Vec<PathBuf>,
        #[arg(long, short = 'o')]
        out_dir: PathBuf,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::FAILURE
        }
    }
}

fn run(cli: Cli) -> Result<(), Box<dyn std::error::Error>> {
    let mut opts = ScrubOptions::with_preset(cli.preset.into());
    opts.ffmpeg_path = cli.ffmpeg;
    opts.seed = cli.seed;

    match cli.command {
        Commands::Text {
            text,
            input,
            output,
            no_homoglyphs,
        } => {
            opts.normalize_homoglyphs = !no_homoglyphs;
            let raw = if let Some(t) = text {
                t
            } else if let Some(path) = input {
                fs::read_to_string(path)?
            } else {
                let mut buf = String::new();
                io::stdin().read_to_string(&mut buf)?;
                buf
            };

            let res = scrub_text(&raw, &opts)?;
            if let Some(out_path) = output {
                fs::write(out_path, res.text.as_bytes())?;
                if cli.json {
                    println!("{}", serde_json::to_string_pretty(&res.report)?);
                }
            } else if cli.json {
                println!("{}", serde_json::to_string_pretty(&res)?);
            } else {
                io::stdout().write_all(res.text.as_bytes())?;
            }
        }
        Commands::Image {
            input,
            output,
            jpeg_quality,
        } => {
            opts.jpeg_quality = jpeg_quality;
            let bytes = fs::read(&input)?;
            let res = scrub_image(&bytes, &opts)?;
            fs::write(&output, &res.bytes)?;
            if cli.json {
                println!("{}", serde_json::to_string_pretty(&res.report)?);
            }
        }
        Commands::Audio { input, output } => {
            let bytes = fs::read(&input)?;
            let hint = input.file_name().and_then(|s| s.to_str());
            let res = scrub_audio(&bytes, hint, &opts)?;
            fs::write(&output, &res.bytes)?;
            if cli.json {
                println!("{}", serde_json::to_string_pretty(&res.report)?);
            }
        }
        Commands::Video { input, output } => {
            let bytes = fs::read(&input)?;
            let hint = input.file_name().and_then(|s| s.to_str());
            let res = scrub_video(&bytes, hint, &opts)?;
            fs::write(&output, &res.bytes)?;
            if cli.json {
                println!("{}", serde_json::to_string_pretty(&res.report)?);
            }
        }
        Commands::Bundle {
            text,
            images,
            audios,
            videos,
            out_dir,
        } => {
            fs::create_dir_all(&out_dir)?;
            let mut items = Vec::new();
            if let Some(content) = text {
                items.push(BundleItem::Text {
                    id: "text_0".to_string(),
                    content,
                });
            }
            for (idx, p) in images.into_iter().enumerate() {
                let name = p.file_name().map(|s| s.to_string_lossy().into_owned());
                items.push(BundleItem::Image {
                    id: format!("image_{idx}"),
                    filename: name,
                    bytes: fs::read(&p)?,
                });
            }
            for (idx, p) in audios.into_iter().enumerate() {
                let name = p.file_name().map(|s| s.to_string_lossy().into_owned());
                items.push(BundleItem::Audio {
                    id: format!("audio_{idx}"),
                    filename: name,
                    bytes: fs::read(&p)?,
                });
            }
            for (idx, p) in videos.into_iter().enumerate() {
                let name = p.file_name().map(|s| s.to_string_lossy().into_owned());
                items.push(BundleItem::Video {
                    id: format!("video_{idx}"),
                    filename: name,
                    bytes: fs::read(&p)?,
                });
            }

            let bundle_res = scrub_bundle(items, &opts)?;
            for item in &bundle_res.items {
                match item {
                    BundleOutputItem::Text { id, result } => {
                        fs::write(out_dir.join(format!("{id}.txt")), &result.text)?;
                    }
                    BundleOutputItem::Binary {
                        id,
                        filename,
                        result,
                        ..
                    } => {
                        let out_name = filename
                            .clone()
                            .unwrap_or_else(|| format!("{id}.{}", result.extension));
                        fs::write(out_dir.join(out_name), &result.bytes)?;
                    }
                }
            }

            if cli.json {
                println!("{}", serde_json::to_string_pretty(&bundle_res.reports)?);
            }
        }
    }

    Ok(())
}
