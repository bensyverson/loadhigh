"""Spike S2: the hand-built ASTs the interpreter runs, and the key scripts.

pong is spikes/s4/pong.ldh's program (its tests excluded), statement for
statement. das and event are the order cases of 10 ▸ S2, as LoadHigh:

    scene Das {                         scene Ev {
      x: u8 = 0                           a: u8 = 0
      seen: u8 = 0                        b: u8 = 0
      on press right {                    snap: u8 = 0
        x += 1                            n: u8 = 0
        wait 16                           on press a { a += 1; emit ping; a += 10 }
        while held.right max 255 {        every frame { snap = b }
          x += 1                          on ping { b = a; wait 3; b += 100; n += 1 }
          wait 6                          loop { yield }
        }                               }
      }
      every frame { seen = x }
      loop { yield }
    }

Statement forms: ("set", name, op, expr), ("setpos", obj, x, y), ("let", name,
expr), ("if", cond, then[, else]), ("loop", body), ("while", cond, max, body),
("wait", n), ("yield",), ("until", cond), ("press", button), ("spawn", kind,
{field: expr}, pool, let_name), ("rand", name, a, b), ("goto", scene),
("emit", event), ("play", sfx), ("text", what), ("call", proc).
`if(c, a, b)` in an expression is `if c { a } else { b }`.
"""

PONG = {
    "start": "Title",
    "enums": {"Side": ["player", "cpu"]},
    "vars": [("p1", "u8", 0), ("p2", "u8", 0), ("loser", "Side", "Side.player")],
    "pools": {"paddles": ("Paddle", 2)},
    "procs": {"show_scores": [("text", "P1 {p1}   CPU {p2}")]},
    "actors": {
        "Paddle": {"size": (8, 24), "fields": [("cpu", "bool", "false")], "main": None, "handlers": [
            {"on": ("every",), "body": [
                ("if", "cpu", [
                    ("if", "Ball.alive", [
                        ("let", "d", "Ball.pos.y + 4 - (pos.y + 12)"),
                        ("if", "d > 4", [("set", "pos.y", "+=", "1")]),
                        ("if", "d < -4", [("set", "pos.y", "-=", "1")]),
                    ]),
                ], [
                    ("if", "held.up", [("set", "pos.y", "-=", "2")]),
                    ("if", "held.down", [("set", "pos.y", "+=", "2")]),
                ]),
                ("set", "pos.y", "=", "clamp(pos.y, 8, 120)"),
            ]},
        ]},
        "Ball": {"size": (8, 8), "main": None,
                 "fields": [("vx", "i8", 1), ("vy", "i8", 1), ("moving", "bool", "false"), ("hits", "u8", 0)],
                 "handlers": [
                     {"on": ("hit", "Paddle", "p"), "when": "moving", "body": [
                         ("if", "(vx < 0) == (p.pos.x < pos.x)", [
                             ("set", "vx", "=", "-vx"),
                             ("set", "hits", "+=", "1"),
                             ("if", "hits % 4 == 0 && abs(vx) < 3", [("set", "vx", "+=", "sign(vx)")]),
                             ("play", "blip"),
                         ]),
                     ]},
                     {"on": ("every",), "when": "moving", "body": [
                         ("set", "pos.x", "+=", "vx"),
                         ("set", "pos.y", "+=", "vy"),
                         ("if", "pos.y <= 8 && vy < 0 || pos.y >= 136 && vy > 0", [
                             ("set", "vy", "=", "-vy"), ("play", "bloop")]),
                     ]},
                 ]},
    },
    "scenes": {
        "Play": {"handlers": [], "main": [
            ("spawn", "Paddle", {"pos": ("8", "64")}, "paddles", None),
            ("spawn", "Paddle", {"pos": ("144", "64"), "cpu": "true"}, "paddles", None),
            ("spawn", "Ball", {"pos": ("76", "72")}, None, "b"),
            ("call", "show_scores"),
            ("loop", [
                ("setpos", "b", "76", "72"),
                ("set", "b.hits", "=", "0"),
                ("set", "b.moving", "=", "false"),
                ("set", "b.vx", "=", "if(loser == Side.player, -1, 1)"),
                ("rand", "r", "0", "1"),
                ("set", "b.vy", "=", "if(r == 0, -1, 1)"),
                ("wait", 60),
                ("set", "b.moving", "=", "true"),
                ("until", "b.pos.x <= -8 || b.pos.x >= 160"),
                ("if", "b.pos.x < 0", [("set", "p2", "+=", "1"), ("set", "loser", "=", "Side.player")],
                 [("set", "p1", "+=", "1"), ("set", "loser", "=", "Side.cpu")]),
                ("play", "point"),
                ("call", "show_scores"),
                ("if", "p1 == 5 || p2 == 5", [("goto", "Result")]),
            ]),
        ]},
        "Result": {"handlers": [], "main": [
            ("text", "YOU WIN / CPU WINS"), ("press", "start"), ("goto", "Title")]},
        "Title": {"handlers": [], "main": [
            ("text", "PONG"), ("text", "PRESS START"), ("press", "start"),
            ("set", "p1", "=", "0"), ("set", "p2", "=", "0"), ("set", "loser", "=", "Side.player"),
            ("goto", "Play")]},
    },
}

