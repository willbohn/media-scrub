<p align="center">
  <img src="docs/assets/social-card.png" alt="media-scrub: strip AI watermarks and metadata across text, image, audio, and video, with Rust, Python, Node, Go, and Blood support" width="100%" />
</p>

<h3 align="center">Clean provenance metadata and attenuate invisible watermarks across text, images, audio, and video.</h3>

<p align="center">
  One portable <b>Rust core</b> · native bindings for <b>Python</b>, <b>Node.js</b>, <b>Go</b> &amp; <b>Blood</b> · a single <b>CLI</b> · a <b>scale-to-zero</b> HTTP server for Podman &amp; Cloud Run.
</p>

<p align="center">
  <a href="https://github.com/willbohn/media-scrub/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/willbohn/media-scrub/actions/workflows/ci.yml/badge.svg" /></a>
  <a href="LICENSE"><img alt="MIT License" src="https://img.shields.io/badge/license-MIT-blue?style=for-the-badge" /></a>
  <img alt="Rust 1.88+" src="https://img.shields.io/badge/Rust-1.88%2B-dea584?style=for-the-badge&logo=rust&logoColor=white" />
  <img alt="Python 3.9+" src="https://img.shields.io/badge/Python-3.9%2B-3776AB?style=for-the-badge&logo=python&logoColor=white" />
  <img alt="Node.js 22" src="https://img.shields.io/badge/Node.js-22-339933?style=for-the-badge&logo=nodedotjs&logoColor=white" />
  <img alt="Go 1.22" src="https://img.shields.io/badge/Go-1.22-00ADD8?style=for-the-badge&logo=go&logoColor=white" />
  <img alt="Blood v0.0.19" src="https://img.shields.io/badge/Blood-v0.0.19-7C3AED?style=for-the-badge" />
  <img alt="Podman and Cloud Run" src="https://img.shields.io/badge/Podman%20%2F%20Cloud%20Run-scale--to--zero-892CA0?style=for-the-badge&logo=googlecloud&logoColor=white" />
  <img alt="Dependabot" src="https://img.shields.io/badge/Dependabot-weekly-025E8C?style=for-the-badge&logo=dependabot&logoColor=white" />
</p>

<p align="center">
  <a href="#why-media-scrub">Why</a> ·
  <a href="#how-it-works">How It Works</a> ·
  <a href="#architecture">Architecture</a> ·
  <a href="#presets">Presets</a> ·
  <a href="#quickstart">Quickstart</a> ·
  <a href="#language-bindings">Language Bindings</a> ·
  <a href="#podman--cloud-run">Podman &amp; Cloud Run</a> ·
  <a href="#experimental-blood-core">Experimental Blood Core</a> ·
  <a href="#caveats">Caveats</a> ·
  <a href="#related-projects--standards">Related Projects</a> ·
  <a href="#contributing--security">Contributing</a>
</p>

---

## Why `media-scrub`?

Platforms like **X, Facebook, Instagram, and email providers** increasingly label posts as "AI-generated" or "Made with AI". The problem is that these checks often lean on **provenance metadata and hidden signals** rather than on what the content actually looks like. That catches two kinds of content that shouldn't carry a blanket "AI-generated" label:

1. **Legitimate non-AI content flagged by mistake.** A photo that only went through a Photoshop blur, a resize, or a CMS or editing-tool export can carry C2PA / EXIF / XMP traces from that toolchain and get flagged anyway, even though no AI was involved.
2. **Human-created content with minor AI assistance.** A human photo or recording that got a light AI touch-up, cleanup, denoise, or small edit sits in a grey zone. Those edits can leave the same provenance traces or invisible signals, and the result gets the same blanket label as fully generated content.

Text copied through AI-assisted editors or CMSes can also pick up invisible zero-width characters that act as fingerprints.

`media-scrub` gives you one deterministic, auditable way to remove those traces from **everything in a post at once**: caption text, images, standalone audio, video (with its embedded audio track), and mixed bundles.

