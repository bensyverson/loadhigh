"""Per-ROM configuration for the cycle model: which blocks are estimated, the
loop bounds (the source's `max N`, a string's length, a runtime constant),
the resume blocks each walk trail can jump to, and the measured span that
reads the same block on gbcli. Labels are the lowered ROM's (.sym)."""

# Loop bounds, (min visits of the header, max). Program loops carry the
# source's `max N`; runtime loops their constant or their data's bound.
PLAT_LOOPS = {
    "Touch.loop": (1, 4),            # while r <= r1 max 3: 3 passes and the failing test
    "TouchRow.loop": (1, 4),         # while c <= c1 max 3
    "ColBlocks.loop": (1, 4),
    "RowBlocks.loop": (1, 4),
    "LevelCollide.pair": (2, 2),     # walkers[2]
    "QAppendEntry.copy": (1, 12),    # the longest queued entry, padded even: the HUD text
    "TearScan.applied": (1, 5),      # the stopped group's records: four entries a tick
    "TearScan.rec2": (1, 5),
}
SOKO_LOOPS = {
    "HeroStep.slot": (1, 4),         # pushable_at inlined in step: crates[4]
    "PushBegin.slot": (1, 4),        # any(Pushable, …): crates[4] (do-while: visits = slots)
    "PushableAt.slot": (1, 4),
    "At.slot": (1, 4),               # for g in Gridded: the crates after the hero
    "DivU16U8.bit": (16, 16),        # 16 restoring steps
    "TearScan.applied": (1, 2),      # the stopped group's records: one queued entry a tick
    "TearScan.rec2": (1, 2),
    "SokoSolved.slot": (1, 4),       # all(crates, …)
    "TextU16W3.d": (1, 10),          # a digit: up to 9 subtractions, then the borrow
    "QAppendEntry.copy": (1, 16),    # the HUD text, 15 bytes padded even
}
RUNTIME_LOOPS = {
    "TextStr.c": (1, 10),            # the longest literal piece, "GAME OVER", and its 0
    "TextU8.d": (1, 3),              # a u8's digits
    "TextU8.div": (1, 26, 30),       # 255: 25 subtractions, then 2, then 0 (30 visits in all)
    "Ph6.clr": (160, 160),           # S1's runtime zeroes all of shadow OAM
    "PoolLife": (1, 4),              # a pool's slots (the largest pool: crates[4])
    "DMARoutine.wait": (40, 40),
}

# Each walk routine's `rst $08` sites, in order, and the resume blocks each
# trail can hold (its idle entry, its wait blocks): from the scripts' waits.
PLAT_TRAILS = {
    "LevelWalk": [["LevelMain", "LevelC1", "LevelE"]],
    "LevelWalkS": [["LevelMain", "LevelC1", "LevelE"]],
    "HeroWalk": [["HeroMain", "HeroC1", "HeroB1"], ["HeroB2", "HeroB2W"]],
    "WalkWalk": [["WalkMain", "WalkC1", "WalkW30"]],
}
SOKO_TRAILS = {
    "SokoWalk": [["SokoMain", "SokoC1", "SokoW90"]],
    "SokoWalkS": [["SokoMain", "SokoC1", "SokoW90"]],
    "HeroWalk": [[f"Hero{d}E", f"Hero{d}E.loop_u{n}"]
                 for d, n in (("Up", 9), ("Down", 10), ("Left", 11), ("Right", 12))],
}

# (block, static entry, static stop or None, measured FROM, measured TO).
# A TO of ("ret", caller, callee) is the return address of that call site.
PLAT_BLOCKS = [
    ("control", "Control", None, "Control", "ControlEnd"),
    ("step", "Step", None, "Step", "KernelEnd"),
    ("touch (in step)", "TouchBegin", "TouchEnd", "TouchBegin", "TouchEnd"),
    ("animate", "Animate", None, "Animate", ("ret", "HeroEF", "Animate")),
    ("take_coin", "TakeCoin", None, "TakeCoin", ("ret", "HeroEF", "TakeCoin")),
    ("Hero every frame", "HeroEF", None, "HeroEF", ("ret", "HeroWalk", "HeroEF")),
    ("Walker every frame", "WalkEF", None, "WalkEF", ("ret", "WalkWalk", "WalkEF")),
]
SOKO_BLOCKS = [
    ("grid.push (call)", "HeroStep.pc", "HeroStep.pr", "HeroStep.pc", "HeroStep.pr"),
    ("step's first segment", "HeroStep", None, "HeroStep", ("ret", "HeroUpE", "HeroStep")),
    ("slide_px", "SlidePx", None, "SlidePx", ("ret", "HeroUpE", "SlidePx")),
    ("undo (on press b)", "Undo", None, "Undo", ("ret", "SokoWalk", "Undo")),
    ("solved()", "SokoSolved", None, "SokoSolved", ("ret", "SokoC1", "SokoSolved")),
]
PHASES = [("phase 1", "Ph1", "Ph3", None), ("phase 3", "Ph3", "Ph4", "walk"),
          ("phase 4", "Ph4", "Ph5", "collide"), ("phase 5 (no goto)", "Ph5", "Ph6", None),
          ("phase 6", "Ph6", "PhEnd", "draw")]

GAMES = {
    "plat": {"decls": "PLATFORMER", "loops": PLAT_LOOPS, "trails": PLAT_TRAILS,
             "blocks": PLAT_BLOCKS, "scene": {"walk": "LevelWalk", "collide": "LevelCollide",
                                              "draw": "LevelDraw"}},
    "soko": {"decls": "SOKOBAN", "loops": SOKO_LOOPS, "trails": SOKO_TRAILS,
             "blocks": SOKO_BLOCKS, "scene": {"walk": "SokoWalk", "collide": "NoOp",
                                              "draw": "SokoDraw"}},
}

# The lowering's own union layout (the DEFs at the top of spikes/s7/rom/plat/main.asm
# and spikes/s7/include/soko.inc; EXPORTed EQUs are not in the .sym): the
# end of the last record it placed, from UNION_BASE $D000.
UNION_EXTENT = {
    "plat": 0x100 + 360,     # MAPSHADOW $D100 + the 20 x 18 shadow
    "soko": 0x200 + 42,      # MAPSHADOW $D200 + the 7 x 6 shadow
}