DAS = {
    "start": "Das", "actors": {}, "procs": {},
    "scenes": {"Das": {
        "fields": [("x", "u8", 0), ("seen", "u8", 0)],
        "handlers": [
            {"on": ("press", "right"), "body": [
                ("set", "x", "+=", "1"), ("wait", 16),
                ("while", "held.right", 255, [("set", "x", "+=", "1"), ("wait", 6)])]},
            {"on": ("every",), "body": [("set", "seen", "=", "x")]},
        ],
        "main": [("loop", [("yield",)])]}},
}

EVENT = {
    "start": "Ev", "actors": {}, "procs": {},
    "scenes": {"Ev": {
        "fields": [("a", "u8", 0), ("b", "u8", 0), ("snap", "u8", 0), ("n", "u8", 0)],
        "handlers": [
            {"on": ("press", "a"), "body": [("set", "a", "+=", "1"), ("emit", "ping"), ("set", "a", "+=", "10")]},
            {"on": ("every",), "body": [("set", "snap", "=", "b")]},
            {"on": ("event", "ping"), "body": [
                ("set", "b", "=", "a"), ("wait", 3), ("set", "b", "+=", "100"), ("set", "n", "+=", "1")]},
        ],
        "main": [("loop", [("yield",)])]}},
}

PROGRAMS = {"pong": PONG, "das": DAS, "event": EVENT}


def lcg_script(seed, choices, hold):
    """A deterministic 'mash': a new choice every `hold` ticks from an LCG."""
    memo = {}

    def f(t):
        k = t // hold
        if k not in memo:
            x = (seed * 1103515245 + k * 12345 + 1) & 0x7FFFFFFF
            x = (x * 1103515245 + 12345) & 0x7FFFFFFF
            memo[k] = choices[(x >> 16) % len(choices)]
        return memo[k]
    return f


def pong_score(t):
    c = t % 600
    keys = {"start"} if c in (30, 260) else set()
    if 40 <= c < 230:
        keys |= {"up"} if (c // 20) % 2 else {"down"}
    return keys


_rally = []


def pong_rally(t):
    """The keys of a player who tracks the ball for 900 ticks of every 1,200
    and then lets go (so the CPU scores), with Start at 30 of every 600: a
    key log made once by a closed-loop run of the interpreter in S1's
    configuration (--order spawn --rng s1-lfsr, the one the ROM matches), then
    replayed open-loop on both sides. Long rallies reach the speed-ups."""
    if not _rally:
        import interp
        log = []

        def ctrl(k):
            keys = {"start"} if k % 600 == 30 else set()
            ball = m.singles.get("Ball")
            if m.scene_name == "Play" and ball is not None and ball.live and k % 1200 < 900:
                pad = m.pools["paddles"][0]
                d = (ball.fields["pos.y"][0] + 4 * 256) - (pad.fields["pos.y"][0] + 12 * 256)
                keys |= {"up"} if d < -2 * 256 else {"down"} if d > 2 * 256 else set()
            log.append(keys)
            return keys
        m = interp.Machine(PONG, ctrl, order="spawn", rng="s1-lfsr")
        for _ in range(3600):
            m.tick()
        _rally.extend(log)
    return _rally[t] if t < len(_rally) else set()


def px(n):
    return n * 256


# Pokes, applied before the tick's phase 1 on both sides (a test's `poke`),
# as {tick: [(field path, raw value)]}. pong-score's land after the serve,
# while the main script is in `wait until` (S1 D9: P6/P7 as first transcribed
# poked inside `wait 60`, where the reset that follows undoes them).
P6 = [("actors.Ball[0].pos.x", px(-7)), ("actors.Ball[0].pos.y", px(72)),
      ("actors.Ball[0].vx", -1), ("actors.Ball[0].vy", 1), ("actors.Ball[0].moving", 1)]
P7 = [("vars.p1", 4), ("actors.Ball[0].pos.x", px(159)), ("actors.Ball[0].pos.y", px(72)),
      ("actors.Ball[0].vx", 1), ("actors.Ball[0].vy", 1), ("actors.Ball[0].moving", 1)]
POKES = {"pong-score": {**{600 * c + 120: P6 for c in range(6)},
                        **{600 * c + 220: P7 for c in range(6)}}}

SCRIPTS = {
    # Pong: start taps reach Play and leave Result; the CPU plays an idle player
    "pong-idle": lambda t: {"start"} if t % 300 == 30 else set(),
    # the player sweeps up and down; a start tap every 600 ticks
    "pong-track": lambda t: ({"start"} if t % 600 == 30 else set()) | ({"up"} if (t // 40) % 2 else {"down"}),
    "pong-mash": lcg_script(7, [set(), {"up"}, {"down"}, {"start"}, {"up", "start"}, {"down", "a"}], 8),
    # the P6/P7 cases after the serve, by pokes (POKES), each 600-tick cycle:
    # Start into Play, the player sweeps both ways, the CPU's point (P6), the
    # player's fifth (P7), YOU WIN, Start back to the title
    "pong-score": pong_score,
    "pong-rally": pong_rally,
    # the order cases
    "das": lambda t: {"right"} if 5 <= t < 45 or t == 60 or 70 <= t < 91 else set(),
    "event": lambda t: {"a"} if t in (5, 7, 20, 21, 30) else set(),
}
