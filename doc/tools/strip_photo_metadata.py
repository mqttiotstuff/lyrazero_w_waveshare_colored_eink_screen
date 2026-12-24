#!/usr/bin/env python3
"""Copy a JPEG without its metadata: position, date, phone model, thumbnail.

Only the rotation tag is kept. The picture data is copied byte for byte, so
colour measurements do not change. Run it before adding a phone photo to git.

    python3 doc/tools/strip_photo_metadata.py photo.jpg clean.jpg
"""
import struct
import sys
from pathlib import Path


def rotation(exif):
    """Value of the Orientation tag in an Exif segment, 1 if absent."""
    tiff = exif[6:]
    order = "<" if tiff[:2] == b"II" else ">"
    at = struct.unpack(order + "I", tiff[4:8])[0]
    for i in range(struct.unpack(order + "H", tiff[at : at + 2])[0]):
        entry = tiff[at + 2 + 12 * i : at + 14 + 12 * i]
        if struct.unpack(order + "H", entry[:2])[0] == 0x0112:
            return struct.unpack(order + "H", entry[8:10])[0]
    return 1


def strip(data):
    if data[:2] != b"\xff\xd8":
        raise ValueError("not a JPEG file")
    kept, turn, at = [], 1, 2
    while data[at + 1] != 0xDA:
        end = at + 2 + struct.unpack(">H", data[at + 2 : at + 4])[0]
        marker, body = data[at + 1], data[at + 4 : end]
        if marker == 0xE1 and body.startswith(b"Exif\0\0"):
            turn = rotation(body)
        # APP2 holds the colour profile. The other APPn blocks and comments go.
        if not (0xE1 <= marker <= 0xEF or marker == 0xFE) or marker == 0xE2 and body.startswith(b"ICC_PROFILE"):
            kept.append(data[at:end])
        at = end
    # Phones append private blocks after the end of the picture.
    scan = data[at : data.rindex(b"\xff\xd9") + 2]
    tiff = b"II*\0" + struct.pack("<IHHHIHHI", 8, 1, 0x0112, 3, 1, turn, 0, 0)
    exif = b"Exif\0\0" + tiff
    return b"\xff\xd8\xff\xe1" + struct.pack(">H", len(exif) + 2) + exif + b"".join(kept) + scan


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    Path(sys.argv[2]).write_bytes(strip(Path(sys.argv[1]).read_bytes()))