If you genuinely created something 100% with AI, consider leaving the "made with AI" metadata intact. The point is that disclosure should be a conscious choice made by the creator, not something imposed by heavy-handed platform heuristics.

> [!IMPORTANT]
> **Honest scope.** Metadata and provenance removal (C2PA/JUMBF, EXIF, XMP, IPTC, container tags, invisible Unicode) is **exact and deterministic**. Robust *invisible* signal watermarks such as **SynthID** (image, audio, video), **Stable Signature**, **Tree-Ring**, **AudioSeal**, and **WavMark** are embedded in the pixels, frequencies, or samples themselves, so `media-scrub` can only **attenuate** them with configurable signal-level passes. It cannot guarantee their removal, and stronger attenuation trades a little fidelity. Use it to clean up your own content and reduce false positives, and respect the terms of the platforms you publish to.

---

## How It Works

<p align="center">
  <img src="docs/assets/before-after.jpg" alt="Before media-scrub, flagged: C2PA / JUMBF found, EXIF & XMP 14 tags, SynthID / spectral detected, invisible Unicode 6 chars. After media-scrub --preset balanced, scrubbed: provenance chunks 0 bytes, EXIF & XMP stripped, signal watermarks attenuated, Unicode text normalized." width="100%" />
</p>

Every scrub returns the cleaned output **plus a JSON audit report** listing the artifacts it detected (`detected_artifacts`) and the transforms it applied (`applied_transforms`), so you can see exactly what changed.

### Modality capability matrix

| Modality | Formats | Deterministic removal (all presets) | Signal-level attenuation (`balanced` / `aggressive`) | Engine |
|---|---|---|---|---|
| **Text** | UTF-8 | Zero-width & invisible Unicode, bidi overrides/isolates, variation selectors, Unicode Tag block, suspicious non-ASCII spaces, Cyrillic/Greek/fullwidth homoglyphs | Optional pluggable `TextRewriter` hook (Rust) for paraphrasing-style rewrites | Pure Rust |
| **Image** | PNG, JPEG, WebP, GIF, BMP, TIFF | Full pixel decode + clean re-encode drops **C2PA / JUMBF**, **EXIF**, **XMP**, **IPTC**, PNG text chunks, JPEG comments, ICC profiles | Targets SynthID, Stable Signature, Tree-Ring: subtle edge crop + resample, YCbCr micro-perturbation, optional round-trip resample, gamma jitter, mild unsharp | Pure Rust (`image`) |
| **Standalone Audio** | WAV, MP3, FLAC, OGG, M4A/AAC, Opus | ID3v1/v2, Vorbis comments, MP4 metadata atoms, RIFF `LIST`/`INFO`/`bext`/`iXML`, C2PA boxes | Targets SynthID Audio, AudioSeal, WavMark: high/low-pass shaping, micro-pitch/tempo round-trip, resampling + triangular dither | Pure-Rust WAV fast path (`metadata`), otherwise `ffmpeg` |
| **Video + Embedded Audio** | MP4, MOV, MKV, WebM | All container, stream, and chapter metadata (`-map_metadata -1 -map_chapters -1`) | Crop/resample, temporal micro-noise, clean H.264 re-encode; embedded audio runs through the audio attenuation chain (silent videos are handled) | `ffmpeg` |
| **Mixed Bundles** | Any combination above | Each item routed to its modality pipeline | Same preset applied to every item | Rust core |

---

## Presets

