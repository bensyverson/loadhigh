"""Spike S2: the platformer's level scene as the interpreter's hand-built AST.

PLAT is spikes/s4/platformer.ldh (its tests excluded), statement for
statement, running std.platformer's bodies exactly as design part 05 ▸
std.platformer ▸ The bodies writes them, with PG-1's recommended `props_at`.
Statement tags: "@L<n>" is platformer.ldh's line n, "@K<n>" is
05-runtime-kernels.md's line n. Statement forms are programs.py's, plus
("pcall", call), ("return", expr | None), ("race", [branch, …]),
("suspend", body) and ("kill",); a proc is {"params": [(name, "in"|"inout",
type)], "ret": type, "body": […]}. `center(s, row)` is the `text` statement.

Two transcription choices, both forced by the corpus and stated in the finding:
- walker 0's legend cell (row 12, column 15) is inside row 13's wall, so it is
  placed at y 88, standing on row 13, as S7's ROM places it (S7 D3);
- `take_coin` takes `platformer.TileCell` and the door test is PG-1's
  `props_at(…).exit`, as the corpus now reads.
"""

ROWS = ["." * 20, "#" * 20,
        "#..................#",
        "#.o..............o.#",
        "#...====.....====..#",
        "#..................#",
        "#.......o..o.......#",
        "#......######......#",
        "#..................#",
        "#.o..............o.#",
        "#####..........#####",
        "#..................D",
        "#..o...........w...D",
        "#######......#######",
        "#..................#",
        "#@......o....w.....#",
        "#.....^^...........#",
        "#" * 20]
TILES = ["empty", "wall", "ledge", "spike", "coin", "door", "door_open"]
T = {n: i for i, n in enumerate(TILES)}
HERO_FRAMES = ["idle", "run1", "run2", "jump", "fall", "dead"]
WALKER_FRAMES = ["walk1", "walk2", "squashed"]

CONSTS = {**{f"level_tiles.{n}": i for n, i in T.items()},
          **{f"hero.{n}": i for i, n in enumerate(HERO_FRAMES)},
          **{f"walker.{n}": i for i, n in enumerate(WALKER_FRAMES)},
          "hero.run": 2, "walker.walk": 1}      # an anim's id: its first frame + 1

RECORDS = {
    "v2": [("x", "px", None), ("y", "px", None)],
    "vel2": [("x", "fx", None), ("y", "fx", None)],
    "Body": [("accel", "fx", None), ("decel", "fx", None), ("max_x", "fx", None),
             ("gravity", "fx", None), ("max_fall", "fx", None), ("jump", "fx", None),
             ("release", "fx", None), ("coyote", "u8", None), ("buffer", "u8", None),
             ("box_x", "u8", 2), ("box_y", "u8", 1), ("box_w", "u8", 12), ("box_h", "u8", 15)],
    "State": [("grounded", "bool", "false"), ("was_grounded", "bool", "false"),
              ("coyote_left", "u8", 0), ("buffer_left", "u8", 0), ("hurt", "bool", "false")],
    "TileCell": [("x", "u8", 0), ("y", "u8", 0)],
    "Hit": [("ground", "bool", "false"), ("exit", "bool", "false"),
            ("picked", "bool", "false"), ("pickup", "TileCell", None)],
    "TileProps": [("solid", "bool", "false"), ("oneway", "bool", "false"), ("hazard", "bool", "false"),
                  ("pickup", "bool", "false"), ("exit", "bool", "false")],
}


def P(*params):
    return [tuple(p.split()) for p in params]


