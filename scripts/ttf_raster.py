"""ttf_raster.py: a small TrueType reader and rasterizer for pixel fonts, in
the standard library alone: glyf outlines (simple and composite), cmap
formats 4 and 12, hmtx, and gvar so a variable font can be read at a chosen
weight. It draws unhinted, sampling the outline at each pixel's center
by default, which is exact for the axis-aligned outlines of a pixel font drawn
at a size that is a whole number of its pixels. Between those sizes a center
can land in a notch or gap narrower than a pixel (Pixelify's B drew as G at 14
px), so `samples` asks for a pixel's area instead.

Scope is what the music app's three fonts need: no OpenType layout (GSUB,
GPOS), no avar remapping, no hinting.
"""

import struct


class Font:
    def __init__(self, path):
        with open(path, "rb") as f:
            self.data = f.read()
        d = self.data
        n = struct.unpack(">H", d[4:6])[0]
        self.tables = {}
        for i in range(n):
            tag, _, off, ln = struct.unpack(">4sIII", d[12 + 16 * i:28 + 16 * i])
            self.tables[tag.decode("latin-1")] = (off, ln)
        o = self.tables["head"][0]
        self.upem = struct.unpack(">H", d[o + 18:o + 20])[0]
        self.long_loca = struct.unpack(">h", d[o + 50:o + 52])[0] == 1
        o = self.tables["maxp"][0]
        self.num_glyphs = struct.unpack(">H", d[o + 4:o + 6])[0]
        o = self.tables["hhea"][0]
        self.ascent, self.descent = struct.unpack(">hh", d[o + 4:o + 8])
        self.num_hmetrics = struct.unpack(">H", d[o + 34:o + 36])[0]
        self.cmap = self._read_cmap()
        self.axes = self._read_axes()

    def _read_axes(self):
        """[(tag, min, default, max)] of fvar, empty for a static font."""
        if "fvar" not in self.tables:
            return []
        d, o = self.data, self.tables["fvar"][0]
        axes_off, _, count, size = struct.unpack(">HHHH", d[o + 4:o + 12])
        out = []
        for i in range(count):
            p = o + axes_off + i * size
            tag, mn, df, mx = struct.unpack(">4siii", d[p:p + 16])
            out.append((tag.decode(), mn / 65536, df / 65536, mx / 65536))
        return out

    def normalized(self, settings):
        """Normalized axis coordinates (-1..1) for {tag: value}; an axis not
        named stays at its default. No avar, which none of our fonts has."""
        coords = []
        for tag, mn, df, mx in self.axes:
            v = min(max(settings.get(tag, df), mn), mx)
            if v < df:
                coords.append((v - df) / (df - mn))
            elif v > df:
                coords.append((v - df) / (mx - df))
            else:
                coords.append(0.0)
        return coords

    def _read_cmap(self):
        d, base = self.data, self.tables["cmap"][0]
        n = struct.unpack(">H", d[base + 2:base + 4])[0]
        best, best_rank = None, -1
        for i in range(n):
            pid, eid, off = struct.unpack(">HHI", d[base + 4 + 8 * i:base + 12 + 8 * i])
            rank = {(3, 10): 3, (0, 4): 3, (3, 1): 2, (0, 3): 2}.get((pid, eid), 0)
            if rank > best_rank:
                best, best_rank = base + off, rank
        fmt = struct.unpack(">H", d[best:best + 2])[0]
        out = {}
        if fmt == 4:
            segx2 = struct.unpack(">H", d[best + 6:best + 8])[0]
            seg = segx2 // 2
            ends = struct.unpack(f">{seg}H", d[best + 14:best + 14 + segx2])
            p = best + 16 + segx2
            starts = struct.unpack(f">{seg}H", d[p:p + segx2])
            p += segx2
            deltas = struct.unpack(f">{seg}h", d[p:p + segx2])
            p += segx2
            ro_at = p
            ranges = struct.unpack(f">{seg}H", d[p:p + segx2])
            for s in range(seg):
                for c in range(starts[s], ends[s] + 1):
                    if c == 0xFFFF:
                        continue
                    if ranges[s] == 0:
                        g = (c + deltas[s]) & 0xFFFF
                    else:
                        q = ro_at + 2 * s + ranges[s] + 2 * (c - starts[s])
                        g = struct.unpack(">H", d[q:q + 2])[0]
                        if g:
                            g = (g + deltas[s]) & 0xFFFF
                    if g:
                        out[c] = g
        elif fmt == 12:
            ng = struct.unpack(">I", d[best + 12:best + 16])[0]
            for i in range(ng):
                a, b, g = struct.unpack(">III", d[best + 16 + 12 * i:best + 28 + 12 * i])
                for c in range(a, b + 1):
                    out[c] = g + c - a
        else:
            raise ValueError(f"cmap format {fmt} not supported")
        return out

    def glyph_id(self, ch):
        return self.cmap.get(ord(ch), 0)

    def _glyph_bytes(self, gid):
        d = self.data
        lo = self.tables["loca"][0]
        if self.long_loca:
            a, b = struct.unpack(">II", d[lo + 4 * gid:lo + 4 * gid + 8])
        else:
            a, b = (x * 2 for x in struct.unpack(">HH", d[lo + 2 * gid:lo + 2 * gid + 4]))
        g = self.tables["glyf"][0]
        return d[g + a:g + b]

    def _hmtx(self, gid):
        d, o = self.data, self.tables["hmtx"][0]
        i = min(gid, self.num_hmetrics - 1)
        adv = struct.unpack(">H", d[o + 4 * i:o + 4 * i + 2])[0]
        if gid < self.num_hmetrics:
            lsb = struct.unpack(">h", d[o + 4 * gid + 2:o + 4 * gid + 4])[0]
        else:
            q = o + 4 * self.num_hmetrics + 2 * (gid - self.num_hmetrics)
            lsb = struct.unpack(">h", d[q:q + 2])[0]
        return adv, lsb

    def outline(self, gid, coords, depth=0):
        """(contours, advance) in font units: contours are lists of
        (x, y, on_curve), with the variation deltas for `coords` applied."""
        raw = self._glyph_bytes(gid)
        adv, lsb = self._hmtx(gid)
        if not raw:
            pts, ends, comps, xmin = [], [], [], 0
        else:
            nc, xmin = struct.unpack(">hh", raw[:4])
            if nc >= 0:
                pts, ends = self._simple(raw, nc)
                comps = []
            else:
                pts, ends, comps = [], [], self._components(raw)
        # Phantom points: left side bearing origin, advance, then vertical.
        n_real = len(pts) if not comps else len(comps)
        phantom = [(xmin - lsb, 0), (xmin - lsb + adv, 0), (0, 0), (0, 0)]
        if coords and any(coords) and "gvar" in self.tables:
            base = [(x, y) for x, y, _ in pts] if not comps else [(c[2], c[3]) for c in comps]
            deltas = self._gvar_deltas(gid, coords, base + phantom, ends, n_real)
            if deltas:
                if not comps:
                    pts = [(x + deltas[i][0], y + deltas[i][1], on) for i, (x, y, on) in enumerate(pts)]
                else:
                    comps = [(c[0], c[1], c[2] + deltas[i][0], c[3] + deltas[i][1], c[4]) for i, c in enumerate(comps)]
                phantom = [(phantom[k][0] + deltas[n_real + k][0], phantom[k][1] + deltas[n_real + k][1]) for k in range(4)]
        adv = round(phantom[1][0] - phantom[0][0])
        contours = []
        if comps:
            for gi, _, dx, dy, scale in comps:
                sub, _ = self.outline(gi, coords, depth + 1)
                for c in sub:
                    contours.append([(x * scale[0] + dx, y * scale[3] + dy, on) for x, y, on in c])
        else:
            start = 0
            for e in ends:
                contours.append(pts[start:e + 1])
                start = e + 1
        return contours, adv

    @staticmethod
    def _simple(raw, nc):
        ends = list(struct.unpack(f">{nc}H", raw[10:10 + 2 * nc]))
        n = ends[-1] + 1 if ends else 0
        p = 10 + 2 * nc
        ilen = struct.unpack(">H", raw[p:p + 2])[0]
        p += 2 + ilen
        flags = []
        while len(flags) < n:
            f = raw[p]
            p += 1
            flags.append(f)
            if f & 8:
                r = raw[p]
                p += 1
                flags.extend([f] * r)
        xs, ys, v = [], [], 0
        for f in flags:
            if f & 2:
                dx = raw[p]
                p += 1
                v += dx if f & 16 else -dx
            elif not f & 16:
                v += struct.unpack(">h", raw[p:p + 2])[0]
                p += 2
            xs.append(v)
        v = 0
        for f in flags:
            if f & 4:
                dy = raw[p]
                p += 1
                v += dy if f & 32 else -dy
            elif not f & 32:
                v += struct.unpack(">h", raw[p:p + 2])[0]
                p += 2
            ys.append(v)
        return [(xs[i], ys[i], bool(flags[i] & 1)) for i in range(n)], ends

    @staticmethod
    def _components(raw):
        p, out = 10, []
        while True:
            flags, gi = struct.unpack(">HH", raw[p:p + 4])
            p += 4
            if flags & 1:
                a, b = struct.unpack(">hh", raw[p:p + 4])
                p += 4
            else:
                a, b = struct.unpack(">bb", raw[p:p + 2])
                p += 2
            if not flags & 2:
                raise ValueError("composite glyph with point-matching arguments")
            sc = [1.0, 0.0, 0.0, 1.0]
            if flags & 8:
                sc[0] = sc[3] = struct.unpack(">h", raw[p:p + 2])[0] / 16384
                p += 2
            elif flags & 0x40:
                sc[0], sc[3] = (v / 16384 for v in struct.unpack(">hh", raw[p:p + 4]))
                p += 4
            elif flags & 0x80:
                sc = [v / 16384 for v in struct.unpack(">hhhh", raw[p:p + 8])]
                p += 8
            out.append((gi, flags, a, b, sc))
            if not flags & 0x20:
                return out

    def _gvar_deltas(self, gid, coords, base, ends, n_real):
        """Per-point (dx, dy) for `base` (points then 4 phantoms), or None."""
        d, g = self.data, self.tables["gvar"][0]
        axis_count, shared_n, shared_off, glyph_n, flags, arr_off = struct.unpack(
            ">HHIHHI", d[g + 4:g + 20])
        if flags & 1:
            a, b = struct.unpack(">II", d[g + 20 + 4 * gid:g + 28 + 4 * gid])
        else:
            a, b = (x * 2 for x in struct.unpack(">HH", d[g + 20 + 2 * gid:g + 24 + 2 * gid]))
        if a == b:
            return None
        shared = [struct.unpack(f">{axis_count}h", d[g + shared_off + 2 * axis_count * i:
                                                      g + shared_off + 2 * axis_count * (i + 1)])
                  for i in range(shared_n)]
        gd = g + arr_off + a
        count, data_off = struct.unpack(">HH", d[gd:gd + 4])
        has_shared_pts = bool(count & 0x8000)
        count &= 0x0FFF
        p = gd + 4
        headers = []
        for _ in range(count):
            size, idx = struct.unpack(">HH", d[p:p + 4])
            p += 4
            peak = start = end = None
            if idx & 0x8000:
                peak = [v / 16384 for v in struct.unpack(f">{axis_count}h", d[p:p + 2 * axis_count])]
                p += 2 * axis_count
            else:
                peak = [v / 16384 for v in shared[idx & 0x0FFF]]
            if idx & 0x4000:
                start = [v / 16384 for v in struct.unpack(f">{axis_count}h", d[p:p + 2 * axis_count])]
                p += 2 * axis_count
                end = [v / 16384 for v in struct.unpack(f">{axis_count}h", d[p:p + 2 * axis_count])]
                p += 2 * axis_count
            headers.append((size, idx, peak, start, end))
        q = gd + data_off
        shared_pts = None
        if has_shared_pts:
            shared_pts, q = _packed_points(d, q)
        total = [[0.0, 0.0] for _ in base]
        touched_any = False
        for size, idx, peak, start, end in headers:
            scalar = 1.0
            for i, c in enumerate(coords):
                pk = peak[i]
                if pk == 0:
                    continue
                s, e = (start[i], end[i]) if start else (min(0, pk), max(0, pk))
                if c < s or c > e:
                    scalar = 0.0
                    break
                scalar *= (c - s) / (pk - s) if c < pk else ((e - c) / (e - pk) if c > pk else 1.0)
            body_end = q + size
            if scalar == 0.0:
                q = body_end
                continue
            pts = shared_pts
            if idx & 0x2000:
                pts, q = _packed_points(d, q)
            npts = len(base) if pts is None else len(pts)
            dx, q = _packed_deltas(d, q, npts)
            dy, q = _packed_deltas(d, q, npts)
            q = body_end
            touched_any = True
            if pts is None:
                dxs, dys = dx, dy
            else:
                dxs, dys = [None] * len(base), [None] * len(base)
                for k, pi in enumerate(pts):
                    if pi < len(base):
                        dxs[pi], dys[pi] = dx[k], dy[k]
                dxs = _iup(base, ends, dxs, 0, n_real)
                dys = _iup(base, ends, dys, 1, n_real)
            for i in range(len(base)):
                total[i][0] += dxs[i] * scalar
                total[i][1] += dys[i] * scalar
        return total if touched_any else None


