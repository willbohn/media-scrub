# Contributing to media-scrub

Thanks for helping improve `media-scrub`! Bug reports, format support, binding fixes, docs, and tests are all welcome. By participating, you agree to follow our [Code of Conduct](CODE_OF_CONDUCT.md).

## Repository layout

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

Behavior lives in `crates/media-scrub-core`. Bindings, the CLI, and the server are thin wrappers, so fix scrubbing logic in the core and keep the wrappers in sync.

## Prerequisites

| Tool | Needed for | Required? |
|---|---|---|
| Rust 1.88+ (with `rustfmt` and `clippy`) | Core, CLI, server, FFI, and all native bindings | Yes |
| `ffmpeg` on `PATH` | Audio/video scrubbing and their tests | Yes |
| Go 1.22 | Go binding | Optional |
| Python 3.9+ with `maturin` and `pytest` | Python binding | Optional |
| Node.js 22 | Node.js binding | Optional |
| Podman | Container image | Optional |
| Blood v0.0.19 | Blood binding and experimental Blood core | Optional |

## Local development and tests

These are the same commands CI runs in [`.github/workflows/ci.yml`](.github/workflows/ci.yml).

### Rust workspace

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

### Go binding

```sh
cargo build --release -p media-scrub-ffi
cd bindings/go
LD_LIBRARY_PATH=../../target/release go test -v ./...
```

(On macOS, use `DYLD_LIBRARY_PATH` instead of `LD_LIBRARY_PATH`.)

### Python binding

```sh
python -m venv .venv
.venv/bin/pip install maturin pytest
cd bindings/python
../../.venv/bin/maturin develop --release
../../.venv/bin/pytest -v
```

### Node.js binding

```sh
cd bindings/node
npm install
npm run build
npm test
```

### Container

```sh
podman build -f Containerfile -t media-scrub:ci .
```

### Blood (not run in CI)

```sh
cargo build --release -p media-scrub-ffi
cd bindings/blood
LD_LIBRARY_PATH=../../target/release blood test
LD_LIBRARY_PATH=../../target/release blood check

cd ../../experimental/blood-core
blood test
```

## Pull request expectations

- **Keep the scope focused.** One fix or feature per PR is easier to review. Open an issue first for larger changes.
- **Add tests** for new scrubbers, formats, or metadata types, including a fixture or generated input that proves the artifact is detected and removed.
- **Run the checks above** for every area you touched before opening the PR, and fill in the PR template.
- **Update docs** (README tables, binding READMEs) when behavior, formats, presets, or flags change.
- **Keep scope claims honest.** Metadata and provenance removal is exact and deterministic; robust invisible signal watermarks (SynthID, Stable Signature, Tree-Ring, AudioSeal, WavMark) are only *attenuated*. Never describe `media-scrub` as guaranteeing removal of robust signal watermarks, in code comments, docs, reports, or commit messages.
- **Report security issues privately.** See [SECURITY.md](SECURITY.md) instead of opening a public issue.

## License

By contributing, you agree that your contributions are licensed under the [MIT License](LICENSE).
