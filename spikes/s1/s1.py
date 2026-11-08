#!/usr/bin/env python3
"""Spike S1 driver: builds the hand-lowered ROMs, runs Pong's tests P1-P7 on
gbcli, and measures the scheduler walk at 5 (Pong), 11 and 64 trails.

    python3 spikes/s1/s1.py all WORKDIR

WORKDIR holds the ROMs, .sym files and gbcli sessions. gbcli build writes its
object files under spikes/s1/build/obj/ whatever --out says; delete it after.
"""
import json, os, subprocess, sys

HERE = os.path.dirname(os.path.abspath(__file__))
GBCLI = os.environ.get("GBCLI", "/Users/ben/git/gbcli/target/release/gbcli")
PAD0, PAD1, BALL0, SCN = 0xD010, 0xD024, 0xD040, 0xD000
RESULTS = []


def gbcli(work, *args, check=True):
    cmd = [GBCLI, *args, "--dir", work, "--json"]
    p = subprocess.run(cmd, capture_output=True, text=True)
    lines = [l for l in p.stdout.splitlines() if l.startswith("{")]
    if not lines and not check:
        return {}
    if not lines:
        raise SystemExit(f"gbcli gave no JSON: {' '.join(cmd)}\n{p.stdout}{p.stderr}")
    out = json.loads(lines[-1])
    if check and not out.get("ok"):
        raise SystemExit(f"gbcli failed: {' '.join(cmd)}\n{p.stdout}")
    return out


def build(work, name):
    p = subprocess.run([GBCLI, "build", ".", "--src", f"rom/{name}", "--include", "include",
                        "--include", "../s3/include", "--out", f"{work}/{name}.gb"],
                       cwd=HERE, capture_output=True, text=True)
    if p.returncode != 0:
        raise SystemExit(f"build {name} failed:\n{p.stdout}{p.stderr}")
    return f"{work}/{name}.gb"


class Sess:
    def __init__(self, work, rom, name):
        self.work, self.name = work, name
        gbcli(work, "sessions", "rm", name, check=False)
        gbcli(work, "run", rom, "--session", name, "--frames", "1")

    def run(self, *args):
        return gbcli(self.work, "run", "--session", self.name, *args)["result"]

    def ticks(self):
        return self.read("u16[wTicks]")[0]

    def read(self, *exprs):
        args = []
        for e in exprs:
            args += ["--read", e]
        r = gbcli(self.work, "run", "--session", self.name, "--frames", "0", *args, check=False)
        if not r.get("ok"):  # a zero-frame run may be refused; read instead
            r = gbcli(self.work, "read", *exprs, "--session", self.name)
        return [x["value"] for x in r["result"]["reads"]]

    def to_tick(self, n, *extra):
        return self.run("--until", f"u16[wTicks] == {n}", "--frames", "2000", *extra)

    def tick(self, k, *extra):
        return self.to_tick(self.ticks() + k, *extra)


def check(name, ok, detail):
    RESULTS.append((name, ok, detail))
    print(f"{'PASS' if ok else 'FAIL'} {name}: {detail}", flush=True)


def s8(v):
    return v - 256 if v >= 128 else v


def px_int(lo, hi):
    v = lo | hi << 8
    return v - 65536 if v >= 32768 else v


def poke(addr, *bs):
    return ["--poke", f"${addr:04X}=" + ",".join(f"${b:02X}" for b in bs)]


def text_at(s, addr, n):
    return "".join(chr(c) for c in s.read(*[f"[${addr + i:04X}]" for i in range(n)]))


def enter_play(work, rom, name):
    s = Sess(work, rom, name)
    s.to_tick(5)
    s.run("--frames", "6", "--keys", "START@1 -START@4")
    s.tick(3)
    return s


