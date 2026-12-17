#!/usr/bin/env python3
"""Build the app icon files from the two drawings in assets/icon.

Needs rsvg-convert (librsvg) and Pillow. Run it after changing a drawing:

    python3 tools/make_icon.py

Writes assets/icon/fizz-control.ico (Windows program file),
assets/icon/window.png (window icon, loaded in src/main.rs) and
linux/icons/<size>.png (Linux application menu).
"""

import io
import struct
import subprocess
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
ICON = ROOT / "assets" / "icon"
LINUX = ROOT / "linux" / "icons"

# The detailed drawing turns to mush below this size.
DETAILED_FROM = 48


def render(size: int, drawing: str | None = None) -> Image.Image:
    if drawing is None:
        drawing = "fizz-control" if size >= DETAILED_FROM else "fizz-control-small"
    png = subprocess.run(
        ["rsvg-convert", "-w", str(size), "-h", str(size), ICON / f"{drawing}.svg"],
        check=True,
        capture_output=True,
    ).stdout
    return Image.open(io.BytesIO(png)).convert("RGBA")


def png_bytes(image: Image.Image) -> bytes:
    out = io.BytesIO()
    image.save(out, "PNG", optimize=True)
    return out.getvalue()


def bitmap_bytes(image: Image.Image) -> bytes:
    """A 32-bit icon bitmap: header (double height), pixels, transparency mask."""
    size = image.width
    header = struct.pack("<IiiHHIIiiII", 40, size, size * 2, 1, 32, 0, 0, 0, 0, 0, 0)
    flipped = image.transpose(Image.Transpose.FLIP_TOP_BOTTOM)
    stride = (size + 31) // 32 * 4
    alpha = flipped.getchannel("A").tobytes()
    mask = bytearray(stride * size)
    for i, a in enumerate(alpha):
        if a == 0:
            mask[i // size * stride + i % size // 8] |= 0x80 >> (i % size % 8)
    return header + flipped.tobytes("raw", "BGRA") + bytes(mask)


def write_ico(path: Path, sizes: list[int]) -> None:
    # Bitmaps for the small sizes, which every Windows program can read; PNG
    # for 256 px, as Windows expects.
    frames = [(s, (png_bytes if s >= 256 else bitmap_bytes)(render(s))) for s in sizes]
    offset = 6 + 16 * len(frames)
    entries = b""
    for size, data in frames:
        entries += struct.pack("<BBBBHHII", size % 256, size % 256, 0, 0, 1, 32, len(data), offset)
        offset += len(data)
    path.write_bytes(struct.pack("<HHH", 0, 1, len(frames)) + entries + b"".join(d for _, d in frames))


def main() -> None:
    write_ico(ICON / "fizz-control.ico", [16, 20, 24, 32, 40, 48, 64, 128, 256])
    # eframe scales this one picture down for the title bar and the taskbar, so
    # it uses the simplified drawing.
    (ICON / "window.png").write_bytes(png_bytes(render(128, "fizz-control-small")))
    LINUX.mkdir(exist_ok=True)
    for size in [16, 24, 32, 48, 64, 128, 256]:
        (LINUX / f"{size}.png").write_bytes(png_bytes(render(size)))


if __name__ == "__main__":
    main()
