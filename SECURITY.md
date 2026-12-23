# Security Policy

## Supported versions

`media-scrub` is pre-1.0. Security fixes land on the `main` branch, and only the latest commit on `main` is supported.

| Version | Supported |
|---|---|
| `main` (latest) | Yes |
| Older commits or tags | No |

## Reporting a vulnerability

Please **do not open a public issue** for security problems, and do not post proof-of-concept exploits publicly.

Report vulnerabilities privately through GitHub Private Vulnerability Reporting:

1. Go to the [Security tab of willbohn/media-scrub](https://github.com/willbohn/media-scrub/security).
2. Click **Report a vulnerability** ([direct link](https://github.com/willbohn/media-scrub/security/advisories/new)).

Please include:

- The affected component (core crate, CLI, HTTP server, FFI, or a specific binding) and commit or version.
- The modality and input format involved (text, image, audio, video, bundle).
- Steps to reproduce, ideally with a minimal input file or command.
- The impact you see (for example crash, out-of-bounds access, denial of service, path traversal, or command injection through `ffmpeg` arguments).

## What to expect

- **Acknowledgement** within 7 days.
- **Triage and a status update** within 14 days, including whether the report is accepted and a rough fix timeline.
- **Coordinated disclosure:** we will credit you in the advisory if you want, and ask that details stay private until a fix is on `main`.

## Scope

In scope: memory-safety issues, panics or crashes on untrusted input, denial of service through crafted media, unsafe `ffmpeg` invocation, path traversal in CLI or server file handling, and server exposure issues (request limits, CORS).

Out of scope:

- Claims that a platform's AI-content detection or watermark detector did or did not flag an output. `media-scrub` deterministically removes metadata and provenance and *attenuates* robust invisible signal watermarks; it does not guarantee watermark removal, and detection results vary by platform.
- Vulnerabilities in third-party dependencies that are already tracked by the weekly `cargo audit` run, unless `media-scrub` exposes them in a new way.
