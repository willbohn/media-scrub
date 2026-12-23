# `media-scrub` — Experimental Pure-Blood Core

An experimental **pure-Blood** implementation of `media-scrub` written directly in [Blood](https://github.com/anomalyco/blood) (`dev` / `v0.0.19`), with **zero Rust FFI dependencies**.

> **Status:** Experimental & fun side-quest. For production embedding across Rust, Python, Node.js, Go, and Blood, use the portable Rust core (`crates/media-scrub-core`) and its native Blood FFI binding (`bindings/blood/`).

## What's Inside

| File | Role |
|---|---|
| `package.blood` | Standalone Blood package manifest (`media_scrub_core`, no `ffi` block, `std` only) |
| `src/lib.blood` | Domain types (`ScrubPreset`, `MediaKind`, `ScrubOptions`, `ScrubReport`, `TextResult`, `ScrubError`) and the **pure-Blood Unicode text scrubber** (`std.text.decode_char` + `std.text.Builder`) |
| `src/media.blood` | **`ffmpeg`-backed image, audio, and video scrubbing** using Blood's capability-typed `std.sys.Process` service (`needs { std.sys.Process } fails { ScrubError }`) with preset-based attenuation chains |
| `src/main.blood` | CLI entrypoint (`blood run`) for scrubbing inline text, text files, images, audio, and video |
| `src/lib_tests.blood` | Blood `test` blocks covering Unicode watermark stripping, homoglyph normalization, preset parsing, and `ffmpeg` command/filter construction |

## How It Compares to the Rust Core

| Capability | Rust Core (`crates/media-scrub-core`) | Pure-Blood Core (`experimental/blood-core`) |
|---|---|---|
| Text watermarks (zero-width, bidi, variation selectors, tags, whitespace, homoglyphs) | Pure Rust | **Pure Blood** (`std.text.decode_char` + `std.text.Builder`) |
| Image metadata + signal attenuation | Pure Rust (`image` crate) | `ffmpeg` via `std.sys.Process` |
| Audio metadata + spectral attenuation | Pure Rust WAV fast-path + `ffmpeg` | `ffmpeg` via `std.sys.Process` |
| Video + embedded audio scrubbing | `ffmpeg` | `ffmpeg` via `std.sys.Process` |
| Multi-language bindings (PyO3, napi-rs, cgo, Blood FFI) | Yes | Standalone Blood package & CLI |
| Effect-typed subprocess isolation | Standard `std::process` | Compile-time `needs { std.sys.Process } fails { ScrubError }` |

## Running & Testing with Blood

Install Blood from [anomalyco/blood](https://github.com/anomalyco/blood):

```sh
curl -fsSLO https://github.com/anomalyco/blood/raw/HEAD/tools/install/install.sh && sh install.sh
export PATH="$HOME/.blood/bin:$PATH"
```

Then check, test, and run the pure-Blood core:

```sh
cd experimental/blood-core
blood check
blood test

# Scrub inline text natively in Blood
blood run -- text "Hello​ World"

# Scrub a text file
blood run -- text-file input.txt cleaned.txt

# Scrub image, audio, or video via ffmpeg
blood run -- image --preset balanced photo.jpg clean.jpg
blood run -- audio --preset balanced clip.mp3 clean.mp3
blood run -- video --preset aggressive reel.mp4 clean.mp4
```

## Notes on Blood `v0.0.19`

Blood is pre-alpha and evolves quickly. This core is authored against `anomalyco/blood` `dev` (`v0.0.19`) standard library APIs:
- `std.text.decode_char` and `std.text.Char` (refinement type over `u32`)
- `std.text.Builder` (UTF-8-preserving zero-copy builder)
- `std.sys.Process`, `std.sys.Command`, `std.sys.Output`, and `std.sys.Exit`
- `std.sys.Env`, `std.sys.Fs`, `std.sys.Stdio`, and `std.sys.Host`
