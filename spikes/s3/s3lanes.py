"""The interpreter's drain model for the lanes runs (rom/b6_*; 04 §7, Revision 3).

One drain per tick (tick-locked): the visible lane from its head, then the
double lane with what is left of B, each stopping before the first item that
does not fit. Charges: an entry `length + E`, a group header H, a flip F; a
lane's header is appended only when the lane has an entry that tick. The
traffic mirrors include/b3_double.inc with B3_HUD and HUD_TEXT.

The model gives, per tick, what the interpreter would show and read: the
background writes whose flip the tick's drain executed, the HUD value that
landed, and `pending` at the tick's publication (true from a flip's commit
until the drain that shows it).
"""

B, E, H, F = 170, 5, 8, 11     # B is per model; 156 is part 10's formula with the lane switch
HUD_COLS, HUD_BASE = 4, 11      # window row 0: columns 0..3 written, the rest tile 11


def redraw(t):
    """(kind, rect) for tick t's double-lane writes: kind 'A'/'B' or None."""
    c, cyc = t & 31, t >> 5
    if 8 <= c <= 10:
        return "A", (0, 6 + (cyc & 1))
    if 11 <= c <= 13:
        return "B", (12, 8 + (cyc & 1))
    return None, None


def lanes_records(t):
    vis = [("G", H), ("V", HUD_COLS + E, 9 + (t & 1))]
    dbl = []
    kind, _ = redraw(t)
    if kind:
        dbl = [("G", H)] + [("D", 20 + E)] * 6
        if (t & 31) in (10, 13):
            dbl += [("F", F, t)] + [("T", 20 + E)] * 18
    return vis, dbl


class Model:
    def __init__(self, ticks, B=B):
        vq, dq = [], []
        self.bg = {}        # drain tick -> [(row, col, [tiles])]
        self.hud = {}       # tick -> HUD value shown from that tick's drain on
        self.pending = {}   # tick -> pending at its Publish
        self.flips = {}     # commit tick -> shown tick
        queued = shown = 0
        hud = HUD_BASE
        for t in range(ticks):
            vis, dbl = lanes_records(t)
            vq += vis
            dq += dbl
            queued += sum(1 for r in dbl if r[0] == "F")
            self.pending[t] = queued != shown
            left = B
            for q in (vq, dq):
                while q and q[0][1] <= left:
                    rec = q.pop(0)
                    left -= rec[1]
                    if rec[0] == "V":
                        hud = rec[2]
                    elif rec[0] == "F":
                        shown += 1
                        commit = rec[2]
                        self.flips[commit] = t
                        col, v = redraw(commit)[1]
                        # the flip shows the whole redraw: its three groups
                        self.bg.setdefault(t, []).extend(
                            (r + 1, col, [v] * 20) for r in range(18))
            self.hud[t] = hud

    def writes(self, t):
        return self.bg.get(t, [])

    def hud_row(self, t):
        v = self.hud.get(t, HUD_BASE)
        return [v] * HUD_COLS + [HUD_BASE] * (20 - HUD_COLS)


MODELS = {b: Model(2048, b) for b in (170, 156)}   # B = 156: probe rom/p_b6_*_b156