KERNEL = {
    "control": {"params": P("vel inout vel2", "body inout State", "k in Body"), "body": [
        ("pcall", "accelerate(&vel, k)", "@K118"),
        ("pcall", "apply_gravity(&vel, k)", "@K119"),
        ("pcall", "try_jump(&vel, &body, k)", "@K120"),
    ]},
    "accelerate": {"params": P("vel inout vel2", "k in Body"), "body": [
        ("if", "held.right && !held.left", [
            ("set", "vel.x", "+=", "k.accel", "@K125"),
            ("if", "vel.x > k.max_x", [("set", "vel.x", "=", "k.max_x", "@K126")], [], "@K126"),
        ], [("if", "held.left && !held.right", [
            ("set", "vel.x", "-=", "k.accel", "@K128"),
            ("if", "vel.x < -k.max_x", [("set", "vel.x", "=", "-k.max_x", "@K129")], [], "@K129"),
        ], [("if", "vel.x > 0", [
            ("set", "vel.x", "-=", "k.decel", "@K131"),
            ("if", "vel.x < 0", [("set", "vel.x", "=", "0", "@K132")], [], "@K132"),
        ], [("if", "vel.x < 0", [
            ("set", "vel.x", "+=", "k.decel", "@K134"),
            ("if", "vel.x > 0", [("set", "vel.x", "=", "0", "@K135")], [], "@K135"),
        ], [], "@K133")], "@K130")], "@K127")], "@K124"),
    ]},
    "apply_gravity": {"params": P("vel inout vel2", "k in Body"), "body": [
        ("set", "vel.y", "+=", "k.gravity", "@K140"),
        ("if", "vel.y > k.max_fall", [("set", "vel.y", "=", "k.max_fall", "@K141")], [], "@K141"),
    ]},
    "try_jump": {"params": P("vel inout vel2", "body inout State", "k in Body"), "body": [
        ("let", "want", "pressed.a || body.buffer_left > 0", "@K145"),
        ("let", "can", "body.grounded || body.coyote_left > 0", "@K146"),
        ("if", "pressed.a", [("set", "body.buffer_left", "=", "k.buffer", "@K147")],
         [("if", "body.buffer_left > 0", [("set", "body.buffer_left", "-=", "1", "@K147")], [], "@K147")],
         "@K147"),
        ("if", "!body.grounded && body.coyote_left > 0",
         [("set", "body.coyote_left", "-=", "1", "@K148")], [], "@K148"),
        ("if", "want && can", [
            ("set", "vel.y", "=", "k.jump", "@K150"),
            ("set", "body.buffer_left", "=", "0", "@K151"),
            ("set", "body.coyote_left", "=", "0", "@K152"),
        ], [], "@K149"),
        ("if", "released.a && vel.y < k.release", [("set", "vel.y", "=", "k.release", "@K154")], [], "@K154"),
    ]},
    "step": {"params": P("pos inout v2", "vel inout vel2", "body inout State", "k in Body", "level in map"),
             "ret": "Hit", "body": [
        ("pcall", "move_x(&pos, &vel, k, level)", "@K162"),
        ("let", "landed", "move_y(&pos, &vel, k, level)", "@K163"),
        ("set", "body.was_grounded", "=", "body.grounded", "@K164"),
        ("set", "body.grounded", "=", "landed", "@K165"),
        ("if", "landed", [("set", "body.coyote_left", "=", "k.coyote", "@K166")], [], "@K166"),
        ("let", "hit", "touch(&body, pos, k, level)", "@K167"),
        ("set", "hit.ground", "=", "landed", "@K168"),
        ("return", "hit", "@K169"),
    ]},
    "move_x": {"params": P("pos inout v2", "vel inout vel2", "k in Body", "level in map"), "body": [
        ("if", "vel.x == 0", [("return", None, "@K173")], [], "@K173"),
        ("set", "pos.x", "+=", "vel.x", "@K174"),
        ("let", "r0", "cell_of(box_top(pos, k))", "@K175"),
        ("let", "r1", "cell_of(box_bottom(pos, k))", "@K176"),
        ("if", "vel.x > 0", [
            ("let", "edge", "box_right(pos, k)", "@K178"),
            ("let", "c", "cell_of(edge)", "@K179"),
            ("if", "col_blocks(level, c, r0, r1)", [
                ("set", "pos.x", "=", "ceil(pos.x) - (edge - cell_start(c) + 1)", "@K181"),
                ("set", "vel.x", "=", "0", "@K182"),
            ], [], "@K180"),
        ], [
            ("let", "edge", "box_left(pos, k)", "@K185"),
            ("let", "c", "cell_of(edge)", "@K186"),
            ("if", "col_blocks(level, c, r0, r1)", [
                ("set", "pos.x", "=", "floor(pos.x) + (cell_start(c + 1) - edge)", "@K188"),
                ("set", "vel.x", "=", "0", "@K189"),
            ], [], "@K187"),
        ], "@K177"),
    ]},
    "move_y": {"params": P("pos inout v2", "vel inout vel2", "k in Body", "level in map"), "ret": "bool", "body": [
        ("let", "was_bottom", "box_bottom(pos, k)", "@K195"),
        ("set", "pos.y", "+=", "vel.y", "@K196"),
        ("let", "c0", "cell_of(box_left(pos, k))", "@K197"),
        ("let", "c1", "cell_of(box_right(pos, k))", "@K198"),
        ("if", "vel.y > 0", [
            ("let", "edge", "box_bottom(pos, k)", "@K200"),
            ("let", "r", "cell_of(edge)", "@K201"),
            ("let", "from_above", "was_bottom < cell_start(r)", "@K202"),
            ("if", "row_blocks(level, r, c0, c1, from_above)", [
                ("set", "pos.y", "=", "ceil(pos.y) - (edge - cell_start(r) + 1)", "@K204"),
                ("set", "vel.y", "=", "0", "@K205"),
                ("return", "true", "@K206"),
            ], [], "@K203"),
        ], [("if", "vel.y < 0", [
            ("let", "edge", "box_top(pos, k)", "@K209"),
            ("let", "r", "cell_of(edge)", "@K210"),
            ("if", "row_blocks(level, r, c0, c1, false)", [
                ("set", "pos.y", "=", "floor(pos.y) + (cell_start(r + 1) - edge)", "@K212"),
                ("set", "vel.y", "=", "0", "@K213"),
            ], [], "@K211"),
        ], [], "@K208")], "@K199"),
        ("return", "false", "@K216"),
    ]},
    "touch": {"params": P("body inout State", "pos in v2", "k in Body", "level in map"), "ret": "Hit", "body": [
        ("let", "hit", "Hit()", "@K220"),
        ("let", "c0", "cell_of(box_left(pos, k))", "@K221"),
        ("let", "c1", "cell_of(box_right(pos, k))", "@K222"),
        ("let", "r1", "cell_of(box_bottom(pos, k))", "@K223"),
        ("let", "r", "cell_of(box_top(pos, k))", "@K224"),
        ("while", "r <= r1", 3, [
            ("pcall", "touch_row(&body, &hit, level, r, c0, c1)", "@K226"),
            ("set", "r", "+=", "1", "@K227"),
        ], "@K225"),
        ("return", "hit", "@K229"),
    ]},
    "touch_row": {"params": P("body inout State", "hit inout Hit", "level in map", "r in i16", "c0 in i16",
                              "c1 in i16"), "body": [
        ("let", "c", "c0", "@K233"),
        ("while", "c <= c1", 3, [
            ("let", "p", "props_at(level, c, r)", "@K235"),
            ("if", "p.hazard", [("set", "body.hurt", "=", "true", "@K236")], [], "@K236"),
            ("if", "p.exit", [("set", "hit.exit", "=", "true", "@K237")], [], "@K237"),
            ("if", "p.pickup && !hit.picked", [
                ("set", "hit.picked", "=", "true", "@K239"),
                ("set", "hit.pickup", "=", "TileCell(x: c as u8, y: r as u8)", "@K240"),
            ], [], "@K238"),
            ("set", "c", "+=", "1", "@K242"),
        ], "@K234"),
    ]},
    "solid_at": {"params": P("m in map", "x in px", "y in px"), "ret": "bool", "body": [
        ("return", "props_at(m, cell_of(x as i16), cell_of(y as i16)).solid", "@K249"),
    ]},
    "col_blocks": {"params": P("m in map", "c in i16", "r0 in i16", "r1 in i16"), "ret": "bool", "body": [
        ("let", "r", "r0", "@K253"),
        ("while", "r <= r1", 3, [
            ("if", "props_at(m, c, r).solid", [("return", "true", "@K255")], [], "@K255"),
            ("set", "r", "+=", "1", "@K256"),
        ], "@K254"),
        ("return", "false", "@K258"),
    ]},
    "row_blocks": {"params": P("m in map", "r in i16", "c0 in i16", "c1 in i16", "ledges in bool"),
                   "ret": "bool", "body": [
        ("let", "c", "c0", "@K262"),
        ("while", "c <= c1", 3, [
            ("let", "p", "props_at(m, c, r)", "@K264"),
            ("if", "p.solid || (ledges && p.oneway)", [("return", "true", "@K265")], [], "@K265"),
            ("set", "c", "+=", "1", "@K266"),
        ], "@K263"),
        ("return", "false", "@K268"),
    ]},
    "box_left": {"params": P("pos in v2", "k in Body"), "ret": "i16",
                 "body": [("return", "(pos.x as i16) + k.box_x", "@K272")]},
    "box_right": {"params": P("pos in v2", "k in Body"), "ret": "i16",
                  "body": [("return", "(ceil(pos.x) as i16) + k.box_x + k.box_w - 1", "@K273")]},
    "box_top": {"params": P("pos in v2", "k in Body"), "ret": "i16",
                "body": [("return", "(pos.y as i16) + k.box_y", "@K274")]},
    "box_bottom": {"params": P("pos in v2", "k in Body"), "ret": "i16",
                   "body": [("return", "(ceil(pos.y) as i16) + k.box_y + k.box_h - 1", "@K275")]},
    "cell_of": {"params": P("p in i16"), "ret": "i16", "body": [("return", "p >> TILE_SHIFT", "@K276")]},
    "cell_start": {"params": P("c in i16"), "ret": "i16", "body": [("return", "c << TILE_SHIFT", "@K277")]},
}