def pong(work):
    rom = build(work, "pong")
    # P1: the title shows PONG; Start reaches Play within 1 frame (tick).
    s = Sess(work, rom, "s1-p1")
    s.to_tick(5)
    title = text_at(s, 0x9800 + 32 * 6 + 8, 4)
    t0 = s.ticks()
    s.run("--frames", "6", "--keys", "START@1 -START@4")
    t1 = s.ticks()
    check("P1", title == "PONG" and s.read("[wScene]")[0] == 1,
          f"row 6 reads {title!r}; Play at tick {t1} after Start pressed at tick {t0}")
    # P2: holding Up for 200 frames leaves paddles[0]'s top at y 8.
    s = enter_play(work, rom, "s1-p2")
    s.run("--frames", "200", "--keys", "UP@0")
    y = px_int(*s.read(f"[${PAD0 + 6:04X}]", f"[${PAD0 + 7:04X}]"))
    check("P2", y == 8, f"paddles[0].pos.y = {y}")
    # P3: a served ball rests 60 frames, then moves 1 px a frame.
    s = Sess(work, rom, "s1-p3")
    s.to_tick(5)
    s.run("--until", "[wScene] == 1", "--frames", "60", "--keys", "START@1")
    tp = s.ticks()                          # Play's first tick runs next
    s.to_tick(tp + 2, "--keys", "-START@0")
    x0 = s.read(f"[${BALL0 + 3:04X}]")[0]
    xs = []
    for k in range(57, 64):
        s.to_tick(tp + 2 + k)
        xs.append(s.read(f"[${BALL0 + 3:04X}]")[0])
    rest = xs[0] == x0
    moved = [i for i, x in enumerate(xs) if x != x0]
    steps = [abs(xs[i + 1] - xs[i]) for i in range(len(xs) - 1) if xs[i] != x0]
    check("P3", rest and moved and moved[0] <= 3 and all(d == 1 for d in steps),
          f"x0 {x0}; x at ticks +57..+63 after spawn: {xs}")
    # P4: a ball at y 8 moving up has vy +1 next tick, and bloop plays.
    s = enter_play(work, rom, "s1-p4")
    s.tick(0, *poke(BALL0 + 5, 0, 8, 0), *poke(BALL0 + 15, 0xFF, 1))
    s.tick(1)
    vy, sfx = s.read(f"[${BALL0 + 15:04X}]", "[wSfxReq]")
    check("P4", s8(vy) == 1 and sfx == 2, f"vy {s8(vy)}, sfx requested {sfx} (2 = bloop)")
    # P5: after the 4th rally hit |vx| is 2, after the 12th 3, never more.
    s = enter_play(work, rom, "s1-p5")
    got = []
    for hits, vx in ((3, 0xFF), (11, 0xFE), (15, 0xFD)):
        py = s.read(f"[${PAD0 + 6:04X}]")[0]
        s.tick(0, *poke(BALL0 + 2, 0, 14, 0, 0, py + 8, 0), *poke(BALL0 + 14, vx, 1, 1, hits))
        s.tick(1)
        got.append(abs(s8(s.read(f"[${BALL0 + 14:04X}]")[0])))
    check("P5", got == [2, 3, 3], f"|vx| after hits 4, 12, 16: {got}")
    # P6: the ball exiting left scores for the CPU and serves toward the player.
    # The script must be past `wait 60` for its `wait until` to see the exit
    # (P6/P7 as transcribed poke at tick 2, inside the wait: see the finding).
    s = enter_play(work, rom, "s1-p6")
    s.run("--until", f"[${BALL0 + 16:04X}] == 1", "--frames", "100")
    s.tick(0, *poke(BALL0 + 2, 0, 0xF9, 0xFF, 0, 72, 0), *poke(BALL0 + 14, 0xFF, 1, 1))
    s.tick(2)
    p2, loser = s.read("[wP2]", "[wLoser]")
    served = None
    for k in range(1, 63):
        s.tick(1)
        mv, vx = s.read(f"[${BALL0 + 16:04X}]", f"[${BALL0 + 14:04X}]")
        if mv and s8(vx) == -1:
            served = k
            break
    check("P6", p2 == 1 and loser == 0 and served is not None,
          f"p2 {p2}, loser {loser}, served moving with vx -1 after {served} more ticks")
    # P7: the player's fifth point shows YOU WIN; Start shows the title.
    s = enter_play(work, rom, "s1-p7")
    s.run("--until", f"[${BALL0 + 16:04X}] == 1", "--frames", "100")
    p1addr = sym(work, "pong", "wP1")
    s.tick(0, *poke(p1addr, 4), *poke(BALL0 + 2, 0, 159, 0, 0, 72, 0), *poke(BALL0 + 14, 1, 1, 1))
    s.tick(4)
    win = text_at(s, 0x9800 + 32 * 8 + 6, 7)
    ta = s.ticks()
    s.run("--frames", "6", "--keys", "START@1 -START@4")
    title = text_at(s, 0x9800 + 32 * 6 + 8, 4)
    while title != "PONG" and s.ticks() - ta < 8:
        s.tick(1)
        title = text_at(s, 0x9800 + 32 * 6 + 8, 4)
    tb = s.ticks()
    check("P7", win == "YOU WIN" and title == "PONG" and tb - ta <= 8,
          f"row 8 {win!r}; Start at tick {ta}, row 6 {title!r} at tick {tb}")
    # Scheduler walk during play (5 trails), 600 ticks with keys.
    s = enter_play(work, rom, "s1-pmeasure")
    s.run("--frames", "600", "--keys", "UP@0 -UP@100 DOWN@150 -DOWN@400")
    m = gbcli(work, "measure", "SchedBegin..SchedEnd", "--session", "s1-pmeasure",
              "--iterations", "60")["result"]["measure"]["m"]
    ov = s.read("[wOverflow]", "[wScene]", "u16[wTicks]", "u16[wTearUnallowed]")
    print("PONG measure SchedBegin..SchedEnd (with bodies):", m, "state", ov, flush=True)
    RESULTS.append(("pong_sched", True, m))


def sym(work, rom, name):
    with open(f"{work}/{rom}.sym") as f:
        for line in f:
            parts = line.split()
            if len(parts) == 2 and parts[1] == name:
                return int(parts[0].split(":")[1], 16)
    raise KeyError(name)


def sched(work, name):
    rom = build(work, name)
    s = Sess(work, rom, f"s1-{name}")
    s.run("--frames", "600", "--keys", "A@0 -A@5 RIGHT@100 -RIGHT@300")
    out = {}
    for span in ("SchedBegin..SchedEnd",):
        try:
            out[span] = gbcli(work, "measure", span, "--session", f"s1-{name}",
                              "--iterations", "60")["result"]["measure"]["m"]
        except SystemExit as e:
            out[span] = str(e)[:200]
    out["state"] = s.read("u16[wTicks]", "[wOverflow]")
    print(name, json.dumps(out), flush=True)
    RESULTS.append((name, True, out))


if __name__ == "__main__":
    what, work = sys.argv[1], os.path.abspath(sys.argv[2])
    os.makedirs(work, exist_ok=True)
    if what in ("pong", "all"):
        pong(work)
    if what in ("sched", "all"):
        for n in (sys.argv[3].split(",") if len(sys.argv) > 3 else ["plat11", "syn64"]):
            sched(work, n)
