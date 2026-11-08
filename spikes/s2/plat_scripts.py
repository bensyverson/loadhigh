"""Spike S2: the platformer's three key scripts and their pokes (3,600 ticks each).

Each script is a key log made once by a closed-loop run of the interpreter
(open-loop keys, or a small bot reading the interpreter's state), then replayed
open-loop on both sides, as programs.pong_rally is. No script ever holds Left
with Right or Up with Down (gbcli masks opposing directions; S0 finding).
Pokes land before a tick's phase 1 on both sides; positions are raw px.

The level traps a hero at START (S7 D3: row 13's wall caps the jump at 9 px and
the spikes fill the floor), so the scripts poke the hero back into play, as
F1-F3 do with `set`. Every script ends with the same exit segment (ticks
3,000-3,599): coins poked to 7 and walker 0 to squashed, then the bot takes the
coin at row 15, column 8 (the 8th: the door opens), jumps through row 13's gap
and runs to the door: YOU WIN, Start, restart(), `goto Level`.

  plat-run   600-tick cycles of open-loop keys with pokes: left into the coin
             and the spikes, a run right at the floor walker with a full and a
             tapped jump, a drop onto row 4's one-way ledge and off it, a rise
             through it (F8's setup), a fall from feet on the ledge's top
             pixel row (one-way's edge), a coyote press on frame 6 or 7, a last
             run; lives are poked to 99 in cycles 0-3 and to 3 in cycle 4 (one
             death follows; plat-mash is the script that reaches GameOver).
  plat-exit  the exit bot in every cycle. Even cycles poke walker 0 squashed
             (its wait 30 and kill run); in odd cycles it is alive, and the bot
             tries to jump onto it from the ledge.
  plat-mash  an LCG mash of no keys, Right, Left, A, Right+A, Left+A, Start
             and B, 6 ticks a choice, with the hero poked onto the floor every
             600 ticks and lives to 3 at tick 2,900.
"""

import functools

TICKS = 3600
CYCLE = 600
EXIT_AT = 3000


def px(n):
    return int(n * 256)


def hero_to(x, y, vy=0):
    return [("actors.Hero[0].pos.x", px(x)), ("actors.Hero[0].pos.y", px(y)),
            ("actors.Hero[0].vel.x", 0), ("actors.Hero[0].vel.y", px(vy))]


def exit_cycle_pokes(t0, squash):
    """The exit segment's setup: the hero on the floor, 7 coins, the coin at row
    15, column 8 back in its cell (it may have been taken in this scene)."""
    return {t0 + 2: hero_to(72, 120) + [("vars.coins", 7), ("maps.level.r15c8", 4)] +
            ([("actors.Walker[0].squashed", 1)] if squash else [])}


_ledge = {}