def _packed_points(d, p):
    n = d[p]
    p += 1
    if n & 0x80:
        n = ((n & 0x7F) << 8) | d[p]
        p += 1
    if n == 0:
        return None, p
    pts, last = [], 0
    while len(pts) < n:
        c = d[p]
        p += 1
        run = (c & 0x7F) + 1
        for _ in range(run):
            if c & 0x80:
                last += struct.unpack(">H", d[p:p + 2])[0]
                p += 2
            else:
                last += d[p]
                p += 1
            pts.append(last)
    return pts, p


def _packed_deltas(d, p, n):
    out = []
    while len(out) < n:
        c = d[p]
        p += 1
        run = (c & 0x3F) + 1
        if c & 0x80:
            out.extend([0] * run)
        elif c & 0x40:
            out.extend(struct.unpack(f">{run}h", d[p:p + 2 * run]))
            p += 2 * run
        else:
            out.extend(struct.unpack(f">{run}b", d[p:p + run]))
            p += run
    return out[:n], p


def _iup(base, ends, deltas, axis, n_real):
    """Interpolate the deltas of untouched points along each contour; the
    phantom points (past n_real) are never interpolated. For a composite
    glyph (no contours) every delta is already explicit."""
    out = [0.0 if v is None else v for v in deltas]
    if not ends:
        return out
    start = 0
    for e in ends:
        idx = list(range(start, e + 1))
        start = e + 1
        touched = [i for i in idx if deltas[i] is not None]
        if not touched:
            continue
        if len(touched) == 1:
            for i in idx:
                out[i] = deltas[touched[0]]
            continue
        for a, b in zip(touched, touched[1:] + [touched[0]]):
            # The points strictly between a and b, wrapping around the contour.
            i = idx[(idx.index(a) + 1) % len(idx)]
            while i != b:
                out[i] = _interp(base[i][axis], base[a][axis], base[b][axis], deltas[a], deltas[b])
                i = idx[(idx.index(i) + 1) % len(idx)]
    return out


