import json
from typing import Any, Dict, Optional, Tuple

from . import _native


def version() -> str:
    return _native.version()


def scrub_text(
    text: str,
    preset: str = "balanced",
    normalize_homoglyphs: bool = True,
) -> Tuple[str, Dict[str, Any]]:
    cleaned, report_json = _native.scrub_text(text, preset, normalize_homoglyphs)
    return cleaned, json.loads(report_json)


def scrub_image(data: bytes, preset: str = "balanced") -> Tuple[bytes, Dict[str, Any]]:
    cleaned, report_json = _native.scrub_image(data, preset)
    return cleaned, json.loads(report_json)


def scrub_audio(
    data: bytes,
    preset: str = "balanced",
    filename: Optional[str] = None,
) -> Tuple[bytes, Dict[str, Any]]:
    cleaned, report_json = _native.scrub_audio(data, preset, filename)
    return cleaned, json.loads(report_json)


def scrub_video(
    data: bytes,
    preset: str = "balanced",
    filename: Optional[str] = None,
) -> Tuple[bytes, Dict[str, Any]]:
    cleaned, report_json = _native.scrub_video(data, preset, filename)
    return cleaned, json.loads(report_json)


__all__ = ["scrub_text", "scrub_image", "scrub_audio", "scrub_video", "version"]
