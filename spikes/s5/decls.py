"""The two games' declarations, hand-encoded from their LoadHigh sources
(spikes/s4/platformer.ldh, spikes/s4/sokoban.ldh) and the kernels' signatures
(design 05 ▸ The bodies). This is what `ldh budget` would read from the typed
AST; nothing here is copied from the lowered .asm's layout.

Types are sized as patterns.md §1 and S7's lowering conventions size them:
u8 i8 bool Dir 1; u16 i16 fx Cell map(handle) ref 2; px 3; v2 6 by value but
2 by address; vel2 4; State 5; Hit 5; Move 4. An `inout`, actor or read-only
record parameter is a 2-byte address (S7 convention 2).

Each frame item is (name, size, why): "decl" for a declared parameter or
local, "temp" for an expression value the lowering keeps across a call (the
design's frame rules do not name these), "lever" for a frame only a lever's
code uses, "walk" for a protocol walk's loop count (S7 convention 6).
"""

SIZE = {"u8": 1, "i8": 1, "bool": 1, "Dir": 1, "u16": 2, "i16": 2, "fx": 2, "Cell": 2,
        "map": 2, "ref": 2, "px": 3, "vel2": 4, "State": 5, "Hit": 5, "Move": 4,
        "TileCell": 2, "props": 1}


def fr(*items):
    out = []
    for it in items:
        name, ty = it.split(":")
        why = "decl"
        if ty.endswith("!"):
            ty, why = ty[:-1], "temp"
        elif ty.endswith("?"):
            ty, why = ty[:-1], "lever"
        elif ty.endswith("%"):
            ty, why = ty[:-1], "walk"
        out.append((name, SIZE[ty], why))
    return out


ACTOR_BASE = 14          # patterns.md §8: kind, gen, pos 6, frame, flip, pal, visible, anim, anim_t
TRAIL = {"D": 0, "P": 0, "H": 0, "R": 2, "T": 4}   # P: an `on press` D handler; H: `on hit`, not in the walk
OBJ_16x16 = 2            # a 16x16 metasprite in 8x16 object mode

PLATFORMER = {
    "name": "platformer",
    "vars": fr("lives:u8", "coins:u8"),
    # static frames of everything that never waits (S7 convention 1)
    "frames": {
        "control": fr("vel:ref", "body:ref", "k:ref"),
        "accelerate": fr("vel:ref", "k:ref"),
        "apply_gravity": fr("vel:ref", "k:ref"),
        "try_jump": fr("vel:ref", "body:ref", "k:ref", "want:bool", "can:bool"),
        "step": fr("pos:ref", "vel:ref", "body:ref", "k:ref", "level:map", "landed:bool",
                   "hit:Hit"),
        "move_x": fr("pos:ref", "vel:ref", "k:ref", "level:map", "r0:i16", "r1:i16",
                     "edge:i16", "c:i16"),
        "move_y": fr("pos:ref", "vel:ref", "k:ref", "level:map", "was_bottom:i16", "c0:i16",
                     "c1:i16", "edge:i16", "r:i16", "from_above:bool"),
        "touch": fr("body:ref", "pos:ref", "k:ref", "level:map", "hit:Hit", "c0:i16",
                    "c1:i16", "r1:i16", "r:i16"),
        "touch_row": fr("body:ref", "hit:ref", "level:map", "r:i16", "c0:i16", "c1:i16",
                        "c:i16", "p:props"),
        "solid_at": fr("m:map", "x:px", "y:px", "cx:i16!", "cy:i16!"),
        "col_blocks": fr("m:map", "c:i16", "r0:i16", "r1:i16", "r:i16"),
        "row_blocks": fr("m:map", "r:i16", "c0:i16", "c1:i16", "ledges:bool", "c:i16",
                         "p:props"),
        "box_left": fr("pos:ref", "k:ref"), "box_right": fr("pos:ref", "k:ref"),
        "box_top": fr("pos:ref", "k:ref"), "box_bottom": fr("pos:ref", "k:ref"),
        "cell_of": fr("p:i16"), "cell_start": fr("c:i16"),
        "edges (Lever 2)": fr("l:i16?", "r:i16?", "t:i16?", "b:i16?", "pos:ref?", "k:ref?"),
        # program procs and D handlers' locals, in the `vars` section
        "Hero every frame": fr("hit:Hit"),
        "Walker every frame": fr("ax:px", "wall:bool", "ground:bool"),
        "take_coin": fr("c:TileCell"), "animate": fr("h:ref"),
    },
    "frames_in_vars": ["Hero every frame", "Walker every frame", "take_coin", "animate"],
    # the phase-4 pass keeps the older owner's pixel x, y and the slot index
    "collide_state": 5,
    "scenes": {
        "Level": {
            "fields": fr("won:bool"),
            "trails": ["R"],              # main: wait until, wait press (untimed)
            "frame": 0,
            "maps_ram": [(20, 18)],
            "rings": [],
            "owners": ["Hero", ("Walker", 2)],
        },
        "GameOver": {"fields": [], "trails": ["R"], "frame": 0, "maps_ram": [], "rings": [],
                     "owners": []},
    },
    "kinds": {
        # fields; trails in walk order (handlers, main, fork branches); frame bytes
        "Hero": {"fields": fr("vel:vel2", "body:State", "dead:bool", "killed:bool"),
                 "trails": ["H", "D", "R", "T"],   # on hit, every frame, main, race branch
                 "frame": 1, "objects": OBJ_16x16},  # the race's state byte
        "Walker": {"fields": fr("dir:i8", "squashed:bool"), "trails": ["D", "T"], "frame": 0,
                   "objects": OBJ_16x16},
    },
    "spawns": {"Level": {"Hero": 1, "Walker": 2}},
    # ROM data the declarations imply (bytes), with the .sym label of each
    "rom_data": [
        ("FlagTbl", "tileprops level_tiles: a flag page", 256),
        ("LevelRows", "map level: row table, 18 x dw", 36),
        ("WalkAddrTbl", "pool walkers: slot address table, 2 x dw", 4),
        ("HeroBody", "let HERO_BODY: Body (7 fx + 6 u8)", 20),
        ("LevelMap", "map level: descriptor (w, h, flags, rows, vram)", 7),
        ("LevelData", "map level: 20 x 18 cells", 360),
        ("HeroImg", "Hero slot template", 32),
        ("WalkImg0", "Walker slot template (spawn 1)", 20),
        ("WalkImg1", "Walker slot template (spawn 2)", 20),
        ("SceneInitTbl", "scene tables, 4 x 2 scenes x dw", 16),
    ],
    "strings": ["YOU WIN", "H", "  C", "/8", "GAME OVER"],
    # the costliest tick's queued writes (bytes): the 8th coin: draw_hud's text
    # (H + 3 digits + "  C" + 3 digits + "/8" = 12) and three settiles
    "queue_worst_tick": [12, 1, 1, 1],
}