GAME_PROCS = {
    "animate": {"params": P("h in Hero"), "body": [
        ("if", "held.left", [("set", "h.flip", "=", "true", "@L104")], [], "@L104"),
        ("if", "held.right", [("set", "h.flip", "=", "false", "@L105")], [], "@L105"),
        ("if", "!h.body.grounded", [
            ("set", "h.anim", "=", "none", "@L107"),
            ("set", "h.frame", "=", "if(h.vel.y < 0, hero.jump, hero.fall)", "@L108"),
        ], [("if", "h.vel.x != 0", [
            ("if", "h.anim != hero.run", [("set", "h.anim", "=", "hero.run", "@L110")], [], "@L110"),
        ], [
            ("set", "h.anim", "=", "none", "@L112"),
            ("set", "h.frame", "=", "hero.idle", "@L113"),
        ], "@L109")], "@L106"),
    ]},
    "take_coin": {"params": P("c in TileCell"), "body": [
        ("pcall", "settile(level, c.x, c.y, level_tiles.empty)", "@L139"),
        ("set", "coins", "+=", "1", "@L140"),
        ("play", "coin_sfx", "@L141"),
        ("pcall", "draw_hud()", "@L142"),
        ("if", "coins == COINS", [
            ("pcall", "settile(level, 19, 11, level_tiles.door_open)", "@L144"),
            ("pcall", "settile(level, 19, 12, level_tiles.door_open)", "@L145"),
            ("play", "open_sfx", "@L146"),
        ], [], "@L143"),
    ]},
    "draw_hud": {"params": [], "body": [("text", "♥{lives}  ●{coins}/8", "@L150")]},
    "restart": {"params": [], "body": [
        ("set", "lives", "=", "3", "@L167"),
        ("set", "coins", "=", "0", "@L168"),
    ]},
}

