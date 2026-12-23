# Blood Bindings for `media-scrub`

Native FFI bindings for the [Blood](https://github.com/anomalyco/blood) programming language (`v0.0.19+`), linking directly against `libmedia_scrub_ffi`.

## Prerequisites

1. Build the Rust C-FFI shared/static library from the repository root:
   ```sh
   cargo build --release -p media-scrub-ffi
   ```
2. Install the Blood toolchain (see [anomalyco/blood](https://github.com/anomalyco/blood)):
   ```sh
   curl -fsSLO https://github.com/anomalyco/blood/raw/HEAD/tools/install/install.sh && sh install.sh
   ```

## Test & Check Locally

```sh
cd bindings/blood
LD_LIBRARY_PATH=../../target/release blood test
LD_LIBRARY_PATH=../../target/release blood check
```

(On macOS, set `DYLD_LIBRARY_PATH=../../target/release`.)

## Using from Another Blood Project

Add this package with `--allow-ffi` (required by Blood's capability model for FFI packages):

```sh
blood pkg add github:willbohn/media-scrub@v0.1.0 --path bindings/blood --allow-ffi
```

Then provide `media_scrub.MediaScrubFfi` in your application or tests:

```blood
provide { media_scrub.MediaScrubFfi, std.Unsafe } {
    let clean = media_scrub.scrub_text(dirty_text, .Balanced)?
}
```
