#!/usr/bin/env python3
import struct
import sys
import zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
ASSETS = ROOT / "assets"
SOURCE = ASSETS / "icon-source.png"
ICON_SIZES = (16, 20, 24, 32, 40, 48, 64, 128, 256)
APP_ICON_SIZE = 64


def read_png(path):
    data = path.read_bytes()
    if data[:8] != b"\x89PNG\r\n\x1a\n":
        raise SystemExit(f"{path} is not a PNG file")

    pos = 8
    width = height = bit_depth = color_type = interlace = None
    compressed = bytearray()
    while pos < len(data):
        length = struct.unpack(">I", data[pos : pos + 4])[0]
        kind = data[pos + 4 : pos + 8]
        chunk = data[pos + 8 : pos + 8 + length]
        pos += 12 + length
        if kind == b"IHDR":
            width, height, bit_depth, color_type, _, _, interlace = struct.unpack(
                ">IIBBBBB", chunk
            )
        elif kind == b"IDAT":
            compressed.extend(chunk)
        elif kind == b"IEND":
            break

    if bit_depth != 8 or color_type not in (2, 6) or interlace != 0:
        raise SystemExit(
            "Icon source must be a non-interlaced 8-bit RGB or RGBA PNG"
        )

    channels = 4 if color_type == 6 else 3
    stride = width * channels
    raw = zlib.decompress(bytes(compressed))
    rows = []
    previous = bytearray(stride)
    offset = 0
    for _ in range(height):
        filter_type = raw[offset]
        offset += 1
        line = bytearray(raw[offset : offset + stride])
        offset += stride
        for index in range(stride):
            left = line[index - channels] if index >= channels else 0
            up = previous[index]
            up_left = previous[index - channels] if index >= channels else 0
            if filter_type == 1:
                line[index] = (line[index] + left) & 0xFF
            elif filter_type == 2:
                line[index] = (line[index] + up) & 0xFF
            elif filter_type == 3:
                line[index] = (line[index] + ((left + up) // 2)) & 0xFF
            elif filter_type == 4:
                predictor = left + up - up_left
                pa = abs(predictor - left)
                pb = abs(predictor - up)
                pc = abs(predictor - up_left)
                nearest = left if pa <= pb and pa <= pc else (up if pb <= pc else up_left)
                line[index] = (line[index] + nearest) & 0xFF
            elif filter_type != 0:
                raise SystemExit(f"Unsupported PNG filter: {filter_type}")
        rows.append(bytes(line))
        previous = line

    pixels = []
    for row in rows:
        line = []
        for x in range(width):
            start = x * channels
            r, g, b = row[start], row[start + 1], row[start + 2]
            a = row[start + 3] if channels == 4 else 255
            line.append((r, g, b, a))
        pixels.append(line)
    return width, height, pixels


def resample(source, source_width, source_height, size):
    return [
        [
            source[min(source_height - 1, y * source_height // size)][
                min(source_width - 1, x * source_width // size)
            ]
            for x in range(size)
        ]
        for y in range(size)
    ]


def rgba_bytes(pixels):
    return bytes(channel for row in pixels for pixel in row for channel in pixel)


def png_chunk(kind, data):
    return (
        struct.pack(">I", len(data))
        + kind
        + data
        + struct.pack(">I", zlib.crc32(kind + data) & 0xFFFFFFFF)
    )


def write_png(path, pixels, size):
    rows = bytearray()
    for row in pixels:
        rows.append(0)
        for pixel in row:
            rows.extend(pixel)
    data = (
        b"\x89PNG\r\n\x1a\n"
        + png_chunk(b"IHDR", struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0))
        + png_chunk(b"IDAT", zlib.compress(bytes(rows), 9))
        + png_chunk(b"IEND", b"")
    )
    path.write_bytes(data)


def bmp_entry(pixels, size):
    row_bytes = ((size + 31) // 32) * 4
    mask = bytes(row_bytes * size)
    header = struct.pack(
        "<IiiHHIIiiII",
        40,
        size,
        size * 2,
        1,
        32,
        0,
        size * size * 4 + len(mask),
        0,
        0,
        0,
        0,
    )
    body = bytearray()
    for y in range(size - 1, -1, -1):
        for x in range(size):
            r, g, b, a = pixels[y][x]
            body.extend((b, g, r, a))
    return header + bytes(body) + mask


def write_ico(path, frames):
    images = [(size, bmp_entry(pixels, size)) for size, pixels in frames]
    header = struct.pack("<HHH", 0, 1, len(images))
    offset = 6 + 16 * len(images)
    directory = bytearray()
    for size, data in images:
        directory.extend(
            struct.pack(
                "<BBBBHHII",
                0 if size >= 256 else size,
                0 if size >= 256 else size,
                0,
                0,
                1,
                32,
                len(data),
                offset,
            )
        )
        offset += len(data)
    path.write_bytes(header + bytes(directory) + b"".join(data for _, data in images))


def main():
    if sys.version_info < (3, 8):
        raise SystemExit("Python 3.8 or newer is required")
    if not SOURCE.exists():
        raise SystemExit(f"Missing icon source: {SOURCE}")

    source_width, source_height, source = read_png(SOURCE)
    frames = [
        (size, resample(source, source_width, source_height, size))
        for size in ICON_SIZES
    ]

    write_png(ASSETS / "icon.png", resample(source, source_width, source_height, 512), 512)
    write_ico(ASSETS / "icon.ico", frames)

    app_frame = next(pixels for size, pixels in frames if size == APP_ICON_SIZE)
    (ASSETS / "icon_64.rgba").write_bytes(rgba_bytes(app_frame))

    print(f"Wrote {ASSETS / 'icon.png'}")
    print(f"Wrote {ASSETS / 'icon.ico'}")
    print(f"Wrote {ASSETS / 'icon_64.rgba'}")


if __name__ == "__main__":
    main()