HERO = {
    "size": (16, 16), "hitbox": (12, 15), "sprite": "hero",
    "fields": [("vel", "vel2", "(0, 0)"), ("body", "State", "State()"),
               ("dead", "bool", "false"), ("killed", "bool", "false")],
    "handlers": [
        {"on": ("hit", "Walker", "w"), "when": "!dead && !w.squashed", "body": [
            ("if", "vel.y > 0 && pos.y + 16 <= w.pos.y + 4", [
                ("set", "w.squashed", "=", "true", "@L61"),
                ("set", "vel.y", "=", "-3", "@L62"),
                ("play", "stomp_sfx", "@L63"),
            ], [("set", "killed", "=", "true", "@L65")], "@L60"),
        ]},
        {"on": ("every",), "when": "!dead", "body": [
            ("pcall", "platformer.control(&vel, &body, HERO_BODY)", "@L69"),
            ("let", "hit", "platformer.step(&self.pos, &vel, &body, HERO_BODY, level)", "@L70"),
            ("if", "hit.ground && !body.was_grounded", [("play", "land_sfx", "@L71")], [], "@L71"),
            ("if", "hit.picked", [("pcall", "take_coin(hit.pickup)", "@L72")], [], "@L72"),
            ("if", "hit.exit", [("set", "Level.won", "=", "true", "@L73")], [], "@L73"),
            ("pcall", "animate(self)", "@L74"),
        ]},
    ],
    "main": [("loop", [
        ("until", "body.hurt || killed", "@L77"),
        ("set", "dead", "=", "true", "@L78"),
        ("set", "anim", "=", "none", "@L79"),
        ("set", "frame", "=", "hero.dead", "@L80"),
        ("play", "die_sfx", "@L81"),
        ("set", "vel", "=", "(0, -3)", "@L82"),
        ("race", [
            [("loop", [
                ("set", "vel.y", "=", "min(vel.y + 0.25, 4)", "@L85"),
                ("set", "pos.y", "+=", "vel.y", "@L86"),
                ("yield", "@L87"),
            ], "@L84")],
            [("wait", 90, "@L90")],
        ], "@L83"),
        ("set", "lives", "-=", "1", "@L92"),
        ("pcall", "draw_hud()", "@L93"),
        ("if", "lives == 0", [("goto", "GameOver", "@L94")], [], "@L94"),
        ("set", "pos", "=", "START", "@L95"),
        ("set", "vel", "=", "(0, 0)", "@L96"),
        ("set", "body", "=", "platformer.State()", "@L97"),
        ("set", "killed", "=", "false", "@L98"),
        ("set", "dead", "=", "false", "@L99"),
    ], "@L76")],
}

