#!/usr/bin/env python3
"""Writes grain.png: the film grain deep focus lays over the wallpaper.

Specks of black and white, most of them faint, in a tile that repeats without
a seam (every pixel is its own, so there is no edge to see). The same seed gives
the same tile, so running this again changes nothing.
    python3 parts/grain.py
"""
import random
import struct
import zlib
from pathlib import Path

SIZE = 192
random.seed(1729)
rows = b""
for _ in range(SIZE):
    row = bytearray([0])  # no filter
    for _ in range(SIZE):
        v = 0 if random.random() < 0.5 else 255
        row += bytes([v, v, v, int(random.random() ** 2.2 * 255)])
    rows += bytes(row)


def chunk(kind, data):
    return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data) & 0xFFFFFFFF)


png = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", SIZE, SIZE, 8, 6, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(rows, 9)) + chunk(b"IEND", b"")
(Path(__file__).parent / "grain.png").write_bytes(png)
