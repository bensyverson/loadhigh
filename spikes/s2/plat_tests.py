#!/usr/bin/env python3
"""Spike S1's open criterion, the platformer half: spikes/s4/platformer.ldh's
tests F1-F8 (as now placed), run on S2's interpreter and on S7's base plat
ROM on gbcli, from one transcription of each test.

  python3 -I -B spikes/s2/plat_tests.py WORKDIR

Lives in spikes/s2/ rather than spikes/s1/ because it drives S2's interpreter
and reads the ROM through S2's layout (layout/plat.json); the ROM is S7's
lowering, built as plat_oracle.py builds it. Each test is written once against
a Side (the interpreter, or one `gbcli serve` session), as 07 ▸ `ldh test`
defines the statements:

  press b        one tick with b held (the press), released after
  hold b for N   N ticks with b held, released after
  hold b until c within N
                 b held, a tick at a time, until c holds after a tick (fails
                 after N); b stays held until `release b`, which is what F4's
                 `release right` after it implies
  tick N         N ticks with whatever is held
  set p = e      a poke of the compared state at the current tick boundary
  expect c       c at the current boundary
  expect within N: c
                 c at the current boundary, else after each of up to N ticks

`in Level` starts at power-on (Level is the start scene). Gaps the tests hit,
read here as follows on both sides: F6's tile test is PG-1's
`props_at(level, 19, 11).exit` (the cell holds `door_open`, the only exit
tile); `shown(s)` (G12) is the text drawn and on screen: on the ROM, the BG
map's tiles at `center(s, 8)`'s cells hold s (S7's tiles are ASCII codes); on
the interpreter, a `text` of s was issued and the display backlog is empty.
"""

import json
import os
import sys

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(1, os.path.join(os.path.dirname(HERE), "s0"))
import compare as C  # noqa: E402
import interp  # noqa: E402
import oracle  # noqa: E402
import plat_oracle  # noqa: E402
import programs  # noqa: E402

PX = 256
H = "actors.Hero[0]."
W0, W1 = "actors.Walker[0].", "actors.Walker[1]."


class Fail(Exception):
    pass


class InterpSide:
    name = "interpreter"

    def __init__(self, _test):
        self.held = set()
        self.m = interp.Machine(programs.PROGRAMS["plat"], lambda t: self.held)

    def tick(self, held):
        self.held = set(held)
        self.m.tick()

    def get(self, path):
        rec = oracle.flatten(self.m.record())
        if path not in rec:
            raise Fail(f"{path} is not live")
        return rec[path]

    def poke(self, path, raw):
        self.m.poke(path, raw)

    def door_exit(self):
        return self.m.props_at("level", 19, 11).store["exit"][0] == 1

    def shown(self, s):
        drawn = any(t == s for _, t in self.m.writes)
        return drawn and not self.m.vqueue

    def close(self):
        pass


class RomSide:
    name = "rom"

    def __init__(self, test):
        with open(os.path.join(HERE, "layout", "plat.json")) as f:
            lay = json.load(f)
        self.syms = oracle.symbols(ROM)
        self.fields = {p: (s["type"], oracle.address(s["address"], self.syms))
                       for p, s in lay.items() if not p.startswith(("$", "_"))}
        self.live = {o: oracle.address(a, self.syms) for o, a in lay["$live"].items()}
        self.gb = C.Gb("s1-plat-" + test.lower(), ROM, WORK)
        self.gb("run", until=lay["$ready"], frames=600)
        self.k, self.held = 0, set()

    def tick(self, held):
        held = set(held)
        toks = [f"{oracle.KEYNAME[b]}@0" for b in sorted(held - self.held)] + \
               [f"-{oracle.KEYNAME[b]}@0" for b in sorted(self.held - held)]
        args = {"until": f"u16[{self.fields['ticks'][1]}] == {self.k + 1}", "frames": 10}
        if toks:
            args["keys"] = toks
        self.gb("run", **args)
        self.k, self.held = self.k + 1, held

    def read(self, *exprs):
        return [int(x["value"]) for x in self.gb("read", reads=list(exprs))["reads"]]

    def get(self, path):
        m = oracle.OWNER.match(path)
        if m:
            kind = self.read(f"[{self.live[m.group(1)]}]")[0]
            if kind == 0 or kind & 0x80:
                raise Fail(f"{path} is not live")
        ty, a = self.fields[path]
        w = 1 if ty.startswith("enum:") else oracle.WIDTH[ty]
        return oracle.decode(ty, self.read(*[f"[{a + i}]" for i in range(w)]))

    def poke(self, path, raw):
        ty, a = self.fields[path]
        w = 1 if ty.startswith("enum:") else oracle.WIDTH[ty]
        self.gb("write", writes=[{"kind": "poke", "target": f"${a:04X}", "bytes": oracle.encode(ty, w, raw)}])

    def door_exit(self):
        return self.get("maps.level.r11c19") == 6        # door_open: the only tile with `exit`

    def shown(self, s):
        col = (20 - len(s)) // 2
        tiles = self.read(*[f"[${0x9800 + 32 * 8 + col + i:04X}]" for i in range(len(s))])
        return "".join(map(chr, tiles)) == s

    def close(self):
        self.gb.close()


