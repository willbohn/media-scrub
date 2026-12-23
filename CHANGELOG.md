# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-12-23

Initial release of `media-scrub`: strip provenance metadata and attenuate invisible watermarks across text, images, audio, and video.

### Added

- **Rust core** (`crates/media-scrub-core`) covering five modalities: text, image, standalone audio, video with embedded audio, and mixed bundles.
  - Deterministic metadata and provenance removal: C2PA / JUMBF, EXIF, XMP, IPTC, PNG text chunks, JPEG comments, ICC profiles, ID3 / Vorbis comments / MP4 atoms / RIFF metadata, container and chapter metadata, and invisible Unicode (zero-width characters, bidi overrides, variation selectors, Unicode Tags, homoglyphs).
  - Signal-level attenuation passes for robust invisible watermarks (e.g. SynthID, Stable Signature, Tree-Ring, AudioSeal, WavMark) on the `balanced` and `aggressive` presets.
  - Three presets: `metadata` (lossless metadata-only), `balanced` (default), and `aggressive`.
  - JSON audit report per scrub listing detected artifacts and applied transforms.
- **CLI** (`media-scrub`) with `text`, `image`, `audio`, `video`, and `bundle` subcommands and `--json` output.
- **Scale-to-zero HTTP server** (`media-scrub-server`) with a Podman-first `Containerfile` and a Google Cloud Run manifest (`deploy/cloud-run.yaml`).
- **Native language bindings**: Go (cgo), Python (PyO3), Node.js (napi-rs), and Blood over the C ABI (`media-scrub-ffi`).
- **Experimental pure-Blood core** (`experimental/blood-core/`) with no Rust FFI dependencies.
- **CI and automation**: GitHub Actions CI across Linux, macOS, and Windows plus the Go, Python, Node, and Podman builds; weekly Dependabot updates; weekly `cargo audit` / `cargo outdated` checks.
- **Automated releases**: pushing a `v*` tag builds prebuilt CLI archives for Linux (`x86_64`), macOS (Apple silicon), and Windows (`x86_64`) with `SHA256SUMS.txt`, publishes a GitHub Release, and pushes the OCI image to `ghcr.io/willbohn/media-scrub` (`:<tag>` and `:latest`).
- Project docs: README with caveats and related projects, `CONTRIBUTING.md`, `SECURITY.md`, `CODE_OF_CONDUCT.md`, issue/PR templates, `CODEOWNERS`, and `CITATION.cff`.

[0.1.0]: https://github.com/willbohn/media-scrub/releases/tag/v0.1.0
