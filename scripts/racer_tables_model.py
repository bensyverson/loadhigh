"""A model of std.racer's table arithmetic, to check ranges and the line_of inverse.

Integer `/` truncates toward zero and `>>` floors, as 04 section 6 says.
Run: python3 -B -I scripts/racer_tables_model.py
"""


def tdiv(a, b):
    q = abs(a) // abs(b)
    return q if (a < 0) == (b < 0) else -q


def sway_at(j):
    bend = j // 72 - 8
    far = 71 - j % 72
    return tdiv(-bend * far * far, 512)


def ahead_of(row):
    return 1024 // (row + 1) - 16


def roll_src(j):
    pitch = (j // 576 - 4) * 2
    phase = (j // 72) % 8
    y = 72 + j % 72
    top = 80 - pitch
    if y < top:
        return y + pitch, None
    row = tdiv((y - top) * 64, 64 + pitch)
    dark = ((ahead_of(row) + phase * 8) // 32) & 1
    return 80 + row + dark * 64, row


def line_of(row, tilt):
    p = tilt * 2
    return 80 - p + row + ((p * row) >> 6)


sw = [sway_at(j) for j in range(17 * 72)]
print("sway range", min(sw), max(sw))
rows = []
srcs = []
worst = 0
for j in range(9 * 8 * 72):
    src, row = roll_src(j)
    srcs.append(src)
    if row is not None:
        rows.append(row)
        tilt = j // 576 - 4
        y = 72 + j % 72
        worst = max(worst, abs(line_of(row, tilt) - y))
print("row range", min(rows), max(rows))
print("source row range", min(srcs), max(srcs))
print("worst |line_of(row) - line| over every hill and line", worst)
print("row_at", [(g, 1024 // (g + 16) - 1) for g in (0, 4, 9, 10, 26, 27, 69, 70, 255)])
for lo in (47, 23, 11):
    gs = [g for g in range(256) if 1024 // (g + 16) - 1 >= lo]
    print("rows >=", lo, "are gaps 0 ..", max(gs))
print("line_of extremes", [(t, line_of(0, t), line_of(63, t)) for t in (-4, 0, 4)])


def line_at(i):
    pitch = (i // 64 - 4) * 2
    row = i % 64
    return min(80 - pitch + (row * (64 + pitch) + 63) // 64, 143)


bad = 0
ys = []
for i in range(576):
    pitch = (i // 64 - 4) * 2
    y = line_at(i)
    ys.append(y)
    if y <= 143:
        shown = tdiv((y - (80 - pitch)) * 64, 64 + pitch)
        bad += shown < i % 64 and y < 143
print("LINE range", min(ys), max(ys), "entries whose line shows a farther row:", bad)
