# Racer DX: the language and std

## Natural

- **std.racer for the game side** made the rules a few lines: `drive` (pad to speed, lane, drift in curves, off-road drag), `travel` (segments, laps), `look` (eased bend and tilt), `cruise` (rivals gain or lose ground), `bump` (ram slows and returns true). A track is an array of `racer.Segment(length:, curve:, hill:)`; three laps of a 1920-unit track took one `let`.
- **Raster bands**: `raster road scroll.x { lines 72..144: swayv[line] }` and naming it in the scene is all it takes; ranges with a constant value cost nothing. Per-line `scroll.y` choosing between two copies of the road in the picture gives perspective stripes with no sprites.
- **Pools plus a protocol** (`actor Other: Rival`, `pool others: Other[3]`) let std procs work on my actors; trees became "rivals with pace 0" for free.
- `if ... else ...` as an expression, `let` in tests, `expect within n:`, `hold a for 60`, `sprites cycle keep Me` all did what they say.
- Whole-program checking across files (`scenery.ldh` generated, `tests.ldh` separate) just worked.

## Missing, awkward, or surprising

1. **u16 table indexes do not build on the ROM** (`SWAY`, `ROLL`, `ROW_OF`, `LINE` all are): `std.racer`'s `show`, `row_of` and the two band tables are interpreter-only today, which the help does not say. A game built on the library as documented runs under `ldh run` and fails at `ldh build`.
2. `[for i in 0..256: ...]` fails to build on the ROM with the same "index wider than a byte" message because the counter reaches 256; use `0..255`.
3. `i` in a `[for i in ...]` table is a u8: `(143 - i) * (143 - i)` fails `D-LET-FAULTS: does not fit u8` and needs `((143 - i) as u16)`.
4. No int to frame conversion: `frame = n` is `D-TYPE-MISMATCH expected frame of rival`, `n as rival` is `D-CHECKER-GAP`. I wrote `frame = if s == 0 { rival.near } else if s == 1 { ... }` four times (two actors). A `frame = rival.frames[s]` or `as` would remove 8 lines.
5. Names collide quietly with std shapes: a var named `sway` clashes with the raster band `sway` (I renamed the var); a parameter named `line` is `D-SHADOWS-BUILTIN`.
6. A `fn` cannot be used on `line` in a band but can read a var: so per-line math that needs a multiply has to live in a proc that fills a var array a few lines a tick (my `refresh_sway`). The band can then read `swayv[line]` cheaply. This is a good pattern but is not in `ldh help raster`.
7. Software `*` and `/` are very expensive on the ROM (250 and ~230 M-cycles for 16 bit); the language is silent about it until `ldh measure`. A "cost" note on `ldh help numbers` would help.
8. `run.odo` (an `fx` in `racer.Run`) is a wrapping phase, not a distance (after 60 ticks at speed ~2.5 it read 0.75). I expected odometer; I kept my own `trip` counter for stripe phase and a `clock` for ticks.
9. Tests: no way to read the current scene (`scene` is reserved), no way to spawn a pool member (set an existing slot instead), `scroll_x_at` is interpreter-only. To test the win and wreck I added `enum Outcome` to the game state.
10. A `text` template hole cannot hold a call (`{racer.place(others)}` in `center`): `D-TEMPLATE-HOLE-NOT-ADDRESSABLE`; the remedy line says what to do (let first).

## Workarounds I wrote

- Byte-indexed bend and stripe bands (`FAR`, `DIST`, `swayv`, `phase`, `lift`), my own projection (`YP`, `depth`, `depth_size`, `line_of`, `mid_x`, `proj_x`) so rivals and trees sit on the bent, tilted road.
- A python generator for the road picture (`scripts/racer_art.py`): straight road at 45 degrees with the horizon on line 80, rows 80-143 and 144-207 the two stripe shades (so one 32x32 map, 69 unique tiles), clouds and mountains in the sky rows, three sprite sheets (player car 32x16, four-size rival and tree strips of 32x16 frames, since `show`'s `WIDTH` table assumes 32/16/8/4).
- HUD redrawn every fifth tick (text digits use software divide).