class T:
    """One test's statements on one side."""

    def __init__(self, side):
        self.s, self.held, self.log = side, set(), []

    def get(self, path):
        return self.s.get(path)

    def tick(self, n=1):
        for _ in range(n):
            self.s.tick(self.held)

    def poke(self, path, raw):
        """`set path = e`, e as the field's raw value."""
        self.s.poke(path, raw)

    def press(self, b):
        self.held.add(b)
        self.tick()
        self.held.discard(b)

    def hold_for(self, b, n):
        self.held.add(b)
        self.tick(n)
        self.held.discard(b)

    def hold_until(self, b, cond, within, what):
        self.held.add(b)
        for _ in range(within):
            self.tick()
            if cond():
                return
        raise Fail(f"hold {b} until {what}: not within {within}")

    def release(self, b):
        self.held.discard(b)

    def expect(self, ok, what):
        self.log.append(what)
        if not ok:
            raise Fail(f"expect {what}")

    def expect_within(self, n, cond, what):
        self.log.append(f"within {n}: {what}")
        if cond():
            return 0
        for i in range(n):
            self.tick()
            if cond():
                return i + 1
        raise Fail(f"expect within {n}: {what}")


def pos(t, who, x, y):
    t.poke(who + "pos.x", x * PX)
    t.poke(who + "pos.y", y * PX)


def vel(t, x, y):
    t.poke(H + "vel.x", int(x * PX))
    t.poke(H + "vel.y", int(y * PX))


def F1(t):
    t.tick(2)
    t.poke(W0 + "squashed", 1)
    t.poke(W1 + "squashed", 1)
    pos(t, H, 72, 120)
    t.hold_for("right", 12)
    vx = t.get(H + "vel.x")
    t.expect(vx == 1.5 * PX, f"Hero.vel.x == 1.5 after 12 (got {vx / PX})")
    t.hold_for("right", 30)
    vx = t.get(H + "vel.x")
    t.expect(vx == 1.5 * PX, f"Hero.vel.x == 1.5 after 42 (got {vx / PX})")


def F2(t):
    t.tick(2)
    pos(t, H, 76, 120)
    y0 = t.get(H + "pos.y")
    t.hold_until("a", lambda: t.get(H + "vel.y") >= 0, 30, "Hero.vel.y >= 0")
    rise = (y0 - t.get(H + "pos.y")) / PX
    t.expect(rise == 34, f"y0 - Hero.pos.y == 34 (got {rise})")


def F3(t):
    t.tick(2)
    pos(t, H, 76, 120)
    y0 = t.get(H + "pos.y")
    t.press("a")
    t.expect_within(30, lambda: t.get(H + "vel.y") >= 0, "Hero.vel.y >= 0")
    rise = (y0 - t.get(H + "pos.y")) / PX
    t.expect(rise < 34, f"y0 - Hero.pos.y < 34 (got {rise})")


def F4(t):
    pos(t, H, 24, 88)
    t.hold_until("right", lambda: not t.get(H + "body.grounded"), 120, "!Hero.body.grounded")
    t.release("right")
    t.tick(4)
    t.press("a")
    t.expect_within(2, lambda: t.get(H + "vel.y") < 0, "Hero.vel.y < 0 (a press on the 5th frame jumps)")
    pos(t, H, 24, 88)
    vel(t, 0, 0)
    t.tick(2)
    t.hold_until("right", lambda: not t.get(H + "body.grounded"), 120, "!Hero.body.grounded")
    t.release("right")
    t.tick(6)
    t.press("a")
    vy = t.get(H + "vel.y")
    t.expect(vy >= 0, f"Hero.vel.y >= 0 (a press on the 7th frame does not jump; got {vy / PX})")


