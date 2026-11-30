# A cheaper object table (leaf `RI4cLy`)

An object of a sprite on the screen now costs **29 M-cycles** to put in the
table (it was 54), and each drawn actor about 40 M less besides. Every
example game with sprites spends 12% to 30% less in the object routines.
Bank 0 grows by **6 bytes** (a program with `sprites cycle` shrinks by 55).
The table's bytes are unchanged.

## Where the cycles went

Before, `ObjActor` spent 54 M on each object, since it carried the 16-bit
position through `hT0..hT3` and tested each coordinate's high byte, and
about 230 M on each actor around that (its two `ObjAxis` calls 29 M each).

The profile behind the leaf read 605 M for a 32x32 sprite. **That sprite is
8 objects (4 columns of 8x16), not the 16 the leaf and
[the app-yields note](2026-11-29-app-yields-to-the-stream.md) say** (its
sheet tables in the ROM start `db $20`, 4 × 8).

## What changed (crates/ldh-gb/src/sprites.asm)

- **`ObjPut`, a path for the common actor.** One that starts on or past the
  screen's first pixel on both axes has no coordinate that leaves a byte, so
  it adds the position's low bytes from `B` and `C` and does nothing else.
  An actor above or left of the screen takes the old loop. A sheet whose
  objects reach past the byte from the screen's far side (`dy + 16` past
  112, `dx + 8` past 96) gets one more compare, assembled only where such a
  sheet exists (`OBJ_REACH_X`, `OBJ_REACH_Y`, from ldh-gb sprites.rs).
- **One copy of the loop.** `ObjActor` jumps into `ObjPut`; `CycleOrder`
  calls it where it held a second copy.
- **`ObjAxis`** tells the three cases apart by the high byte alone.
- **Early exits** are `ret nc` and `ret z`, and a frame's table entry is
  `add hl, de` twice.

## Figures

M-cycles for one actor, `ObjActor` to `OamRest` (7 M of that is the
caller's, alike in both builds); the cycled rows are `CycleOrder` to
`OamRest`. `python3 -I scripts/oam_cost.py LDH_BEFORE WORKDIR LDH_AFTER`,
`LDH_BEFORE` built at the commit before this one.

| case | before | after |
|---|---|---|
| 8x16, 1 object | 292 | 244 |
| 16x16, 2 objects | 346 | 273 |
| 32x32, 8 objects | 670 | 447 |
| 32x32 flipped | 675 | 452 |
| 32x32, 5 of 8 clear (3 objects) | 400 | 302 |
| 32x32 off the left edge | 666 | 640 |
| 32x32 off the top edge | 664 | 638 |
| 32x32 off the right edge | 670 | 447 |
| 32x32 off the bottom edge | 670 | 447 |
| 32x32 off the screen | 131 | 107 |
| 32x32 not `visible` | 32 | 27 |
| 8x16 under a camera | 335 | 287 |
| 32x32 under a camera | 713 | 490 |
| 32x32 cycled | 974 | 762 |
| 8x16 cycled | 596 | 559 |

Per object, from the 2 and 8 object rows: 54 M before, 29 after. Above or
left of the screen it stays 54; those rows are cheaper by the actor's share
alone. The music app's four portraits
(`gbcli run music.gb --frames 200 --measure ObjActor..OamRest`) went from
2,704 M to 1,812.

M-cycles in the object routines (`ObjActor`, `ObjPut`, `ObjAxis`,
`ObjCycShown`) over 600 frames of each game: `gbcli run g.gb --from boot
--frames 600 --keys "START@30 -START@34 A@80 -A@84 START@140 -START@144
RIGHT@200 A@260 -A@264 -RIGHT@420 LEFT@430 -LEFT@520" --profile --json` on
each build's `ldh build`, the routines' `exclusive_t` summed and divided by
4. Bank 0 is the `.map`'s `ROM0` bytes used.

| game | before | after | change | bank 0 |
|---|---|---|---|---|
| pong | 546,381 | 436,741 | -20% | +6 |
| platformer | 581,267 | 456,541 | -21% | +6 |
| scroller | 453,101 | 362,715 | -20% | +6 |
| sokoban | 624,410 | 489,002 | -22% | +6 |
| shmup | 812,846 | 638,434 | -21% | +6 |
| racer | 160,742 | 119,471 | -26% | -55 |
| rpg | 197,890 | 160,072 | -19% | +6 |
| rogue | 627,165 | 549,524 | -12% | +6 |
| haiku-shmup | 1,225,150 | 1,008,028 | -18% | +6 |
| haiku-platformer | 294,799 | 244,199 | -17% | +6 |
| music app | 672,680 | 471,016 | -30% | +6 (16,100) |

The adventure draws no sprite.

**Bank 0's bytes matter past their count.** An earlier form of this change
grew it by 31 bytes, and the bank plan then put a 121-byte script of the
music app and a 282-byte routine of the shmup into banks. At 6 bytes the two
games' bank 0 grows by 6 and nothing else.

## Checks

`crates/ldh-oracle/tests/it/oam_table.rs` compares the shadow OAM with the
interpreter's table byte for byte at each of 130 ticks: Y, X, flips and the
tile data each tile number names, plain, under a moving camera and in a
cycled scene, with a hand-made frame 128 wide. Those four comparisons
were green on the kernel before this change too, as they should be. On the
new kernel, removing the clip branch, either reach compare, or `ObjAxis`'s
`dec a` (a frame ending just off the edge) each fails one.

## Reusing the table for an unchanged sprite: not built

`wOAM` keeps its bytes between ticks, so an actor whose position, frame,
flip and place in the table are all as they were last tick could write
nothing. Estimates by instruction count, **not measured**:

- **Saved on a hit:** about 350 M of a 32x32 portrait's 447, so about
  1,400 M a tick (8% of the frame) for the music app's four; much less for
  small sprites.
- **Paid on a miss:** 40 to 70 M to compare and store the key, on every
  moving actor of every game. A moving one-object sprite (244 M) would get
  16% to 29% slower.
- **State:** about 7 bytes of work RAM a drawable slot (the position's four,
  frame, flip, table offset), 350 bytes for the shmup's pools, allocated by
  the lowering.
- **Invalidation:** an actor absent for one tick must drop its key, since
  another may have written its entries; so must a scene start. The camera is
  part of the key. A cycled scene cannot reuse (its places move every tick).

It speeds only still, large sprites and slows the moving ones, so it is
parked ([backlog.md](backlog.md)).