def _interp(x, x1, x2, d1, d2):
    if x1 == x2:
        return d1 if d1 == d2 else 0.0
    if x1 > x2:
        x1, x2, d1, d2 = x2, x1, d2, d1
    if x <= x1:
        return d1
    if x >= x2:
        return d2
    return d1 + (d2 - d1) * (x - x1) / (x2 - x1)


def _flatten(contours):
    """Polygons (lists of (x, y)) with TrueType quadratic curves flattened."""
    polys = []
    for c in contours:
        if len(c) < 2:
            continue
        # Insert the implied on-curve points between consecutive off-curve ones.
        pts = []
        for i, (x, y, on) in enumerate(c):
            pts.append((x, y, on))
            nx, ny, non = c[(i + 1) % len(c)]
            if not on and not non:
                pts.append(((x + nx) / 2, (y + ny) / 2, True))
        k = next((i for i, p in enumerate(pts) if p[2]), None)
        if k is None:
            continue
        pts = pts[k:] + pts[:k]
        poly = [(pts[0][0], pts[0][1])]
        i = 1
        while i <= len(pts):
            x, y, on = pts[i % len(pts)]
            if on:
                poly.append((x, y))
                i += 1
            else:
                nx, ny, _ = pts[(i + 1) % len(pts)]
                x0, y0 = poly[-1]
                for t in range(1, 9):
                    u = t / 8
                    poly.append(((1 - u) ** 2 * x0 + 2 * u * (1 - u) * x + u * u * nx,
                                 (1 - u) ** 2 * y0 + 2 * u * (1 - u) * y + u * u * ny))
                i += 2
        polys.append(poly)
    return polys


