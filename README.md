# media-scrub

Strip AI provenance metadata and attenuate invisible watermarks across **text**, **images**, **standalone audio**, **video (including embedded audio)**, and **mixed bundles** — built to prevent false-positive AI flagging on social platforms (X, Facebook, Instagram, email, etc.).

Built as a **portable Rust core** with:
- **Cross-platform CLI** (`media-scrub`)
- **Scale-to-zero HTTP server** (`media-scrub-server`) with a **Podman-first `Containerfile`** and Google Cloud Run manifest
- **Native bindings** for **Rust**, **Python** (PyO3), **Node.js** (napi-rs), **Go** (cgo), and **[Blood](https://github.com/anomalyco/blood)** (C-FFI)

---

## What It Strips vs. What It Attenuates

Be clear about the boundary between exact metadata removal and signal-level watermark disruption:

| Media | Deterministic Removal (`metadata`, `balanced`, `aggressive`) | Signal-Level Attenuation (`balanced` / `aggressive`) |
|---|---|---|
| **Text** | Zero-width & invisible Unicode (`U+200B..U+200F`, `U+2060..U+206F`, `U+FEFF`, `U+00AD`), bidi overrides/isolates, variation selectors, Unicode Tag block (`U+E0000..U+E007F`), suspicious non-ASCII spaces, Cyrillic/Greek/fullwidth homoglyphs | Pluggable `TextRewriter` trait hook in Rust for optional statistical token-distribution paraphrasing |
| **Images** (PNG, JPEG, WebP, GIF, BMP, TIFF) | Full pixel decode + clean re-encode: removes **C2PA / JUMBF**, **EXIF**, **XMP**, **IPTC/8BIM**, PNG `tEXt`/`zTXt`/`iTXt`, JPEG `COM` comments, ICC profiles | Targets **SynthID**, **Stable Signature**, **Tree-Ring**: subtle edge crop + Lanczos/bicubic resample, YCbCr micro-perturbation, optional 96% round-trip resample, gamma jitter & mild unsharp pass |
| **Audio** (WAV, MP3, FLAC, OGG, M4A/AAC) | Strips ID3v1/v2, Vorbis comments, MP4 `udta`/`©too` atoms, RIFF/WAV `LIST`/`INFO`/`bext`/`iXML`, C2PA boxes (pure-Rust fast path for WAV `metadata`) | Targets **SynthID Audio**, **AudioSeal**, **WavMark**: high/low-pass shaping, micro-pitch/tempo round-trip, sample-rate resampling + triangular dither, clean re-encode via `ffmpeg` |
| **Video** (MP4, MOV, MKV, WebM + embedded audio) | Strips all container, stream, and chapter metadata (`-map_metadata -1 -map_chapters -1`) via `ffmpeg` | Spatial crop/scale resample, temporal micro-noise, clean H.264 GOP/bitrate reset **plus** embedded audio track scrubbing through the audio attenuation pipeline |

> **Honest note on trade-offs:** Metadata & provenance stripping is 100% deterministic. Robust imperceptible watermarks (such as Google SynthID) are embedded in frequency/perceptual domains, so weakening them requires mild signal transforms (`balanced` minimizes visible/audible change; `aggressive` trades slight fidelity for stronger disruption).

---

## Repository Layout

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
Containerfile           # Multi-stage Podman-first OCI image
deploy/cloud-run.yaml   # Google Cloud Run scale-to-zero service spec
```

---

## Quickstart: CLI

```sh
cargo build --release -p media-scrub-cli

# Scrub text from stdin or argument
./target/release/media-scrub text "Hello​ world!" --json

# Scrub an image (presets: metadata | balanced | aggressive)
./target/release/media-scrub image -i photo.png -o clean.png --preset balanced --json

# Scrub standalone audio or video (including embedded audio)
./target/release/media-scrub audio -i clip.mp3 -o clean.mp3 --preset balanced
./target/release/media-scrub video -i reel.mp4 -o clean.mp4 --preset balanced

# Scrub a mixed bundle (post text + images + audio + video) in one command
./target/release/media-scrub bundle \
  --text "Post caption" \
  --image photo.png \
  --audio clip.mp3 \
  --video reel.mp4 \
  -o ./scrubbed_out --json
```

---

## Quickstart: Podman & Google Cloud Run (Scale-to-Zero)

### Run locally with Podman

```sh
podman build -f Containerfile -t media-scrub:latest .
podman run --rm -p 8080:8080 media-scrub:latest
```

Test endpoints:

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
# Push OCI image built with Podman to Artifact Registry
podman tag media-scrub:latest REGION-docker.pkg.dev/PROJECT_ID/media-scrub/media-scrub:latest
podman push REGION-docker.pkg.dev/PROJECT_ID/media-scrub/media-scrub:latest

# Deploy with min-instances=0 (or apply deploy/cloud-run.yaml)
gcloud run deploy media-scrub \
  --image REGION-docker.pkg.dev/PROJECT_ID/media-scrub/media-scrub:latest \
  --region REGION \
  --min-instances 0 \
  --memory 2Gi \
  --cpu 2
```

---

## Embedding Directly in Your Application

### Rust

```rust
use media_scrub_core::{scrub_image, scrub_text, ScrubOptions, ScrubPreset};

let opts = ScrubOptions::with_preset(ScrubPreset::Balanced);
let clean_text = scrub_text("Hello​ world!", &opts)?;
let clean_img = scrub_image(&png_bytes, &opts)?;
```

### Python (PyO3)

```sh
cd bindings/python && maturin develop --release
```

```python
import media_scrub

clean_text, report = media_scrub.scrub_text("Hello\u200b world!", preset="balanced")
clean_bytes, img_report = media_scrub.scrub_image(png_bytes, preset="balanced")
```

### Node.js (napi-rs)

```sh
cd bindings/node && npm install && npm run build
```

```js
const { scrubText, scrubImage } = require("@willbohn/media-scrub");
const { text, reportJson } = scrubText("Hello\u200b world!", "balanced");
const { data } = scrubImage(pngBuffer, "balanced");
```

### Go (cgo)

```sh
cargo build --release -p media-scrub-ffi
cd bindings/go && LD_LIBRARY_PATH=../../target/release go test -v ./...
```

```go
clean, report, err := mediascrub.ScrubText(dirty, mediascrub.PresetBalanced)
cleanImg, imgReport, err := mediascrub.ScrubImage(pngBytes, mediascrub.PresetBalanced)
```

### Blood ([anomalyco/blood](https://github.com/anomalyco/blood))

```sh
cargo build --release -p media-scrub-ffi
cd bindings/blood && LD_LIBRARY_PATH=../../target/release blood test
```

See [`bindings/blood/README.md`](bindings/blood/README.md) for Blood package integration (`blood pkg add ... --allow-ffi`).

---

## CI & Automated Dependency Updates

- **`.github/workflows/ci.yml`**: Runs `cargo fmt`, `cargo clippy`, and `cargo test --workspace` across Linux, macOS, and Windows, tests Go/Python/Node native bindings, and builds `Containerfile` with Podman.
- **`.github/dependabot.yml`**: Weekly grouped dependency updates across Cargo, npm, pip, Go modules, Containerfile base images, and GitHub Actions.
- **`.github/workflows/dependency-check.yml`**: Weekly `cargo audit` and `cargo outdated` checks.

## License

MIT