def run_policy(m, t):
    """plat-run within one 600-tick cycle: fixed keys, except two bots. Ticks
    150-299: a floor bot runs between x 72 and 136 and makes a full jump at the
    floor walker when it comes within 36 px (a stomp, or a death). Ticks
    320-379: a ledge bot walks left off row 4's ledge and presses A on coyote
    frame 6 in even cycles (05: it jumps) and frame 7 in odd ones (it does not)."""
    r, c = t % CYCLE, t // CYCLE
    keys = set()
    if 320 <= r < 380:
        h = m.singles.get("Hero")
        if h is None or h.fields["dead"][0]:
            return keys
        st = _ledge.setdefault(c, {"off": None})
        if st["off"] is None:
            if h.fields["body.grounded"][0] or r < 330:
                return {"left"}
            st["off"] = t - 1                      # the step that left the ground was tick t - 1
        return {"a"} if t - st["off"] == (6 if c % 2 == 0 else 7) else set()
    if 150 <= r < 300:
        h, w = m.singles.get("Hero"), m.pools["walkers"][1] if m.scene_name == "Level" else None
        if h is None or h.fields["dead"][0]:
            return keys
        x = h.fields["pos.x"][0] / 256
        if (r // 50) % 2 == 0:
            keys.add("right" if x < 136 else "left")
        else:
            keys.add("left" if x > 72 else "right")
        if w is not None and not w.fields["squashed"][0] and h.fields["body.grounded"][0]:
            dx = w.fields["pos.x"][0] / 256 - x
            if abs(dx) < 36:
                keys = {"right" if dx > 0 else "left", "a"}
        elif not h.fields["body.grounded"][0] and h.fields["vel.y"][0] < 0:
            keys.add("a")
        return keys
    if 10 <= r < 40 or 470 <= r < 490:
        keys.add("left")
    if 360 <= r < 420 or 530 <= r < 570:
        keys.add("right")
    if 390 <= r < 420 or r in (540, 555):
        keys.add("a")
    if r in (590, 595):
        keys.add("start")
    return keys


def run_pokes():
    p = {}
    for c in range(EXIT_AT // CYCLE):
        t0 = CYCLE * c
        p[t0 + 2] = hero_to(72, 120) + [("vars.lives", 99 if c < 4 else 3)]
        p[t0 + 140] = hero_to(72, 120)
        p[t0 + 300] = hero_to(40, 4)               # F8: falls onto row 4's ledge (y 32)
        p[t0 + 450] = hero_to(40, 45, vy=-4)       # F8: rises through it
        # 05's one-way rule at its pixel edge: feet on pixel 32, row 4's top, before
        # the fall, so not clear of the row (`was_bottom < cell_start(r)` is false):
        # the hero falls through the ledge
        p[t0 + 500] = hero_to(40, 17)
        p[t0 + 520] = hero_to(72, 120)
    return p


def mash_pokes():
    p = {CYCLE * c + 2: hero_to(72, 120) for c in range(EXIT_AT // CYCLE)}
    p[2900] = [("vars.lives", 3)]
    return p


def exit_policy(m, k):
    """Take the 8th coin, climb through row 13's gap, run to the door, Start at YOU WIN."""
    r = k % CYCLE
    if m.scene_name == "GameOver":
        return {"start"} if r % 20 == 0 else set()
    if m.suspender is not None:                       # YOU WIN is up
        return {"start"} if r % 30 == 0 else set()
    h = m.singles.get("Hero")
    if r < 4 or h is None or h.fields["dead"][0]:
        return set()
    x, y = h.fields["pos.x"][0] / 256, h.fields["pos.y"][0] / 256
    grounded, rising = h.fields["body.grounded"][0], h.fields["vel.y"][0] < 0
    if m.vars["coins"][0] < 8:
        return {"left"}
    if y > 96:                                        # the lower floor: get under the gap, then jump
        if x < 84:
            return {"right"}
        return {"right", "a"} if grounded or rising else {"right"}
    w = m.pools["walkers"][0]
    if w is not None and not w.fields["squashed"][0] and grounded:
        if 0 < w.fields["pos.x"][0] / 256 - x < 40:   # jump onto it from the ledge: a stomp
            return {"right", "a"}
    return {"right", "a"} if not grounded and rising else {"right"}


def recorded(base, pokes):
    """A key log from one closed-loop interpreter run: base(machine, tick) -> keys
    before EXIT_AT, exit_policy from there."""
    import interp
    import programs
    log = []

    def ctrl(k):
        keys = set(exit_policy(m, k) if k >= EXIT_AT else base(m, k))
        assert not ({"left", "right"} <= keys or {"up", "down"} <= keys), "opposing directions"
        log.append(keys)
        return keys
    m = interp.Machine(programs.PROGRAMS["plat"], ctrl, pokes=pokes)
    for _ in range(TICKS):
        m.tick()
    return log


MASH = (13, [set(), {"right"}, {"left"}, {"a"}, {"right", "a"}, {"left", "a"}, {"start"}, {"b"}], 6)
POKES = {
    "plat-run": {**run_pokes(), **exit_cycle_pokes(EXIT_AT, True)},
    "plat-exit": {k: v for c in range(TICKS // CYCLE) for k, v in exit_cycle_pokes(CYCLE * c, c % 2 == 0).items()},
    "plat-mash": {**mash_pokes(), **exit_cycle_pokes(EXIT_AT, True)},
}


@functools.lru_cache(maxsize=None)
def log_of(name):
    if name == "plat-mash":
        import programs
        mash = programs.lcg_script(*MASH)
        return recorded(lambda m, k: mash(k), POKES[name])
    if name == "plat-run":
        return recorded(run_policy, POKES[name])
    return recorded(exit_policy, POKES[name])


def replay(name):
    def keys(t):
        log = log_of(name)
        return log[t] if t < len(log) else set()
    return keys


SCRIPTS = {name: replay(name) for name in POKES}
