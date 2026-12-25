#!/usr/bin/env python3
"""Writes icon.icns from square PNG files: icns.py OUTPUT FOLDER

FOLDER holds 16.png, 32.png, 64.png, 128.png, 256.png, 512.png and 1024.png, drawn from
assets/logo/logo.svg. An icon file is "icns" and its length, followed by blocks of a type, a
length and a PNG. All lengths include the eight bytes in front of the content.
"""

import pathlib
import struct
import sys

# The second list is for screens with two pixels per point.
TYPES = [("icp4", 16), ("icp5", 32), ("ic07", 128), ("ic08", 256), ("ic09", 512)]
RETINA_TYPES = [("ic11", 32), ("ic12", 64), ("ic13", 256), ("ic14", 512), ("ic10", 1024)]


def block(kind, content):
    return kind.encode() + struct.pack(">I", len(content) + 8) + content


def picture(folder, size):
    content = (folder / f"{size}.png").read_bytes()
    if content[:8] != b"\x89PNG\r\n\x1a\n" or struct.unpack(">II", content[16:24]) != (size, size):
        sys.exit(f"{size}.png is not a PNG file of {size} x {size} pixels")
    return content


def main():
    output, folder = map(pathlib.Path, sys.argv[1:])
    blocks = [block(kind, picture(folder, size)) for kind, size in TYPES + RETINA_TYPES]
    output.write_bytes(block("icns", b"".join(blocks)))


main()
