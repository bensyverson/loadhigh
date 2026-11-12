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
("emit", event), ("play", sfx), ("text", what), ("call", proc), ("for", name,
pool, body).
`if(c, a, b)` in an expression is `if c { a } else { b }`.

The platformer (plat_program.py) adds its own statement forms, listed there;
its key scripts and pokes are plat_scripts.py's, registered at the end.
"""

import copy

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
            {"on": ("press", "a"), "body": [("set", "a", "+%=", "1"), ("emit", "ping"), ("set", "a", "+%=", "10")]},
            {"on": ("every",), "body": [("set", "snap", "=", "b")]},
            {"on": ("event", "ping"), "body": [
                ("set", "b", "=", "a"), ("wait", 3), ("set", "b", "+%=", "100"), ("set", "n", "+=", "1")]},
        ],
        "main": [("loop", [("yield",)])]}},
}

# Spike S0's program, spikes/s0/s0.ldh, statement for statement; each statement's
# last element is its source line ("@Ln"), which the trace's `at` and `wrote` carry.
# An `if` always has its else list, so the tag never reads as one.
S0 = {
    "start": "Play", "lines": True,
    "display": {"B": 170, "E": 5, "H": 8},     # 06 ▸ The target seam: the profile's B, E, H
    "vars": [("misses", "u8", 0)],
    "procs": {},
    "actors": {
        "Paddle": {"size": (8, 24), "fields": [], "main": None, "handlers": [
            {"on": ("every",), "body": [
                ("if", "held.up && pos.y > 8", [("set", "pos.y", "-=", "2", "@L8")], [], "@L8"),
                ("if", "held.down && pos.y < 120", [("set", "pos.y", "+=", "2", "@L9")], [], "@L9"),
            ]},
        ]},
        "Ball": {"size": (8, 8), "main": None, "fields": [("vx", "i8", -1), ("vy", "i8", 1)], "handlers": [
            {"on": ("hit", "Paddle", "p"), "body": [
                ("set", "vx", "=", "3", "@L15"), ("wait", 8, "@L15"), ("set", "vx", "=", "2", "@L15")]},
            {"on": ("every",), "body": [
                ("set", "pos.x", "+=", "vx", "@L17"),
                ("set", "pos.y", "+=", "vy", "@L18"),
                ("if", "pos.y <= 8 || pos.y >= 136", [("set", "vy", "=", "-vy", "@L19")], [], "@L19"),
                ("if", "pos.x >= 152", [("set", "vx", "=", "-2", "@L20")], [], "@L20"),
            ]},
        ]},
    },
    "scenes": {"Play": {"handlers": [], "main": [
        ("spawn", "Paddle", {"pos": ("8", "64")}, None, None, "@L24"),
        ("spawn", "Ball", {"pos": ("80", "72")}, None, "b", "@L25"),
        ("loop", [
            ("text", "MISS {misses}", "@L27"),
            ("until", "b.pos.x < 0", "@L28"),
            ("set", "misses", "+=", "1", "@L29"),
            ("setpos", "b", "80", "72", "@L30"),
            ("set", "b.vx", "=", "-1", "@L31"),
            ("rand", "r", "0", "1", "@L32"),
            ("set", "b.vy", "=", "if(r == 0, -1, 1)", "@L33"),
        ], "@L26"),
    ]}},
}

# Rulings ▸ Fourteenth round 9 (04's order questions, R13), as LoadHigh:
#
#   var b: u8 = 0  (and c, d, e)         var seen: u8 = 0
#   scene W {                            var idsum: u8 = 0
#     on press a { emit ping }           var victim: u8 = 0
#     main { spawn Early; spawn Late;    scene F {
#            loop { yield } }              on press a { victim = 2 }
#   }                                      main { spawn Mortal(id: 1) in ms (and 2, 4);
#   actor Early {                                 spawn Counter; loop { yield } }
#     on press b { emit pong }           }
#     on back { e += 1; wait 2; e += 1 } actor Mortal { id: u8
#   }                                      every frame { if id == victim { kill } } }
#   actor Late {                         actor Counter {
#     on ping { b += 1; wait 2; b += 1 }   every frame { seen = 0; idsum = 0
#     on ping { c += 1; yield; c += 1 }      for k in ms { seen += 1; idsum += k.id } }
#     on pong { d += 1; wait 3; d += 1 } }
#     on press start { emit back }
#   }
#
# r13-wait: a wait entered through an emit counts from the next tick, whether
# the walk reaches the waiting record later in the tick (ping from the scene,
# pong from Early, both into Late) or has passed it (back, from Late into Early).
# r13-for: `for k in ms` skips a slot killed earlier in the same tick.
R13_WAIT = {
    "start": "W", "procs": {},
    "vars": [("b", "u8", 0), ("c", "u8", 0), ("d", "u8", 0), ("e", "u8", 0)],
    "actors": {
        "Early": {"size": (8, 8), "fields": [], "main": None, "handlers": [
            {"on": ("press", "b"), "body": [("emit", "pong")]},
            {"on": ("event", "back"), "body": [("set", "e", "+=", "1"), ("wait", 2), ("set", "e", "+=", "1")]},
        ]},
        "Late": {"size": (8, 8), "fields": [], "main": None, "handlers": [
            {"on": ("event", "ping"), "body": [("set", "b", "+=", "1"), ("wait", 2), ("set", "b", "+=", "1")]},
            {"on": ("event", "ping"), "body": [("set", "c", "+=", "1"), ("yield",), ("set", "c", "+=", "1")]},
            {"on": ("event", "pong"), "body": [("set", "d", "+=", "1"), ("wait", 3), ("set", "d", "+=", "1")]},
            {"on": ("press", "start"), "body": [("emit", "back")]},
        ]},
    },
    "scenes": {"W": {
        "handlers": [{"on": ("press", "a"), "body": [("emit", "ping")]}],
        "main": [("spawn", "Early", {}, None, None), ("spawn", "Late", {}, None, None),
                 ("loop", [("yield",)])]}},
}

R13_FOR = {
    "start": "F", "procs": {},
    "vars": [("seen", "u8", 0), ("idsum", "u8", 0), ("victim", "u8", 0)],
    "pools": {"ms": ("Mortal", 3)},
    "actors": {
        "Mortal": {"size": (8, 8), "fields": [("id", "u8", 0)], "main": None, "handlers": [
            {"on": ("every",), "body": [("if", "id == victim", [("kill",)])]},
        ]},
        "Counter": {"size": (8, 8), "fields": [], "main": None, "handlers": [
            {"on": ("every",), "body": [
                ("set", "seen", "=", "0"), ("set", "idsum", "=", "0"),
                ("for", "k", "ms", [("set", "seen", "+=", "1"), ("set", "idsum", "+=", "k.id")]),
            ]},
        ]},
    },
    "scenes": {"F": {
        "handlers": [{"on": ("press", "a"), "body": [("set", "victim", "=", "2")]}],
        "main": [("spawn", "Mortal", {"id": "1"}, "ms", None), ("spawn", "Mortal", {"id": "2"}, "ms", None),
                 ("spawn", "Mortal", {"id": "4"}, "ms", None), ("spawn", "Counter", {}, None, None),
                 ("loop", [("yield",)])]}},
}

# Rulings ▸ Fifteenth round 1 (open question 7): a slot killed this tick stops
# running for the rest of the tick; the walk skips it as `for` does. As LoadHigh:
#
#   var after: u8 = 0      var late: u8 = 0      actor Mortal { id: u8
#   var mains: u8 = 0      var victim: u8 = 0      on doom { if id == 4 { kill } }
#   scene K {                                      every frame { if id == victim { kill } }
#     every frame { after = 0; mains = 0 }         every frame { after += id }
#     on press a { victim = 2 }                    every frame { if id == late { kill } }
#     on press b { emit doom }                     main { loop { mains += 1; yield } }
#     on press start { late = 1 }                }
#     main { spawn Mortal(id: 1) in ms (and 2, 4); loop { yield } }
#   }
#
# r13-walk: at 5 Mortal 2 kills itself in its second handler, so neither its
# third handler nor its script runs; at 10 the scene's emit kills Mortal 4, so
# its whole turn is skipped; at 15 Mortal 1 kills itself in its last handler,
# so its script does not run.
R13_WALK = {
    "start": "K", "procs": {},
    "vars": [("after", "u8", 0), ("mains", "u8", 0), ("victim", "u8", 0), ("late", "u8", 0)],
    "pools": {"ms": ("Mortal", 3)},
    "actors": {
        "Mortal": {"size": (8, 8), "fields": [("id", "u8", 0)],
                   "main": [("loop", [("set", "mains", "+=", "1"), ("yield",)])], "handlers": [
            {"on": ("event", "doom"), "body": [("if", "id == 4", [("kill",)])]},
            {"on": ("every",), "body": [("if", "id == victim", [("kill",)])]},
            {"on": ("every",), "body": [("set", "after", "+=", "id")]},
            {"on": ("every",), "body": [("if", "id == late", [("kill",)])]},
        ]},
    },
    "scenes": {"K": {
        "handlers": [{"on": ("every",), "body": [("set", "after", "=", "0"), ("set", "mains", "=", "0")]},
                     {"on": ("press", "a"), "body": [("set", "victim", "=", "2")]},
                     {"on": ("press", "b"), "body": [("emit", "doom")]},
                     {"on": ("press", "start"), "body": [("set", "late", "=", "1")]}],
        "main": [("spawn", "Mortal", {"id": "1"}, "ms", None), ("spawn", "Mortal", {"id": "2"}, "ms", None),
                 ("spawn", "Mortal", {"id": "4"}, "ms", None), ("loop", [("yield",)])]}},
}

# Rulings ▸ Nineteenth round 1 and 2 (open questions 10 and 11): a suspension
# starts and ends at the statement, and an `emit` does not enter a frozen
# owner's handler. As LoadHigh:
#
#   var pre, mb, ma, post, pt, s, pg: u8 = 0
#   scene S { on press b { emit ping }
#             main { spawn Pre; spawn Mid; spawn Post; loop { yield } } }
#   actor Pre  { every frame { pre +%= 1 }  on ping { pg +%= 1 } }
#   actor Mid  { every frame { mb +%= 1 }
#                on press a { suspend others { s += 1; emit ping; wait 3; emit ping; s += 1 } }
#                every frame { ma +%= 1 } }
#   actor Post { every frame { post +%= 1 }  on ping { pg +%= 10 }
#                main { loop { wait 2; pt +%= 1 } } }
#
# r19-susp: A at 5 suspends from Mid's statement, so Mid's later handler and
# Post are frozen in tick 5 itself; the body ends in Mid's turn at 8, so Mid's
# later handler and Post run in tick 8, while Pre and Mid's first handler,
# before the issuer, stay frozen; neither emit in the body enters anything;
# B at 12, unsuspended, enters both `on ping`s.
R19_SUSP = {
    "start": "S", "procs": {},
    "vars": [("pre", "u8", 0), ("mb", "u8", 0), ("ma", "u8", 0), ("post", "u8", 0),
             ("pt", "u8", 0), ("s", "u8", 0), ("pg", "u8", 0)],
    "actors": {
        "Pre": {"size": (8, 8), "fields": [], "main": None, "handlers": [
            {"on": ("every",), "body": [("set", "pre", "+%=", "1")]},
            {"on": ("event", "ping"), "body": [("set", "pg", "+%=", "1")]},
        ]},
        "Mid": {"size": (8, 8), "fields": [], "main": None, "handlers": [
            {"on": ("every",), "body": [("set", "mb", "+%=", "1")]},
            {"on": ("press", "a"), "body": [("suspend", [
                ("set", "s", "+=", "1"), ("emit", "ping"), ("wait", 3), ("emit", "ping"),
                ("set", "s", "+=", "1")])]},
            {"on": ("every",), "body": [("set", "ma", "+%=", "1")]},
        ]},
        "Post": {"size": (8, 8), "fields": [],
                 "main": [("loop", [("wait", 2), ("set", "pt", "+%=", "1")])], "handlers": [
            {"on": ("every",), "body": [("set", "post", "+%=", "1")]},
            {"on": ("event", "ping"), "body": [("set", "pg", "+%=", "10")]},
        ]},
    },
    "scenes": {"S": {
        "handlers": [{"on": ("press", "b"), "body": [("emit", "ping")]}],
        "main": [("spawn", "Pre", {}, None, None), ("spawn", "Mid", {}, None, None),
                 ("spawn", "Post", {}, None, None), ("loop", [("yield",)])]}},
}

# Rulings ▸ Nineteenth round 3 (open question 12): nothing enters a slot killed
# this tick, and a pair with such a slot fires neither side's `on hit`. As
# LoadHigh:
#
#   var victim, hv, pinged, hits: u8 = 0
#   scene K { every frame { hits = 0 }  on press a { victim = 2 }  on press b { hv = 1 }
#             main { spawn Mortal(id: 1) in ms (and 2, 4); spawn Caller at (100, 100);
#                    loop { yield } } }
#   actor Mortal { id: u8
#     every frame { if id == victim { kill } }
#     on ping { pinged += id }
#     on hit Mortal as o { hits += id; if id == hv { kill } } }
#   actor Caller { on press a { emit ping } }
#
# r19-kill: the Mortals overlap (all at (0, 0), 8 by 8), so every pair hits
# every tick. A at 5: Mortal 2 kills itself in phase 3, then Caller's emit
# skips it and phase 4 skips both its pairs. B at 10: Mortal 1 kills itself in
# its own `on hit`, so its partner's side of that pair does not fire.
R19_KILL = {
    "start": "K", "procs": {},
    "vars": [("victim", "u8", 0), ("hv", "u8", 0), ("pinged", "u8", 0), ("hits", "u8", 0)],
    "pools": {"ms": ("Mortal", 3)},
    "actors": {
        "Mortal": {"size": (8, 8), "fields": [("id", "u8", 0)], "main": None, "handlers": [
            {"on": ("every",), "body": [("if", "id == victim", [("kill",)])]},
            {"on": ("event", "ping"), "body": [("set", "pinged", "+=", "id")]},
            {"on": ("hit", "Mortal", "o"), "body": [("set", "hits", "+=", "id"),
                                                    ("if", "id == hv", [("kill",)])]},
        ]},
        "Caller": {"size": (8, 8), "fields": [], "main": None, "handlers": [
            {"on": ("press", "a"), "body": [("emit", "ping")]},
        ]},
    },
    "scenes": {"K": {
        "handlers": [{"on": ("every",), "body": [("set", "hits", "=", "0")]},
                     {"on": ("press", "a"), "body": [("set", "victim", "=", "2")]},
                     {"on": ("press", "b"), "body": [("set", "hv", "=", "1")]}],
        "main": [("spawn", "Mortal", {"id": "1"}, "ms", None), ("spawn", "Mortal", {"id": "2"}, "ms", None),
                 ("spawn", "Mortal", {"id": "4"}, "ms", None),
                 ("spawn", "Caller", {"pos": ("100", "100")}, None, None),
                 ("loop", [("yield",)])]}},
}

# Rulings ▸ Nineteenth round 4 (open question 13): a `wait press` entered by an
# `emit` waits for a press in a later tick, wherever its record lies; `wait
# until` is unchanged. As LoadHigh:
#
#   var g, u, e, flag: u8 = 0
#   scene P { on press a { emit go; flag = 1 }
#             main { spawn Early; spawn Late; loop { yield } } }
#   actor Early { on back { e += 1; wait press b; e += 1 } }
#   actor Late  { on go { g += 1; wait press a; g += 1 }
#                 on go { u += 1; wait until flag == 1; u += 1; flag = 0 }
#                 on press b { emit back } }
#
# r19-press: A at 5 enters both `on go`s ahead of Late's turn: the `wait press
# a` does not see tick 5's press and resumes on A at 8; the `wait until`,
# false at entry and made true by the scene before Late's turn, resumes in
# tick 5. B at 15 enters Early's `on back` behind the walk, which resumes on B
# at 18 (both rules agree there).
R19_PRESS = {
    "start": "P", "procs": {},
    "vars": [("g", "u8", 0), ("u", "u8", 0), ("e", "u8", 0), ("flag", "u8", 0)],
    "actors": {
        "Early": {"size": (8, 8), "fields": [], "main": None, "handlers": [
            {"on": ("event", "back"), "body": [("set", "e", "+=", "1"), ("press", "b"), ("set", "e", "+=", "1")]},
        ]},
        "Late": {"size": (8, 8), "fields": [], "main": None, "handlers": [
            {"on": ("event", "go"), "body": [("set", "g", "+=", "1"), ("press", "a"), ("set", "g", "+=", "1")]},
            {"on": ("event", "go"), "body": [("set", "u", "+=", "1"), ("until", "flag == 1"),
                                             ("set", "u", "+=", "1"), ("set", "flag", "=", "0")]},
            {"on": ("press", "b"), "body": [("emit", "back")]},
        ]},
    },
    "scenes": {"P": {
        "handlers": [{"on": ("press", "a"), "body": [("emit", "go"), ("set", "flag", "=", "1")]}],
        "main": [("spawn", "Early", {}, None, None), ("spawn", "Late", {}, None, None),
                 ("loop", [("yield",)])]}},
}

# Errata 6 (review of f27ec7f): a record an `emit` enters ahead of the walk,
# frozen at its turn in the same tick by a suspension the emitter then
# reaches. 04 §3: that turn neither counts the wait nor resumes it; 04 §5: a
# frozen trail neither runs nor counts; so freezing it changes nothing. As
# LoadHigh:
#
#   var gy, gw, gp, c: u8 = 0
#   scene F { on press a { emit go; suspend others { yield } }
#             main { spawn Late; loop { yield } } }
#   actor Late { every frame { c +%= 1 }
#                on go { yield; gy += 1 }
#                on go { wait 2; gw += 1 }
#                on go { wait press b; gp += 1 } }
#
# r19-freeze: A at 5 enters the three `on go`s ahead of Late's turn, then
# suspends, so Late is frozen at 5; the body's yield ends the suspension in
# the scene's turn at 6. The yield resumes at 6, the wait 2 at 7, and the
# `wait press b` on B at 6, as if the frozen turn were not there. Again with
# A at 12 and B at 14: 13, 14 and 14.
R19_FREEZE = {
    "start": "F", "procs": {},
    "vars": [("gy", "u8", 0), ("gw", "u8", 0), ("gp", "u8", 0), ("c", "u8", 0)],
    "actors": {
        "Late": {"size": (8, 8), "fields": [], "main": None, "handlers": [
            {"on": ("every",), "body": [("set", "c", "+%=", "1")]},
            {"on": ("event", "go"), "body": [("yield",), ("set", "gy", "+=", "1")]},
            {"on": ("event", "go"), "body": [("wait", 2), ("set", "gw", "+=", "1")]},
            {"on": ("event", "go"), "body": [("press", "b"), ("set", "gp", "+=", "1")]},
        ]},
    },
    "scenes": {"F": {
        "handlers": [{"on": ("press", "a"), "body": [("emit", "go"), ("suspend", [("yield",)])]}],
        "main": [("spawn", "Late", {}, None, None), ("loop", [("yield",)])]}},
}

# Errata 7 (review of 27f487b): a pooled kind whose one handler either
# suspends others (the leader) or yields (a follower), entered in both slots
# by the scene's emit, ahead of the walk. As LoadHigh:
#
#   var gy, sus: u8 = 0
#   pool ws: W[2]
#   actor W { lead: bool
#     on go { if lead { suspend others { wait 3 }; sus += 1; lead = false }
#             else { yield; gy += 1 } } }
#   scene F { on press a { emit go }
#             main { spawn W(lead: false) in ws; spawn W(lead: true) in ws; loop { yield } } }
#
# r19-owner (the follower in slot 0, the leader in slot 1): A at 5 enters the
# follower (its yield) and then the leader, who suspends; the follower, before
# the issuer in the walk, is frozen from 5 through 8, so its entering turn is
# frozen and its yield resumes at its first turn after, 9 (04 §3, §5); the
# leader's body ends at 8. A at 14, with no leader left: both yield, 15.
# r19-self (the leader in slot 0): the leader suspends at its entry, so the
# emit's next entry, the same handler on slot 1, is into a frozen owner and is
# not made (rulings ▸ Nineteenth round 2): gy stays 0; A at 14: 15, both.
_W = {"size": (8, 8), "fields": [("lead", "bool", "false")], "main": None, "handlers": [
    {"on": ("event", "go"), "body": [
        ("if", "lead",
         [("suspend", [("wait", 3)]), ("set", "sus", "+=", "1"), ("set", "lead", "=", "false")],
         [("yield",), ("set", "gy", "+=", "1")])]}]}


def _r19_pool(first_lead):
    return {
        "start": "F", "procs": {},
        "vars": [("gy", "u8", 0), ("sus", "u8", 0)],
        "pools": {"ws": ("W", 2)},
        "actors": {"W": _W},
        "scenes": {"F": {
            "handlers": [{"on": ("press", "a"), "body": [("emit", "go")]}],
            "main": [("spawn", "W", {"lead": "true" if first_lead else "false"}, "ws", None),
                     ("spawn", "W", {"lead": "false" if first_lead else "true"}, "ws", None),
                     ("loop", [("yield",)])]}},
    }


R19_OWNER = _r19_pool(False)
R19_SELF = _r19_pool(True)

# Errata 8 (review of ad5cc02): kinds shared by a scene with a suspend site
# and a scene without one. K emits into J, whose record lies ahead (static);
# L, in scene A only, suspends others after K's turn, so A has a site and B
# has none. As LoadHigh:
#
#   var gy: u8 = 0; var by: u16 = 0
#   actor K { on press a { emit go } }
#   actor L { on press a { suspend others { yield } } }
#   actor J { on go { yield; gy += 1 } }
#   scene A { on press select { goto B }
#             main { spawn K; spawn L; spawn J; loop { yield } } }
#   scene B { x: u8 = 6; y: u16 = 0
#             every frame { by = y }
#             on press start { goto A }
#             main { spawn K; spawn J; loop { yield } } }
#
# r19-scenes: A at 3 in A enters J ahead (a raise) and L then freezes it at
# its turn, so the yield resumes at 4 as if that turn were not there. Select
# at 6: B from 7, its actors live from 8. A at 10 in B: K enters J, no site,
# the yield resumes at 11. Start at 13: A again, its actors live from 15; A
# at 17 as at 3, the yield at 18. B's `by` stays 0: nothing in B writes `y`.
R19_SCENES = {
    "start": "A", "procs": {},
    "vars": [("gy", "u8", 0), ("by", "u16", 0)],
    "actors": {
        "K": {"size": (8, 8), "fields": [], "main": None, "handlers": [
            {"on": ("press", "a"), "body": [("emit", "go")]}]},
        "L": {"size": (8, 8), "fields": [], "main": None, "handlers": [
            {"on": ("press", "a"), "body": [("suspend", [("yield",)])]}]},
        "J": {"size": (8, 8), "fields": [], "main": None, "handlers": [
            {"on": ("event", "go"), "body": [("yield",), ("set", "gy", "+=", "1")]}]},
    },
    "scenes": {
        "A": {"handlers": [{"on": ("press", "select"), "body": [("goto", "B")]}],
              "main": [("spawn", "K", {}, None, None), ("spawn", "L", {}, None, None),
                       ("spawn", "J", {}, None, None), ("loop", [("yield",)])]},
        "B": {"fields": [("x", "u8", 6), ("y", "u16", 0)],
              "handlers": [{"on": ("every",), "body": [("set", "by", "=", "y")]},
                           {"on": ("press", "start"), "body": [("goto", "A")]}],
              "main": [("spawn", "K", {}, None, None), ("spawn", "J", {}, None, None),
                       ("loop", [("yield",)])]}},
}


def _r19_scenes_with(actors=None, a=None, b=None):
    """R19_SCENES with actors added and scene A's or B's parts replaced:
    the cases of patterns.md Errata 9 (review of ad74542)."""
    p = copy.deepcopy(R19_SCENES)
    p["actors"].update(actors or {})
    for name, parts in (("A", a), ("B", b)):
        p["scenes"][name].update(parts or {})
    return p


# Errata 9's cases, each R19_SCENES with one thing added.
#
# r19-vec: scene B also has `on go { y += 1 }`, a handler only B's dispatch
# enters, so a ROM whose B ran A's dispatch would leave `by` at 0. A at 10
# in B: y is 1 at 10, after B's `every frame` has run, so `by` is 1 from 11.
R19_VEC = _r19_scenes_with(b={"handlers": R19_SCENES["scenes"]["B"]["handlers"] + [
    {"on": ("event", "go"), "body": [("set", "y", "+=", "1")]}]})
# r19-m: kind M, declared after J and living in B only, has
# `on press b { emit go }`. J lies behind M in the walk, so M's entry is not
# raised, while K's in the same scene is. Select at 3 (B from 4, its actors
# live from 5); B at 7: J's yield resumes at 8; A at 11: at 12.
_M_B_MAIN = {"main": [("spawn", "K", {}, None, None), ("spawn", "J", {}, None, None),
                      ("spawn", "M", {}, None, None), ("loop", [("yield",)])]}
R19_M = _r19_scenes_with(
    actors={"M": {"size": (8, 8), "fields": [], "main": None, "handlers": [
        {"on": ("press", "b"), "body": [("emit", "go")]}]}},
    b=_M_B_MAIN)
# r19-nest: as r19-m, but M emits `ping`, and scene B's `on ping { emit go }`
# makes the entry into J. The inner emit is in scene code, which lies ahead of
# J, but it runs inside M's emit, at M's turn, behind J: no raise. The same
# ticks as r19-m.
R19_NEST = _r19_scenes_with(
    actors={"M": {"size": (8, 8), "fields": [], "main": None, "handlers": [
        {"on": ("press", "b"), "body": [("emit", "ping")]}]}},
    b={**_M_B_MAIN, "handlers": R19_SCENES["scenes"]["B"]["handlers"] + [
        {"on": ("event", "ping"), "body": [("emit", "go")]}]})
# r19-hit: in scene A, kind H (declared after J) has
# `on hit J when arm == 1 { arm = 0; emit go }`, and A's `on press b` sets
# `arm`. Every actor is 8x8 at (0, 0), so H overlaps J in every tick's phase
# 4, where the emit enters J after the walk: no raise. B at 3: J's yield
# resumes at 4. B and Select at 8: H enters J in phase 4 of the tick whose
# phase 5 goes to B. Start at 11: A from 12, its actors live from 13. A at
# 15: K enters J ahead, L freezes it, and the yield resumes at 16.
R19_HIT = _r19_scenes_with(
    actors={"H": {"size": (8, 8), "fields": [], "main": None, "handlers": [
        {"on": ("hit", "J", "j"), "when": "arm == 1",
         "body": [("set", "arm", "=", "0"), ("emit", "go")]}]}},
    a={"handlers": R19_SCENES["scenes"]["A"]["handlers"] + [
        {"on": ("press", "b"), "body": [("set", "arm", "=", "1")]}],
       "main": [("spawn", "K", {}, None, None), ("spawn", "L", {}, None, None),
                ("spawn", "J", {}, None, None), ("spawn", "H", {}, None, None),
                ("loop", [("yield",)])]})
R19_HIT["vars"] = R19_SCENES["vars"] + [("arm", "u8", 0)]
# r19-start (Errata 10, review of 2d6cf0d): scene B gains
# `on press b { emit go }` and `on go { yield; gy += 1 }`, and its main
# emits `go` in its first block, which the scene change runs in phase 5,
# before the next tick's walk: the scene's `on go` is entered ahead of every
# turn, so its yield resumes in B's first tick. r19-start: Select at 3 (B's
# first block at 3's phase 5, its yield at 4); B at 8; A at 12. r19-start2:
# K emits in A at 1 first, so a position left from A would be K's.
R19_START = _r19_scenes_with(b={
    "handlers": R19_SCENES["scenes"]["B"]["handlers"] + [
        {"on": ("press", "b"), "body": [("emit", "go")]},
        {"on": ("event", "go"), "body": [("yield",), ("set", "gy", "+=", "1")]}],
    "main": [("spawn", "K", {}, None, None), ("spawn", "J", {}, None, None),
             ("emit", "go"), ("loop", [("yield",)])]})

import plat_program  # noqa: E402  (the platformer's level scene, spikes/s4/platformer.ldh)

PROGRAMS = {"pong": PONG, "das": DAS, "event": EVENT, "s0": S0, "plat": plat_program.PLAT,
            "r13-wait": R13_WAIT, "r13-for": R13_FOR, "r13-walk": R13_WALK,
            "r19-susp": R19_SUSP, "r19-kill": R19_KILL, "r19-press": R19_PRESS,
            "r19-freeze": R19_FREEZE, "r19-owner": R19_OWNER, "r19-self": R19_SELF,
            "r19-scenes": R19_SCENES, "r19-vec": R19_VEC, "r19-m": R19_M, "r19-nest": R19_NEST,
            "r19-hit": R19_HIT, "r19-start": R19_START,
            **plat_program.calibrations()}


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
    key log made once by a closed-loop run of the interpreter in the design
    configuration (the defaults, which S1's ROM runs since its rand was fixed),
    then replayed open-loop on both sides. Long rallies reach the speed-ups."""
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
        m = interp.Machine(PONG, ctrl)
        for _ in range(3600):
            m.tick()
        _rally.extend(log)
    return _rally[t] if t < len(_rally) else set()