| | 🧾 `metadata` (`MetadataOnly`) | ⚖️ `balanced` (default) | 🛡️ `aggressive` (`Aggressive`) |
|---|---|---|---|
| **What it does** | Deterministic provenance & metadata stripping only | Metadata stripping + subtle signal-level attenuation | Metadata stripping + stronger geometric, spectral, and resampling passes |
| **Images** | Decode + clean re-encode, JPEG quality 92 | 0.5% edge crop + Lanczos resample, YCbCr micro-perturbation | 1.5% edge crop + bicubic resample, 96% round-trip resample, gamma jitter, stronger perturbation, mild unsharp, JPEG quality 85 |
| **Audio** | Tag stripping (pure Rust for WAV, no `ffmpeg` needed) | Gentle band shaping, ~0.2% micro-pitch/tempo round-trip, triangular dither | Wider band shaping, ~0.6% micro-pitch/tempo, 32 kHz resample round-trip, light EQ |
| **Video** | Stream copy with metadata removed (lossless, fastest) | 1% crop/resample + light noise, H.264 CRF 20, embedded audio attenuated | 3% crop/resample + gamma/contrast tweak + noise + unsharp, H.264 CRF 23, embedded audio attenuated |
| **Speed** | Fastest | Fast | Slower (heavier filters, video re-encode) |
| **Fidelity** | Bit-identical pixels/samples | Minimal perceptible change | Slight, usually subtle, quality trade-off |
| **Best for** | Removing C2PA/EXIF/XMP/tags while keeping the signal untouched | Everyday posting: clean metadata and gently weaken invisible marks | Stubborn invisible watermarks where a small fidelity cost is acceptable |

Preset names are accepted as `metadata` / `metadata_only`, `balanced` / `default`, and `aggressive` / `strong` (or `0`, `1`, `2`).

---

## Architecture

<p align="center">
  <img src="docs/assets/architecture.jpg" alt="Text, Image, Audio, and Video + Audio flow into the Rust Core (media-scrub-core) with MetadataOnly, Balanced, and Aggressive presets, which fans out to the CLI, Cloud Run / Podman, Python, Node.js, Go, and Blood." width="100%" />
</p>

- **One Rust core** (`crates/media-scrub-core`) implements every text, image, audio, video, and bundle pipeline, so behavior never drifts between languages.
- **A stable C ABI** (`crates/media-scrub-ffi`, `include/media_scrub.h`) exposes the core as `libmedia_scrub_ffi` for any language with FFI.
- **Native bindings** (`bindings/`) wrap that core for **Python** (PyO3), **Node.js** (napi-rs), **Go** (cgo), and **Blood**, plus direct **Rust** crate usage.
- **A CLI** (`crates/media-scrub-cli`) for scripts and local batch work.
- **A scale-to-zero HTTP server** (`crates/media-scrub-server`, Axum) packaged in a multi-stage, non-root OCI `Containerfile` for Podman and Google Cloud Run. Prefer to embed? Link the library or shell out to the CLI instead of running a service.

<details>
<summary><b>Repository layout</b></summary>

```text
crates/
  media-scrub-core/     # Pure-Rust text & image engine + ffmpeg audio/video + Bundle API
  media-scrub-cli/      # Cross-platform CLI binary (media-scrub)
  media-scrub-server/   # Axum HTTP server (PORT=8080) for Cloud Run scale-to-zero
  media-scrub-ffi/      # C-ABI cdylib/staticlib + include/media_scrub.h
bindings/
  python/               # PyO3 + maturin native Python package
  node/                 # napi-rs native Node.js addon
  go/                   # cgo Go module linking libmedia_scrub_ffi
  blood/                # Blood v0.0.19 FFI package (anomalyco/blood)
experimental/
  blood-core/           # Experimental pure-Blood core (no Rust FFI)
docs/assets/            # README visuals + 1280x640 GitHub social preview card
Containerfile           # Multi-stage Podman-first OCI image
deploy/cloud-run.yaml   # Google Cloud Run scale-to-zero service spec
```

</details>

---

## Quickstart