WALKER = {
    "size": (16, 16), "sprite": "walker",
    "fields": [("dir", "i8", 1), ("squashed", "bool", "false")],
    "handlers": [
        {"on": ("every",), "when": "!squashed", "body": [
            ("let", "ax", "if(dir > 0, pos.x + 16, pos.x - 1)", "@L121"),
            ("let", "wall", "platformer.solid_at(level, ax, pos.y + 8)", "@L122"),
            ("let", "ground", "platformer.solid_at(level, ax, pos.y + 16)", "@L123"),
            ("if", "wall || !ground", [
                ("set", "dir", "=", "-dir", "@L124"),
                ("set", "flip", "=", "dir < 0", "@L124"),
            ], [], "@L124"),
            ("if", "dir > 0", [("set", "pos.x", "+=", "0.5", "@L125")],
             [("set", "pos.x", "-=", "0.5", "@L125")], "@L125"),
        ]},
    ],
    "main": [
        ("set", "anim", "=", "walker.walk", "@L127"),
        ("until", "squashed", "@L128"),
        ("set", "anim", "=", "none", "@L129"),
        ("set", "frame", "=", "walker.squashed", "@L130"),
        ("wait", 30, "@L131"),
        ("kill", "@L132"),
    ],
}

# The cells a program can change: the eight coins and the door (traced and
# compared as maps.level.r<row>c<col>, an addition to 06's compared state).
COIN_CELLS = [(r, c) for r, row in enumerate(ROWS) for c, ch in enumerate(row) if ch == "o"]
TRACED_CELLS = COIN_CELLS + [(11, 19), (12, 19)]