def _inside(polys, px, py):
    """Nonzero winding of (px, py) over the polygons."""
    wn = 0
    for poly in polys:
        for i in range(len(poly)):
            x0, y0 = poly[i]
            x1, y1 = poly[(i + 1) % len(poly)]
            if (y0 <= py) != (y1 <= py):
                t = (py - y0) / (y1 - y0)
                if x0 + t * (x1 - x0) > px:
                    wn += 1 if y1 > y0 else -1
    return wn != 0


def rasterize(font, ch, size, settings=None, samples=1, threshold=0.5, align_left=False):
    """The glyph for `ch` at `size` px per em (or an (x, y) pair of sizes, to
    stretch a face to a fixed height): ({(x, y)}, advance) with x
    right of the pen and y up from the baseline, both whole pixels. A pixel
    is ink when at least `threshold` of its `samples` x `samples` grid of
    points is inside the outline (one sample is the pixel's center).
    `settings` is {axis tag: value} for a variable font; unnamed axes stay at
    their defaults. With `align_left` the leftmost point of the outline is
    moved to x = 0."""
    coords = font.normalized(settings or {})
    contours, adv = font.outline(font.glyph_id(ch), coords)
    sx, sy = size if isinstance(size, tuple) else (size, size)
    scale, sy = sx / font.upem, sy / font.upem
    polys = _flatten([[(x * scale, y * sy, on) for x, y, on in c] for c in contours])
    if not polys:
        return set(), adv * scale
    xs = [p[0] for poly in polys for p in poly]
    if align_left:
        # Start the ink on a pixel edge, so a glyph whose outline begins
        # part-way into a pixel does not lose its left or right edge.
        left = min(xs)
        polys = [[(x - left, y) for x, y in poly] for poly in polys]
        xs = [x - left for x in xs]
    ys = [p[1] for poly in polys for p in poly]
    ink = set()
    for y in range(int(min(ys)) - 1, int(max(ys)) + 2):
        for x in range(int(min(xs)) - 1, int(max(xs)) + 2):
            hit = sum(_inside(polys, x + (i + 0.5) / samples, y + (j + 0.5) / samples)
                      for i in range(samples) for j in range(samples))
            if hit >= threshold * samples * samples:
                ink.add((x, y))
    return ink, adv * scale