> Requires a recent Rust toolchain (1.88+) and, for audio/video and non-WAV audio, `ffmpeg` on `PATH`. Prebuilt CLI binaries for Linux (x86_64), macOS (Apple silicon), and Windows (x86_64) are attached to each [GitHub Release](https://github.com/willbohn/media-scrub/releases).

```sh
git clone https://github.com/willbohn/media-scrub.git
cd media-scrub
cargo build --release -p media-scrub-cli

# Scrub text from an argument or stdin
./target/release/media-scrub text "Hello​ world!" --json

# Scrub an image (presets: metadata | balanced | aggressive)
./target/release/media-scrub image -i photo.png -o clean.png --preset balanced --json

# Scrub standalone audio or video (including embedded audio)
./target/release/media-scrub audio -i clip.mp3 -o clean.mp3 --preset balanced
./target/release/media-scrub video -i reel.mp4 -o clean.mp4 --preset balanced

# Scrub a mixed bundle (post text + images + audio + video) into one directory
./target/release/media-scrub bundle \
  --text "Post caption" \
  --image photo.png \
  --audio clip.mp3 \
  --video reel.mp4 \
  -o ./scrubbed_out --json
```

Useful global flags: `--preset/-p`, `--json`, `--ffmpeg <path>`, `--seed <u64>` (deterministic micro-noise), and `--no-homoglyphs` for `text`.

---

## Language Bindings

<details open>
<summary><b>🦀 Rust</b></summary>

```toml
# Cargo.toml
[dependencies]
media-scrub-core = { git = "https://github.com/willbohn/media-scrub" }
```

```rust
use media_scrub_core::{scrub_image, scrub_text, ScrubOptions, ScrubPreset};

let opts = ScrubOptions::with_preset(ScrubPreset::Balanced);
let clean_text = scrub_text("Hello\u{200b} world!", &opts)?;
let clean_img = scrub_image(&png_bytes, &opts)?; // clean_img.bytes, clean_img.report
```

Also available: `scrub_audio(bytes, filename_hint, &opts)`, `scrub_video(bytes, filename_hint, &opts)`, and `scrub_bundle(items, &opts)`.

</details>

<details>
<summary><b>🐍 Python (PyO3)</b></summary>

```sh
cd bindings/python && pip install maturin && maturin develop --release
```

```python
import media_scrub

clean_text, report = media_scrub.scrub_text("Hello\u200b world!", preset="balanced")
clean_bytes, img_report = media_scrub.scrub_image(png_bytes, preset="balanced")
clean_audio, _ = media_scrub.scrub_audio(mp3_bytes, preset="aggressive", filename="clip.mp3")
clean_video, _ = media_scrub.scrub_video(mp4_bytes, preset="balanced", filename="reel.mp4")
```

Each function returns `(cleaned, report)` where `report` is a parsed `dict`.

</details>

<details>
<summary><b>⬢ Node.js / TypeScript (napi-rs)</b></summary>

```sh
cd bindings/node && npm install && npm run build
```

```js
const { scrubText, scrubImage, scrubVideo } = require("@willbohn/media-scrub");

const { text, reportJson } = scrubText("Hello\u200b world!", "balanced");
const { data, mimeType } = scrubImage(pngBuffer, "balanced");
const video = scrubVideo(mp4Buffer, "aggressive", "reel.mp4");
```

</details>

<details>
<summary><b>🐹 Go (cgo)</b></summary>

```sh
cargo build --release -p media-scrub-ffi
cd bindings/go && LD_LIBRARY_PATH=../../target/release go test -v ./...
```

```go
import mediascrub "github.com/willbohn/media-scrub/bindings/go"

clean, report, err := mediascrub.ScrubText(dirty, mediascrub.PresetBalanced)
cleanImg, imgReport, err := mediascrub.ScrubImage(pngBytes, mediascrub.PresetBalanced)
cleanAudio, _, err := mediascrub.ScrubAudio(mp3Bytes, mediascrub.PresetAggressive)
cleanVideo, _, err := mediascrub.ScrubVideo(mp4Bytes, mediascrub.PresetBalanced)
```

</details>

<details>
<summary><b>🩸 Blood (<a href="https://github.com/anomalyco/blood">anomalyco/blood</a>)</b></summary>

```sh
cargo build --release -p media-scrub-ffi
cd bindings/blood && LD_LIBRARY_PATH=../../target/release blood test
```

```blood
provide { media_scrub.MediaScrubFfi, std.Unsafe } {
    let clean = media_scrub.scrub_text(dirty_text, .Balanced)?
}
```

See [`bindings/blood/README.md`](bindings/blood/README.md) for adding the package to another Blood project (`blood pkg add ... --allow-ffi`).

</details>

---

## Podman & Cloud Run

### Run locally with Podman

```sh
# Use the published release image, or build locally: podman build -f Containerfile -t media-scrub:latest .
podman pull ghcr.io/willbohn/media-scrub:latest
podman tag ghcr.io/willbohn/media-scrub:latest media-scrub:latest

podman run --rm -p 8080:8080 media-scrub:latest
```

```sh
curl http://localhost:8080/healthz

curl -X POST http://localhost:8080/v1/scrub/text \
  -H "Content-Type: application/json" \
  -d '{"text":"Hello\u200b world","preset":"balanced"}'

curl -X POST "http://localhost:8080/v1/scrub/image?preset=balanced" \
  --data-binary @photo.png -o clean.png -D -

curl -X POST http://localhost:8080/v1/scrub/bundle \
  -F "preset=balanced" \
  -F "text=My post caption" \
  -F "image=@photo.png" \
  -F "video=@reel.mp4"
```

### Deploy to Google Cloud Run (scales to 0 when idle)

```sh
# Push the OCI image built with Podman to Artifact Registry
podman tag media-scrub:latest REGION-docker.pkg.dev/PROJECT_ID/media-scrub/media-scrub:latest
podman push REGION-docker.pkg.dev/PROJECT_ID/media-scrub/media-scrub:latest

# Deploy with min-instances=0 (or: gcloud run services replace deploy/cloud-run.yaml)
gcloud run deploy media-scrub \
  --image REGION-docker.pkg.dev/PROJECT_ID/media-scrub/media-scrub:latest \
  --region REGION \
  --min-instances 0 \
  --memory 2Gi \
  --cpu 2
```

[`deploy/cloud-run.yaml`](deploy/cloud-run.yaml) pins `autoscaling.knative.dev/minScale: "0"`, so nothing runs (or bills) while idle.

### HTTP API

| Method | Path | Request | Response |
|---|---|---|---|
| `GET` | `/healthz` | none | JSON `{ "status": "ok", "version": ... }` |
| `POST` | `/v1/scrub/text` | JSON `{ "text", "preset"?, "normalize_homoglyphs"? }` | JSON `{ "text", "report" }` |
| `POST` | `/v1/scrub/image` | Raw bytes; query `?preset=` & `?jpeg_quality=` | Scrubbed image bytes |
| `POST` | `/v1/scrub/audio` | Raw bytes; query `?preset=` & `?filename=` | Scrubbed audio bytes |
| `POST` | `/v1/scrub/video` | Raw bytes; query `?preset=` & `?filename=` | Scrubbed video bytes |
| `POST` | `/v1/scrub/bundle` | `multipart/form-data` with `preset`, `text`, `image`, `audio`, `video` fields | JSON items (text or base64 media) + per-item reports |

Request bodies are capped at 100 MiB. The preset defaults to `balanced`.

---

## Experimental Blood Core

[`experimental/blood-core/`](experimental/blood-core/) is a fun, **pure-[Blood](https://github.com/anomalyco/blood)** reimplementation (`v0.0.19`) with **zero Rust FFI dependencies**:

- A **pure-Blood Unicode text scrubber** built on `std.text.decode_char` and `std.text.Builder`.
- **`ffmpeg`-backed image, audio, and video scrubbing** through Blood's capability-typed `std.sys.Process` service (`needs { std.sys.Process } fails { ScrubError }`).
- A small `blood run` CLI for text, images, audio, and video.

```sh
cd experimental/blood-core
blood test
blood run -- text "Hello​ World"
blood run -- image --preset balanced photo.jpg clean.jpg
```

> **Status:** experimental side project. Blood is pre-alpha, so for production use stick with the Rust core and the [Blood FFI binding](bindings/blood/README.md). Full details: [`experimental/blood-core/README.md`](experimental/blood-core/README.md).

---

## CI & Automated Dependency Updates

- **[`.github/workflows/ci.yml`](.github/workflows/ci.yml)**: `cargo fmt`, `cargo clippy -D warnings`, and `cargo test --workspace` on **Linux, macOS, and Windows**, plus the **Go (cgo)**, **Python (PyO3)**, and **Node.js (napi-rs)** binding tests and a **Podman** build of the `Containerfile`.
- **[`.github/dependabot.yml`](.github/dependabot.yml)**: weekly grouped updates for Cargo (workspace, Python, and Node bindings), npm, pip, Go modules, container base images, and GitHub Actions.
- **[`.github/workflows/dependency-check.yml`](.github/workflows/dependency-check.yml)**: weekly `cargo audit` security advisories and `cargo outdated` freshness checks.
- **[`.github/workflows/release.yml`](.github/workflows/release.yml)**: on each `v*` tag, builds prebuilt CLI archives (with `SHA256SUMS.txt`), publishes a GitHub Release from [CHANGELOG.md](CHANGELOG.md), and pushes the OCI image to `ghcr.io/willbohn/media-scrub`.

---

## Caveats

- **Legal & platform rules.** `media-scrub` is intended for creators managing their own media, not for online platforms stripping third-party provenance. Under California's AI Transparency Act (SB 942 / AB 853 / AB 2713), large online platforms are prohibited from knowingly stripping standards-compliant provenance data (such as C2PA) starting **January 1, 2027**, and jurisdictions like the EU have AI disclosure rules for synthetic media. You are responsible for complying with local laws and platform terms of service.
- **Stripping valid authenticity.** Removing C2PA from a hardware-signed camera photo also removes the cryptographic proof that it was captured by a real camera.
- **Color profiles, HDR, and lossy re-encoding.** `Balanced` and `Aggressive` decode and re-encode pixels, audio, and video, which can drop ICC color profiles (e.g., iPhone Display P3) or HDR metadata and trade a small amount of fidelity.
- **Statistical watermarks & content classifiers.** Metadata removal is deterministic, while signal-level passes only *attenuate* pixel/audio watermarks (like SynthID or AudioSeal). They do not remove statistical LLM text watermarks (like SynthID-Text, which requires actual paraphrasing via the `TextRewriter` hook) and cannot stop classifiers that judge the visual or textual content itself.
- **Untrusted inputs & parser safety.** `media-scrub` is not a malware sanitizer. Decoding untrusted uploads through image codecs or `ffmpeg` carries parser risk, so run untrusted files inside an isolated container (such as the included Podman / Cloud Run setup).

---

## Related Projects & Standards

- [`jvoisin/mat2`](https://github.com/jvoisin/mat2): mature Python metadata anonymization toolkit covering images, audio, video, PDFs, and Office docs.
- [`Moresyl/metaclean`](https://github.com/Moresyl/metaclean): native Rust lossless metadata cleaner across 100+ formats without ExifTool.
- [`contentauth/c2pa-rs`](https://github.com/contentauth/c2pa-rs): official Rust SDK for inspecting, signing, and validating C2PA Content Credentials, useful when you want to inspect or preserve provenance.
- [`umd-huang-lab/WAVES`](https://github.com/umd-huang-lab/WAVES): research benchmark measuring invisible image watermark robustness vs. perceptual quality loss.
- [`guyfar/metadata-privacy-benchmark`](https://github.com/guyfar/metadata-privacy-benchmark): lab benchmark comparing metadata scrubbers on C2PA, Display P3 HEIC, and PDFs.

---

## Contributing & Security

Contributions are welcome. See [CONTRIBUTING.md](CONTRIBUTING.md) for the repo layout, local dev and test commands, and PR expectations, and please follow the [Code of Conduct](CODE_OF_CONDUCT.md). Report vulnerabilities privately as described in [SECURITY.md](SECURITY.md), not in public issues.

The README hero, [`docs/assets/social-card.png`](docs/assets/social-card.png), is also the **1280×640** card for GitHub **Settings → Social preview**.

---

## License

[MIT](LICENSE) © 2026 Will Bohn

Author: [Will Bohn](https://willbohn.com) · [ORCID 0009-0006-8731-496X](https://orcid.org/0009-0006-8731-496X) · [GitHub @willbohn](https://github.com/willbohn)
