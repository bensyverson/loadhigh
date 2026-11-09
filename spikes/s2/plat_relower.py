#!/usr/bin/env python3
"""Spike S2: S7's platformer with its suspension re-lowered from patterns.md
Errata 4 and 5, for the platformer comparison (S2 finding ▸ The Nineteenth
round against the interpreter).

  python3 -B -I spikes/s2/plat_relower.py WORKDIR
  PLAT_SRC=WORKDIR/plat-e5 python3 -B -I spikes/s2/plat_oracle.py WORKDIR plat-run plat-exit plat-mash

Writes WORKDIR/plat-e5/main.asm: a copy of spikes/s7/rom/plat/main.asm (read,
never edited) with two changes and nothing else. Phase 3: CW_SUSP at the
statement after the scene's trail (Errata 4), and a second walk that carries
the actors under a CW_SUSP guard (Errata 5; S7 lowered Errata 3's, the
scene's trail alone). Phase 4: skipped while a suspension is active (§10, as
the interpreter does; S7's LevelCollide ran regardless). Exits 1 if S7's text
has changed so either replacement no longer applies.

Retired 2026-11-09 (leaf HwXQiq): S7's main.asm is now itself re-lowered from
Errata 6, so plain `plat_oracle.py WORKDIR` compares the re-lowered ROM, and
this script exits 1 by design. It reproduces the S2 finding's Update 6 only
against S7's text before that change (commit 088314f).
"""

import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
SRC = os.path.join(HERE, "..", "s7", "rom", "plat", "main.asm")

WALK_E3 = '''LevelWalk:
	ld a, [wSuspend]        ; CW_SUSP: the scene has a `suspend others`
	and a
	jp nz, LevelWalkS
	ld de, SCN
	CW_R SCN_T
	CW_SLOT HERO0, HeroWalk
	CW_SLOT WALK0, WalkWalk
	CW_SLOT WALK1, WalkWalk
	ret
LevelWalkS:
	ld de, SCN
	CW_R SCN_T
	ret
'''
WALK_E5 = '''LevelWalk:
	ld a, [wSuspend]        ; CW_SUSP: the scene has a `suspend others`
	and a
	jp nz, LevelWalkS
	ld de, SCN
	CW_R SCN_T
	ld a, [wSuspend]        ; CW_SUSP at the statement (Errata 4)
	and 1
	jp nz, .end
	CW_SLOT HERO0, HeroWalk
	CW_SLOT WALK0, WalkWalk
	CW_SLOT WALK1, WalkWalk
.end
	ret
LevelWalkS:                 ; Errata 5: every trail, the actors under a guard
	ld de, SCN
	CW_R SCN_T
	SUSP_GUARD 0, 1, .g
	CW_SLOT HERO0, HeroWalk
	CW_SLOT WALK0, WalkWalk
	CW_SLOT WALK1, WalkWalk
.g
	ret
'''
COLLIDE = '''LevelCollide::
'''
COLLIDE_E5 = '''LevelCollide::
	ld a, [wSuspend]        ; §10: phase 4 is skipped while suspended
	and a
	ret nz
'''


def main():
    out = os.path.join(os.path.abspath(sys.argv[1]), "plat-e5")
    with open(SRC) as f:
        s = f.read()
    for old, new in ((WALK_E3, WALK_E5), (COLLIDE, COLLIDE_E5)):
        if s.count(old) != 1:
            raise SystemExit(f"plat_relower: S7's main.asm no longer holds:\n{old}")
        s = s.replace(old, new)
    os.makedirs(out, exist_ok=True)
    with open(os.path.join(out, "main.asm"), "w") as f:
        f.write(s)
    print(f"plat_relower: wrote {out}/main.asm")


if __name__ == "__main__":
    main()