SOKOBAN = {
    "name": "sokoban",
    "vars": fr("level_no:u8"),
    "frames": {
        "push": fr("mover:ref", "dir:Dir", "level:map", "props:ref", "to:Cell", "beyond:Cell",
                   "i:u8%"),
        "place": fr("mover:ref", "to:Cell", "from:Cell"),
        "ahead": fr("c:Cell", "d:Dir"), "blocked": fr("m:map", "c:Cell"),
        "same": fr("a:Cell", "b:Cell"), "pushable_at": fr("c:Cell", "i:u8%"),
        "at": fr("c:Cell", "i:u8%"), "cell_px": fr("n:i16"), "slide_px": fr("i:u8", "n:u8"),
        # program: step's first segment, slide's per-tick local, face, undo,
        # solved's walk, on_target, DirScale's argument
        "step (first segment)": fr("h:ref", "d:Dir", "from:Cell", "pushing:bool",
                                   "moved:bool", "i:u8%"),
        "slide (next)": fr("next:i16"), "dir_scale": fr("d:Dir!"),
        "face": fr("h:ref", "d:Dir"), "undo": fr("m:Move", "one:ref!"),
        "solved": fr("i:u8%"), "on_target": fr("c:Cell"),
    },
    "frames_in_vars": ["step (first segment)", "slide (next)", "dir_scale", "face", "undo",
                       "solved", "on_target"],
    "collide_state": 0,
    "scenes": {
        "Level": {
            "fields": fr("moves:u16"),
            "trails": ["P", "P", "T"],    # on press b, on press select, main (wait 90)
            "frame": 0,
            "maps_ram": [(5, 3), (6, 7), (7, 6)],   # LEVELS: the union holds the largest
            "rings": [(64, "Move")],      # history: ring<Move, 64>, head and count in the record
            "owners": ["Hero", ("Crate", 4)],
        },
        "TheEnd": {"fields": [], "trails": ["R"], "frame": 0, "maps_ram": [], "rings": [],
                   "owners": []},
    },
    "kinds": {
        # four `on press` handlers that await step, which awaits slide (wait):
        # four T records, and slide's frame once per call site (T18)
        "Hero": {"fields": fr("cell:Cell"), "trails": ["T", "T", "T", "T"],
                 "frame": 4 * 7, "objects": OBJ_16x16},  # slide: mover 2, dir, frames, i, done 2
        "Crate": {"fields": fr("cell:Cell"), "trails": [], "frame": 0, "objects": OBJ_16x16},
    },
    "spawns": {"Level": {"Hero": 1, "Crate": 3}},     # level 3's legend: one @, three $
    "rom_data": [
        ("LevelsTbl", "let LEVELS: map[3], 3 x dw", 6),
        ("SokoFlags", "tileprops cells: a flag page", 256),
        ("CellOffTbl", "per-kind offset table, 3 kinds", 3),
        ("Level3Map", "map level3: descriptor", 7),
        ("L3Rows", "map level3: row table, 6 x dw", 12),
        ("L3Data", "map level3: 7 x 6 cells", 42),
        ("HeroImg", "Hero slot template", 60),
        ("CrateImgs", "Crate slot templates (3 spawns)", 48),
        ("SceneInitTbl", "scene tables, 4 x 2 scenes x dw", 16),
    ],
    "strings": ["CLEAR", "L", "  MOVES ", "THE END"],
    # draw_hud: "L" + 3 digits + "  MOVES " + 3 = 15
    "queue_worst_tick": [15],
}

# The runtime's own declarations (S3's hardware layer, S1/S7's runtime), as
# the runtime source declares them: these are fixed per build, not per game.
RUNTIME_WRAM = {
    "hw queue (one lane: QSIZE 1024 + 256 slack)": 1280,
    "hw shadow oam": 160,
    "hw state (queue pointers, 9 register shadows, flags, counters)": 38,
    "rt wram (ticks, scene, suspend, sfx, rng, oam/text pointers, camera, text buffer 32)": 50,
}
RUNTIME_HRAM = 24
