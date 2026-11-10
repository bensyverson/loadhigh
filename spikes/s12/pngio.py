"""Minimal PNG reader and writer, standard library only (S11).

Reads non-interlaced 8-bit gray, RGB, indexed and RGBA files (what gbcli's
screenshots and the spike's inputs are); writes RGBA. Pixels are (r, g, b, a)
tuples in a flat row-major list.
"""

import struct
import zlib

SIGNATURE = b"\x89PNG\r\n\x1a\n"


class Image:
    def __init__(self, width, height, pixels):
        self.width = width
        self.height = height
        self.pixels = pixels  # flat list of (r, g, b, a)

    def at(self, x, y):
        return self.pixels[y * self.width + x]


def _chunk(kind, data):
    body = kind + data
    return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body))


def write(path, image):
    rows = bytearray()
    for y in range(image.height):
        rows.append(0)
        for x in range(image.width):
            rows.extend(image.at(x, y))
    header = struct.pack(">IIBBBBB", image.width, image.height, 8, 6, 0, 0, 0)
    with open(path, "wb") as f:
        f.write(SIGNATURE)
        f.write(_chunk(b"IHDR", header))
        f.write(_chunk(b"IDAT", zlib.compress(bytes(rows), 9)))
        f.write(_chunk(b"IEND", b""))


def _paeth(a, b, c):
    p = a + b - c
    pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
    if pa <= pb and pa <= pc:
        return a
    return b if pb <= pc else c


def read(path):
    with open(path, "rb") as f:
        data = f.read()
    if data[:8] != SIGNATURE:
        raise ValueError(f"{path}: not a PNG")
    pos, idat, palette, trns, header = 8, b"", None, None, None
    while pos < len(data):
        (length,) = struct.unpack(">I", data[pos : pos + 4])
        kind = data[pos + 4 : pos + 8]
        body = data[pos + 8 : pos + 8 + length]
        pos += 12 + length
        if kind == b"IHDR":
            header = struct.unpack(">IIBBBBB", body)
        elif kind == b"PLTE":
            palette = [tuple(body[i : i + 3]) for i in range(0, len(body), 3)]
        elif kind == b"tRNS":
            trns = body
        elif kind == b"IDAT":
            idat += body
    width, height, depth, ctype, _, _, interlace = header
    if interlace != 0 or (depth != 8 and not (ctype in (0, 3) and depth in (1, 2, 4))):
        raise ValueError(f"{path}: unsupported PNG (depth {depth}, type {ctype})")
    channels = {0: 1, 2: 3, 3: 1, 4: 2, 6: 4}[ctype]
    stride = (width * channels * depth + 7) // 8
    step = max(1, channels * depth // 8)  # filter byte distance
    raw = zlib.decompress(idat)
    prev = bytearray(stride)
    pixels = []
    for y in range(height):
        base = y * (stride + 1)
        ftype = raw[base]
        line = bytearray(raw[base + 1 : base + 1 + stride])
        for i in range(stride):
            a = line[i - step] if i >= step else 0
            b = prev[i]
            c = prev[i - step] if i >= step else 0
            if ftype == 1:
                line[i] = (line[i] + a) & 255
            elif ftype == 2:
                line[i] = (line[i] + b) & 255
            elif ftype == 3:
                line[i] = (line[i] + ((a + b) >> 1)) & 255
            elif ftype == 4:
                line[i] = (line[i] + _paeth(a, b, c)) & 255
        prev = line
        for x in range(width):
            if depth < 8:
                shift = 8 - depth - (x * depth) % 8
                p = [(line[x * depth // 8] >> shift) & ((1 << depth) - 1)]
                if ctype == 0:
                    p = [p[0] * 255 // ((1 << depth) - 1)]
            else:
                p = line[x * channels : (x + 1) * channels]
            if ctype == 0:
                pixels.append((p[0], p[0], p[0], 255))
            elif ctype == 2:
                pixels.append((p[0], p[1], p[2], 255))
            elif ctype == 3:
                r, g, b = palette[p[0]]
                alpha = trns[p[0]] if trns and p[0] < len(trns) else 255
                pixels.append((r, g, b, alpha))
            elif ctype == 4:
                pixels.append((p[0], p[0], p[0], p[1]))
            else:
                pixels.append(tuple(p))
    return Image(width, height, pixels)