_s0_track = []


def s0_track(t):
    """S0: the keys of a player who keeps the paddle's center on the ball's
    for ticks 0-299 and 420-599 and holds the paddle away from it, pressing the
    side the ball is not on, in between (so the ball is missed): a key log made
    once by a closed-loop interpreter run, replayed open-loop on both sides, as
    pong-rally is."""
    if not _s0_track:
        import interp
        log = []

        def ctrl(k):
            keys = set()
            ball, pad = m.singles.get("Ball"), m.singles.get("Paddle")
            if ball is not None and pad is not None and ball.live and 300 <= k < 420:
                keys = {"down"} if ball.fields["pos.y"][0] < 72 * 256 else {"up"}
            elif ball is not None and pad is not None and ball.live:
                d = (ball.fields["pos.y"][0] + 4 * 256) - (pad.fields["pos.y"][0] + 12 * 256)
                keys = {"up"} if d < -2 * 256 else {"down"} if d > 2 * 256 else set()
            log.append(keys)
            return keys
        m = interp.Machine(S0, ctrl)
        for _ in range(600):
            m.tick()
        _s0_track.extend(log)
    return _s0_track[t] if t < len(_s0_track) else set()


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
    # S0 (spikes/s0/): no keys; a tracking player (s0_track); a mash that
    # includes both directions at once and the buttons the program ignores
    "s0-idle": lambda t: set(),
    "s0-track": s0_track,
    "s0-mash": lcg_script(11, [set(), {"up"}, {"down"}, {"up", "down"}, {"a"}, {"start", "up"}], 6),
    # S0, added after the pre-registered run (finding ▸ Up and Down at once): the
    # same mash with no opposing directions, since gbcli never latches Up with Down
    "s0-mash2": lcg_script(11, [set(), {"up"}, {"down"}, {"down", "a"}, {"a"}, {"start", "up"}], 6),
    # the order cases
    "das": lambda t: {"right"} if 5 <= t < 45 or t == 60 or 70 <= t < 91 else set(),
    "event": lambda t: {"a"} if t in (5, 7, 20, 21, 30) else set(),
    # Fourteenth round 9: ping at 5, pong at 20, back at 40; the kill at 5
    "r13-wait": lambda t: {"a"} if t == 5 else {"b"} if t == 20 else {"start"} if t == 40 else set(),
    "r13-for": lambda t: {"a"} if t == 5 else set(),
    # Fifteenth round 1: self-kills at 5 and 15, the kill through an emit at 10
    "r13-walk": lambda t: {"a"} if t == 5 else {"b"} if t == 10 else {"start"} if t == 15 else set(),
    # Nineteenth round: the suspension at 5 (ends at 8) and the emit at 12;
    # the kills at 5 and 10; the wait presses' A at 5 and 8, B at 15 and 18
    "r19-susp": lambda t: {"a"} if t == 5 else {"b"} if t == 12 else set(),
    "r19-kill": lambda t: {"a"} if t == 5 else {"b"} if t == 10 else set(),
    "r19-press": lambda t: {"a"} if t in (5, 8) else {"b"} if t in (15, 18) else set(),
    # Errata 6: emit and suspend at 5 and 12; the wait presses' B at 6 and 14
    "r19-freeze": lambda t: {"a"} if t in (5, 12) else {"b"} if t in (6, 14) else set(),
    # Errata 7: the emit into the pool at 5 (a leader suspends) and at 14 (none)
    "r19-owner": lambda t: {"a"} if t in (5, 14) else set(),
    "r19-self": lambda t: {"a"} if t in (5, 14) else set(),
    "r19-scenes": lambda t: {"a"} if t in (3, 10, 17) else {"select"} if t == 6 else
                            {"start"} if t == 13 else set(),
    # Errata 9 (review of ad74542). r19-sw, on r19-scenes: A and Select at 3,
    # so the goto lands while L's suspension is set; Start at 8, back to A
    # (live from 10); A at 12, where K must enter J and L freeze it.
    "r19-sw": lambda t: {"a", "select"} if t == 3 else {"start"} if t == 8 else
                        {"a"} if t == 12 else set(),
    "r19-vec": lambda t: {"a"} if t in (3, 10, 17) else {"select"} if t == 6 else
                         {"start"} if t == 13 else set(),
    "r19-m": lambda t: {"select"} if t == 3 else {"b"} if t == 7 else {"a"} if t == 11 else set(),
    "r19-nest": lambda t: {"select"} if t == 3 else {"b"} if t == 7 else {"a"} if t == 11 else set(),
    "r19-hit": lambda t: {"b"} if t == 3 else {"b", "select"} if t == 8 else {"start"} if t == 11 else
                         {"a"} if t == 15 else set(),
    # Errata 10 (review of 2d6cf0d): r19-start2 runs on r19-start's program
    "r19-start": lambda t: {"select"} if t == 3 else {"b"} if t == 8 else {"a"} if t == 12 else set(),
    "r19-start2": lambda t: {"a"} if t == 1 else {"select"} if t == 3 else {"b"} if t == 8 else set(),
}

# The platformer's three scripts and their pokes (plat_scripts.py's docstring).
import plat_scripts  # noqa: E402
SCRIPTS.update(plat_scripts.SCRIPTS)
POKES.update(plat_scripts.POKES)
