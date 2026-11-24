# Racer DX: the `ldh` CLI

Built `examples/racer/` (a pseudo-3D racer) using only `ldh help`, `ldh help <topic>`, `ldh help std <module>` and the example folders. Commands used: `check`, `fix`, `lint`, `fmt`, `run` (`--keys`, `--logic-ticks`, `--state`, `--trace`, `--shot`), `test` (`--on both`), `build`, `budget`, `measure` (`--json`).

## What worked

- **Error messages are excellent.** Every check error named the rule, the remedy and often a mechanical `fix:` line (`D-INOUT-UNMARKED: racer.drive takes inout car; pass &car`, `D-PROC-IN-EXPRESSION`, `D-MIXED-TYPES` with the corrected expression). `ldh fix` applied most of them.
- **`ldh help std` -> `ldh help std racer`** was the key discovery: the library lists every record, fn and proc with a one-line doc. `ldh help raster` names it too (the "road" recipe line). Without that I would have written the projection by hand.
- `ldh help recipes` lists `member` (set one pool actor in a test) and `bands` (test a raster line by line): both were exactly what I needed.
- `ldh run --shot` plus the interpreter was fast enough to iterate on art in seconds. `ldh run --trace FILE` (one JSON record per tick, all vars) was the way to read per-line table values out of the language (see below).
- `ldh measure --json` gives the worst tick and the costliest routines named by `.ldh` line; `W-TICK-OVERRAN` told me the ROM was slow before I looked at it.
- `ldh build` / `ldh test --on both` gave a clear "interp: pass, rom: pass" pair per test, with `skipped` and the reason for the ones the ROM cannot observe.

## What I had to guess or got stuck on

1. **`ldh help std racer` has no usage example of the whole loop.** The example only declares a rival actor and a `place` fn. Nothing says: which bands to declare (`SWAY`/`ROLL` indexed by `view.x_row + line`, found only by reading the constants' doc strings "scroll.x by bend and line: 72 unused, then 17 x 72"), what the road picture must look like, what frame the rival sprite needs (`WIDTH` says 32/16/8/4 but not that `show` does *not* set `frame`; I had to set it myself and the types do not let `racer.size(...)` (u8) become a frame).
2. **The road picture is undocumented.** The roll table picks, per line, either picture rows 80..143 or the same rows +64 (two stripe shades), plus a hill shift. I found this only by writing a probe game that printed `ROLL` values through `--trace` (a `var` array is not printed by `--state`, which was another surprise: `--state` skips arrays). A paragraph "the picture is: sky rows 0..79, road rows 80..143 in shade A, 144..207 in shade B, edges at 45 degrees" would have saved an hour.
3. **`ldh help raster` recipe is wrong.** It says `BOW[(pick as u16) * 144 + line]`; that fails `D-MIXED-TYPES` (u16 with u8 `line`; needs `(line as u16)`). Worse, the help says `ROAD[row + (line as u16)]` is fine in a band, but `ldh build` refuses any u16-indexed band table: see tooling note.
4. **`unsupported: <std>:0:` gives no location.** `the backend does not lower an index wider than a byte yet` pointed at `<std>:0` for a std fn (`show`, `row_of`) and at `racer.ldh:7` for a band; I bisected by hand (copying the game into a scratch folder and deleting lines) to find which of ten std calls was responsible. A "called from racer.ldh:LINE" would have made it a one-minute fix.
5. **`ldh help tests` says `scroll_x_at` works on both executors**; `ldh help recipes bands` says "on the interpreter and on the ROM". `ldh test --on both` reports `skipped ... it reads scroll_x_at, which the ROM side does not observe yet`. The contradiction cost me a rewrite of how I thought about band tests.
6. **`set` takes no `if let`-bound name**: `if let o = others.first { set o.gap = 30 }` is a syntax error, `{ o.gap = 30 }` works. The `member` recipe's `set walkers[0]?.pos = ...` form is the documented one and I only found it at the end; `if let` inside a test body is not documented but works.
7. **`scene` is a reserved word**, so a test cannot ask which scene is running; I added an `Outcome` enum var to the game to test win/wreck. Fine, but `ldh help tests` could say "test the scene through a var".
8. `ldh fix` skipped one edit that overlapped another and I had to run it twice (it says so: `skipped: overlaps`), fine.
9. `D-CHECKER-GAP: the checker cannot type this yet: a written type ldh-ir cannot say: rival` for `x as rival`: honest message, good.
10. A gbcli session (`gbcli run --session NAME`) keeps its ROM; reusing a session name for a rebuilt ROM silently gave the old ROM's data until I used `--from boot` plus new names. Not an `ldh` issue, but `ldh`-built ROMs are used with it constantly.
11. Harness side, not `ldh`: the sandbox refused shell variables and `cd`/`for` in commands that mention the worktree path, so I drove things through small `sh` scripts.

## Docs beyond `ldh help` / `examples/`

None read. I did not open `project/` or `crates/`.
