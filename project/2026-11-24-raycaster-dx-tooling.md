# Raycaster DX: build, test, run, size, speed

## Flow that worked
`cargo build -p ldh`; `LDH_GBCLI=.../gbcli`; `ldh check` -> `ldh run --state` (interpreter) -> `ldh build` -> `ldh test --on both` -> `ldh measure --keys` -> gbcli `--shot` to look at the ROM. Check, lint, fmt, build, test, measure each took a few seconds; the test suite of 13 tests on both executors about 20 s.

## ROM versus interpreter
- Everything in this game agrees: 13/13 tests pass on both with no divergence, including tests that read array elements (`pbot[16] - ptop[16]`) and `shown("SE")`. None were skipped.
- Interpreter-only / differences I hit:
  - Canvas pixels cannot be seen from the interpreter (`--shot` blank); tests can only read them through my own bookkeeping arrays (`ptop`, `pbot`, `pink`), not `ink_at` of the drawn view. I did not test `ink_at` on the ROM.
  - The backend refuses `[for i in 0..256: ...]` ("does not lower an index wider than a byte yet"; 255 entries builds) and `round(...)` as a value in a table expression ("does not lower the built-in `round` as a value yet"). The interpreter runs both. Workarounds: 255-entry tables (index with `min(a, 254)`), and `(x + 0.5) as u16` for rounding. Nothing told me at `ldh check` or `ldh run`; only `ldh build`.
- Table comprehensions live in WRAM (`wLet_DDX` 510 bytes) and are filled at start-up, not in ROM. `ldh budget --wram` showed it. Cost is boot time (tick 0 about 11k M-cycles) and RAM; fine here but the docs/comments call them "folded at build".

## Size
`ldh budget`: ROM 13,423 bytes in 2 banks (code 10,960, tables 2,426); WRAM 4,104 of 8,192; canvas tiles 52 of 256. Good and easy to read.

## Speed (ldh measure, M-cycles, frame = 17,556)
- First naive version: 64 columns, each a ray plus 3 `vline`s plus mortar `plot`s: about 6k-8k M-cycles per column, a 64 column sweep about 400k (23 frames); ticks over the frame; one 64-ray tick "did not end within 10 frames" and measure aborted.
- Findings by experiment: removing the draw calls cut a 4-column tick from 26k to 16k, so `vline` drawing was more than the DDA. Redrawing only the rows that changed since the column was last drawn, `u32` math replaced by `u16`, a byte maze table replacing a variable shift (`(MAZE[row] >> col) & 1` cost about 15% of a cast), and 32 two-pixel rays instead of 64 columns got a ray (cast plus both columns) to about 8k-11k.
- Final: 1 ray a tick, worst tick 14,475 M-cycles (82.5%) on a turn-and-walk key script, no tick over the frame. Logic runs at 60 ticks/s; the whole 32-ray view refreshes in 32 ticks (about 0.53 s, ~1.9 view refreshes/s), so a turn visibly sweeps. Standing still costs nothing (rendering stops once the pose is drawn). Two rays a tick would refresh at 3.7 Hz but hit 133% (51 of 99 ticks over the frame): ticks then stretch rather than fail.
- The canvas trickle (about 7 tiles a tick, 3-4k M-cycles) is a second hard limit: a 48-tile view cannot refresh faster than about 7 ticks even for free.
- The inliner makes profiles misleading: `runtime.asm:91 start-up (0 calls)` shows 9-12k "own" cycles that are my procs inlined into the main loop. A `--no-inline` / `--passes none` profile would help; `--passes none` exists on measure but I did not try it.
- `ldh measure` reports only the worst tick; to find that a tick is typical vs rare I ran several key scripts and counted "N over the frame".
- `build/` is written next to the sources and is not ignored.
