from typing import Any, Dict, Optional, Tuple

def version() -> str: ...
def scrub_text(
    text: str,
    preset: str = "balanced",
    normalize_homoglyphs: bool = True,
) -> Tuple[str, Dict[str, Any]]: ...
def scrub_image(data: bytes, preset: str = "balanced") -> Tuple[bytes, Dict[str, Any]]: ...
def scrub_audio(
    data: bytes,
    preset: str = "balanced",
    filename: Optional[str] = None,
) -> Tuple[bytes, Dict[str, Any]]: ...
def scrub_video(
    data: bytes,
    preset: str = "balanced",
    filename: Optional[str] = None,
) -> Tuple[bytes, Dict[str, Any]]: ...