def F5(t):
    t.tick(2)
    pos(t, W0, 64, 120)
    pos(t, H, 64, 98)
    vel(t, 0, 2)
    t.expect_within(4, lambda: t.get(W0 + "squashed") and t.get(H + "vel.y") < 0,
                    "walkers[0].squashed && Hero.vel.y < 0")
    pos(t, W1, 40, 120)
    pos(t, H, 26, 120)
    t.hold_for("right", 8)
    t.expect_within(8, lambda: t.get(H + "dead"), "Hero.dead")


def F6(t):
    t.tick(2)
    t.poke("vars.coins", 7)
    pos(t, H, 64, 112)
    t.expect_within(4, lambda: t.get("vars.coins") == 8, "coins == 8")
    t.expect(t.s.door_exit(), "props_at(level, 19, 11).exit (PG-1)")
    pos(t, H, 144, 88)
    t.expect_within(4, lambda: t.s.shown("YOU WIN"), 'shown("YOU WIN")')


def F7(t):
    t.tick(2)
    t.poke("vars.lives", 1)
    pos(t, H, 48, 120)
    n = t.expect_within(120, lambda: t.s.shown("GAME OVER"), 'shown("GAME OVER")')
    t.log.append(f"GAME OVER shown after {n} ticks")


def F8(t):
    t.tick(2)
    pos(t, H, 40, 4)
    vel(t, 0, 0)
    t.expect_within(30, lambda: t.get(H + "body.grounded") and t.get(H + "pos.y") == 16 * PX,
                    "Hero.body.grounded && Hero.pos.y == 16")
    pos(t, H, 40, 45)
    vel(t, 0, -4)
    t.expect_within(16, lambda: t.get(H + "pos.y") + 16 * PX < 32 * PX, "Hero.pos.y + 16 < 32")


def X1(t):
    """Not a corpus test: 04 §5 says `suspend others` freezes every other
    handler in the scene, `on hit` included. F6's win, then walker 0 poked onto
    the frozen hero: no `on hit` may run while YOU WIN is up."""
    t.tick(2)
    t.poke("vars.coins", 7)
    pos(t, H, 64, 112)
    t.expect_within(4, lambda: t.get("vars.coins") == 8, "coins == 8")
    pos(t, H, 144, 88)
    t.expect_within(4, lambda: t.s.shown("YOU WIN"), 'shown("YOU WIN")')
    pos(t, W0, 144, 88)
    t.poke(W0 + "squashed", 0)
    t.tick(2)
    k = t.get(H + "killed")
    t.expect(not k, f"Hero.killed stays false under suspend others (got {k})")


TESTS = [F1, F2, F3, F4, F5, F6, F7, F8]
EXTRA = [X1]
WORK = ROM = None


def run(test, side_cls):
    side = side_cls(test.__name__)
    t = T(side)
    try:
        test(t)
        return True, "; ".join(t.log)
    except Fail as e:
        return False, str(e)
    finally:
        side.close()


def main():
    global WORK, ROM
    WORK = os.path.abspath(sys.argv[1])
    os.makedirs(os.path.join(WORK, ".gbcli"), exist_ok=True)
    ROM = plat_oracle.build(WORK)
    results = {}
    for test in TESTS:
        for side in (InterpSide, RomSide):
            ok, detail = run(test, side)
            results[(test.__name__, side.name)] = ok
            print(f"{'PASS' if ok else 'FAIL'} {test.__name__} on the {side.name}: {detail}", flush=True)
    agree = all(results[(t.__name__, "interpreter")] == results[(t.__name__, "rom")] for t in TESTS)
    print(f"interpreter {sum(v for (n, s), v in results.items() if s == 'interpreter')}/8, "
          f"rom {sum(v for (n, s), v in results.items() if s == 'rom')}/8, sides agree on every test: {agree}")
    for test in EXTRA:                     # reported, not part of the criterion's count
        for side in (InterpSide, RomSide):
            ok, detail = run(test, side)
            print(f"{'PASS' if ok else 'FAIL'} {test.__name__} (extra) on the {side.name}: {detail}", flush=True)
    sys.exit(0 if all(results.values()) else 1)


if __name__ == "__main__":
    main()
