# A blanked `show` line hides objects on both executors: the rogue's wipe, compared

Written 2026-11-24 (session 90) from an investigation by a Sonnet agent (`inv1`), answering the open question in [handoff 82](2026-11-24-handoff-82.md): bank103 could not reproduce the rogue's hero visible on a blanked line on the ROM, and 04 §7 Revision 1554 says a blank line draws no object.

**Result: the executors agree.** At a mid-wipe frame with the hero straddling the blank boundary, the interpreter's and the ROM's shots are pixel-identical (0 differing pixels), and the hero, an object, is not drawn on the blanked lines on either. No divergence, so no test and no product change.

## How it was measured

- A scratch copy of `examples/rogue` (the folder is untouched) whose `new_game()` sets seed 4 and the hero at (44, 12), so the stairs at (44, 7) are a short walk. `--scene World` from power-on stops at tick 76 with a debug check ("a first scene needs a `cut` first"), so the run enters through the Title with `A@10`.
- Keys `A@10 -A@11 UP@250` (UP from tick 250, after `world_ready`). The wipe starts at tick 294; the veil is 13 on tick 295 and grows 13 a tick to 255 at tick 313; tick 314 is the Lair. The hero's 16-line sprite is on screen lines 64 to 79, in two tile rows (8 and 9); at veil 117 row 8 is blank and row 9 shown, so it straddles the boundary.
- Interpreter: `ldh run G --logic-ticks 303 --keys "A@10 -A@11 UP@250" --shot FILE`. ROM: the same with `--on rom --logic-ticks 304`. The ROM's shot at tick N+1 is the interpreter's at tick N (07 Revision 1870: the shot is taken one frame after the last tick), so equal-N shots differ by one wipe step; aligned, they match exactly. The PNGs differ byte-wise (the interpreter's is grayscale, the ROM's indexed), so the comparison decodes both to the four shades.
- What the shots show: at veil 0 the hero spans lines 62 to 77; at veil 117 lines 0 to 71 are white and only the shown row 9 (lines 72 to 79) draws the figure's lower half, on both; at veil 143 the hero is entirely hidden on both. Tools: `ldh run --shot`, a throwaway PNG decoder in the agent's scratch folder.

## Side finding, not investigated

Starting the hero near the map's top edge in that scratch copy, at (45, 7), (44, 7) or (44, 8), hit a debug check in the interpreter at about tick 118. The real game and its tests are unaffected. It is filed in the issue tree as unverified.
