"""Generate the monochrome instance-row icons as white RGBA PNGs.

The launcher tints them at paint time by theme role, so the files carry
only shape: white pixels where the icon is, transparent elsewhere. Kept in
scripts so the set can be regenerated after tweaks.
"""

import math
import struct
import zlib
import binascii
from pathlib import Path

SIZE = 64
OUT = Path(__file__).resolve().parent.parent / "assets" / "icons"


def new_canvas():
    return bytearray(SIZE * SIZE * 4)


def set_px(px, x, y, a=255):
    if 0 <= x < SIZE and 0 <= y < SIZE:
        i = (y * SIZE + x) * 4
        px[i] = 255
        px[i + 1] = 255
        px[i + 2] = 255
        px[i + 3] = a


def rect(px, x0, y0, x1, y1):
    for y in range(y0, y1):
        for x in range(x0, x1):
            set_px(px, x, y)


def cut(px, x0, y0, x1, y1):
    for y in range(y0, y1):
        for x in range(x0, x1):
            if 0 <= x < SIZE and 0 <= y < SIZE:
                px[(y * SIZE + x) * 4 + 3] = 0


def folder(px):
    rect(px, 12, 16, 30, 26)
    rect(px, 12, 22, 52, 50)


def duplicate(px):
    rect(px, 24, 10, 54, 40)
    cut(px, 29, 15, 49, 35)
    rect(px, 10, 24, 40, 54)


def trash(px):
    rect(px, 28, 8, 36, 13)
    rect(px, 16, 13, 48, 19)
    rect(px, 22, 23, 42, 54)
    cut(px, 27, 27, 30, 50)
    cut(px, 35, 27, 38, 50)


def gear(px):
    cx, cy = 31.5, 31.5
    for y in range(SIZE):
        for x in range(SIZE):
            dx, dy = x - cx, y - cy
            r = math.hypot(dx, dy)
            ang = (math.degrees(math.atan2(dy, dx)) + 360.0) % 45.0
            if r < 9.0:
                continue
            if 12.0 <= r <= 19.0:
                set_px(px, x, y)
            elif 17.0 <= r <= 25.0 and (ang <= 12.0 or ang >= 33.0):
                set_px(px, x, y)


def encode_png(px):
    raw = b"".join(
        b"\x00" + bytes(px[y * SIZE * 4:(y + 1) * SIZE * 4]) for y in range(SIZE)
    )

    def chunk(tag, data):
        c = struct.pack(">I", len(data)) + tag + data
        return c + struct.pack(">I", binascii.crc32(tag + data) & 0xFFFFFFFF)

    ihdr = struct.pack(">IIBBBBB", SIZE, SIZE, 8, 6, 0, 0, 0)
    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", ihdr)
        + chunk(b"IDAT", zlib.compress(bytes(raw), 9))
        + chunk(b"IEND", b"")
    )


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    for name, draw in [
        ("folder", folder),
        ("duplicate", duplicate),
        ("trash", trash),
        ("repair", gear),
    ]:
        px = new_canvas()
        draw(px)
        (OUT / f"{name}.png").write_bytes(encode_png(px))
        print(f"wrote {name}.png")


if __name__ == "__main__":
    main()