def _replace(obj, old, new):
    """obj with every string equal to old replaced by new (the AST is nested tuples)."""
    if obj == old:
        return new
    if isinstance(obj, (list, tuple)):
        return type(obj)(_replace(x, old, new) for x in obj)
    if isinstance(obj, dict):
        return {k: _replace(v, old, new) for k, v in obj.items()}
    return obj


def calibrations():
    """Mutants that the oracle must catch (plat_oracle.py calibrate): each
    changes one rule a reader could plausibly get wrong, by one step."""
    import copy
    coyote = _replace(PLAT, "body.grounded || body.coyote_left > 0", "body.grounded || body.coyote_left > 1")
    oneway = _replace(PLAT, "was_bottom < cell_start(r)", "was_bottom <= cell_start(r)")
    hitbox = copy.deepcopy(PLAT)
    del hitbox["actors"]["Hero"]["hitbox"]          # the sprite's box, not PG-2's bottom-centered 12x15
    anim = {**PLAT, "anim_s7": True}                # S7's DrawActor16: a new anim never restarts, a frozen actor steps
    return {"plat-cal-coyote": coyote, "plat-cal-oneway": oneway, "plat-cal-hitbox": hitbox,
            "plat-cal-anim": anim}


PLAT = {
    "start": "Level", "lines": True,
    "display": {"B": 170, "E": 5, "H": 8},     # 06 ▸ The target seam, as S0 and S7 run it
    "records": RECORDS, "consts": CONSTS,
    "lets": [("TILE_SHIFT", "u8", 3),
             ("HERO_BODY", "Body", "Body(accel: 0.125, decel: 0.25, max_x: 1.5, gravity: 0.25, "
                                   "max_fall: 4, jump: -4, release: -1, coyote: 6, buffer: 4)"),
             ("START", "v2", "(8, 120)"), ("COINS", "u8", 8)],
    "vars": [("lives", "u8", 3), ("coins", "u8", 0)],
    "maps": {"level": {
        "rows": ROWS, "cell": 8,
        "legend": {".": (T["empty"], None, None), "#": (T["wall"], None, None),
                   "=": (T["ledge"], None, None), "^": (T["spike"], None, None),
                   "o": (T["coin"], None, None), "D": (T["door"], None, None),
                   "@": (T["empty"], "Hero", None), "w": (T["empty"], "Walker", "walkers")},
        "props": {"solid": [T["wall"]], "oneway": [T["ledge"]], "hazard": [T["spike"]],
                  "pickup": [T["coin"]], "exit": [T["door_open"]]},
        "spawn_at": {("Walker", 0): (120, 88)},   # S7 D3: the legend's cell is inside a wall
    }},
    "traced_cells": {"level": TRACED_CELLS},
    "sprites": {"hero": {"anims": {2: ([1, 2], 8)}}, "walker": {"anims": {1: ([0, 1], 8)}}},
    "pools": {"walkers": ("Walker", 2)},
    "procs": {**KERNEL, **GAME_PROCS},
    "actors": {"Hero": HERO, "Walker": WALKER},
    "scenes": {
        "Level": {"fields": [("won", "bool", "false")], "map": "level", "handlers": [], "main": [
            ("pcall", "draw_hud()", "@L156"),
            ("until", "won", "@L157"),
            ("suspend", [("text", "YOU WIN", "@L159"), ("press", "start", "@L160")], "@L158"),
            ("pcall", "restart()", "@L162"),
            ("goto", "Level", "@L163"),
        ]},
        "GameOver": {"handlers": [], "main": [
            ("text", "GAME OVER", "@L172"),
            ("press", "start", "@L173"),
            ("pcall", "restart()", "@L174"),
            ("goto", "Level", "@L175"),
        ]},
    },
}
