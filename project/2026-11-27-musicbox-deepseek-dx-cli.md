# Report: CLI and help text — MusicBox

Date: 2026-11-27
Game: `musicbox.ldh` + `song.ldh` (folder is one game)

I used `ldh help` alone first, then `ldh help std.sequencer`, `std.sound`, `scenes`,
`text`, `saving`, `tests`, `input`, `drawing`, `waiting`, `types`, `numbers`,
`hardware`, `recipes`, and the `--help` of `run`, `test`, `build`, `measure`,
`budget`, and `check`. The command surface is good: the verbs are grouped by
whether they read or act, every verb has a worked example, and exit codes are
listed per verb. The findings below are places where the text or the behavior
caught me.

## Clear and helpful

- `ldh help` alone is a useful index. `ldh --help` gives the verb classes and the
  exit-code scheme (`0 ok, 1 no, 2 usage, 3 conflict/budget, 4 unreadable, 5
  environment`). `ldh help exit-codes` exists for the details.
- `ldh test --on both` prints a per-test line with `interp:` and `rom:` on the
  next line, and the summary counts `pass/fail/diverged/skipped/rom-only/error`.
  This made it obvious that six tests passed on the interpreter but four
  diverged on the ROM. The summary is honest: a skipped test is not a pass.
- `ldh measure` separates each scene's worst tick, its share of the 17,556
  M-cycle frame, and explicitly marks display-off ticks and scene changes as
  exempt. The `W-TICK-OVERRAN` warning names the scene, tick, cycles and
  percentage. This is exactly the shape needed to decide whether a tick is a
  bug.
- `ldh budget` separates ROM bytes by bank and class, WRAM against 8,192, HRAM,
  and lists the largest symbols. It immediately showed that `parts` (280 bytes)
  and `cell` (128 bytes) were the big variables, and that the game fits in two
  banks.
- `ldh check --help` says a directory's `.ldh` files are checked together as one
  game, and that a single `.ldh` file is also accepted. The diagnostics format
  `FILE:LINE:COL[ in ITEM]: error[CODE]: ...` with a remedy is consistent and
  easy to parse.
- `ldh fix` fixed `D-ELSE-ON-NEW-LINE` exactly as advertised, joining
  `}` and `else` on one line.
- The `ldh help std.sequencer` member list is unusually complete for an early
  tool: `put`, `clear`, `resize`, `repitch`, `tap`, `touch`, `hold`, `lift`,
  `preview`, `sit` are all there. `ldh help sound` explains voice ownership and
  the `voices` scene setting clearly.

## Misleading or surprising

### A single file in a multi-file game is checked alone

Tried:

```sh
ldh check musicbox.ldh
```

Saw a wall of errors, beginning:

```
musicbox.ldh:10:14 in scene Title: error[D-UNKNOWN-NAME]: count is not declared
musicbox.ldh:53:3 in scene Studio: error[D-UNKNOWN-NAME]: key is not declared
...
```

The game had been split into `musicbox.ldh` (scenes, tests, `start`) and
`song.ldh` (top-level state, fns, procs). The single-file form loads only that
file; the folder form loads every `.ldh` in it:

```sh
ldh check .
```

works. The same is true of `ldh test musicbox.ldh` and `ldh check song.ldh`
(the latter fails with `D-SAVE-NEEDS-SRAM` because the `game` block is in the
other file). I expected one of:

- `ldh check FILE` to add the file's siblings, since the README says a game
  folder is one program; or
- a diagnostic saying "this file is part of a game with other `.ldh` files;
  check the folder", instead of ~100 `D-UNKNOWN-NAME` errors.

The top-level `ldh help` line says `ldh check game.ldh (or a game directory)`,
which reads as if either form is equivalent. That line is the misleading part.

### `ldh run --on rom` refuses `--scene`

Tried:

```sh
ldh run . --scene Studio --on rom --shot studio.png
```

Saw:

```
ldh: bad_request: --scene reads the interpreter, so --on rom does not take it
remedy: `ldh help` and the verb's --help describe --scene
```

The flag list under `ldh run --help` does say `--on rom takes --shot and no
interpreter flag (--trace, --state, --scene, ...)`, so this is documented. It is
still a practical gap: to shoot the Menu or Studio from the ROM I had to drive
the title with a key script. I expected `--scene` to be usable for a ROM shot,
or for `--shot` to accept a starting scene. (Workaround: `--keys 'START@5
-START@6 SELECT@20 -SELECT@21'`.)

### `ldh fmt --check` prints only a file name

Tried:

```sh
ldh fmt . --check
```

Saw:

```
musicbox.ldh
```

with exit 1. It tells me the file differs but not where. `ldh check` and
`ldh fix` quote line and column. I expected `--check` to print a diff or the
lines it would change; I ran `ldh fmt .` and let it rewrite the file, which it
did correctly.

### `ldh fix` for `D-ORDER` is technically right but points at the field

Tried: `clear(bg)` at the top of a scene that also declared fields. Saw:

```
musicbox.ldh:103:3 in scene Studio: error[D-ORDER]: the script at :101 comes before field clk at :103
  remedy: move field clk above the script: fields, then handlers, then the script
  fix: musicbox.ldh:101:1 insert   clk: sequencer.Clock\n; musicbox.ldh:103 delete   clk: sequencer.Clock\n
```

The error is accurate: a bare statement before the fields starts the script.
The `fix` would move each field above line 101, which works but is the opposite
of what a reader wants (move the statement down). I expected the first line to
point at `clear(bg)` as the script statement, or the fix to move that block
below the fields. Once understood, this was a two-minute fix.

### `ldh measure`'s "top routines" can look impossible

On a 33,873-cycle tick the report listed:

```
14,577  48,371  runtime.asm:91 start-up (0 calls)
 6,254   6,254  div_u8.asm:1 byte division (50 calls)
```

"Inclusive" cycles larger than the tick, and a `start-up` pseudo-routine with
`0 calls`, make the attribution hard to trust. I expected the inclusive column
to be at most the tick total, and function names from the game or std source
rather than `<std>:0`. The list did still point at the real costs (save,
division, `sequencer.cover`), which is how I found them, but the numbers need a
caption.

### The divergence report does not name the source that wrote the tile

On the ROM, a text draw was missing. The test report said:

```
T2 diverged "A writes a note"
  rom: at tick 2, the tile data of map cell $9C0A (tile 0) is $88 88 D8 D8
  A8 A8 A8 A8 88 88 88 88 88 88 00 00 on the interpreter and $00 00 00 00 00
  00 00 00 00 00 00 00 00 00 00 00 00 on the ROM
```

`$9C0A` is the fixed map at row 0, column 10: the scale-name draw. The report
gives the address and the bytes but not the `.ldh` line or the text that wrote
it. I had to take an interpreter shot and a ROM shot and compare pixels to see
that "MAJOR" and the note name were missing. I expected a back-reference to the
drawing statement (or at least the map cell's row/column in tile coordinates).

## Missing

- No `ldh help` topic for `std.sequencer`'s `Clock` fields. The types are listed
  (`tempo`, `span`, `at`, `step`, `left`, `frac`, ...) but `tempo`'s unit is not
  stated, and `at` versus `step` is not explained. This is the single largest
  missing piece of help I hit; see `report-language.md`.
- No way to make `ldh measure` profile a particular tick. It only lists the
  costliest routines when a tick is already over the frame. Once the game was
  inside the frame, I could not ask "what is the 13,091-cycle tick made of?"
  without temporarily making it overrun. A `--profile TICK` or `--top N` would
  have shortened the work.
- No way to start a `ldh measure` run from a prepared state. To measure a
  fully-filled song I generated a 264-line keys file (see
  `report-tooling.md`); there is no `--set` or fixture equivalent to a test's
  `set`/`sav`.
- No `ldh help` entry for the save record's size or for why `save_slots` changes
  the slot count. `ldh help saving` explains the mechanism and cost, but not the
  layout; `ldh budget` does not report the save record's bytes. I measured the
  cost instead (`~4.5k M-cycles` for 131 saved bytes).
- `ldh test --std` is documented as "not built yet" in `--help`, but `--std`
  has no help topic. Similarly `--oam`, `--writes`, `--vram`, `--cycles` are
  listed under "Not built yet" in `ldh help hardware`; this is honest, but it
  makes the budget story incomplete for a game with sprites or heavy tile
  writes.
- No `ldh run --help` example for `--on rom --shot` itself; the description is
  prose. The example only shows the interpreter shot. A ROM example with the
  "play a few ticks past the last key" caveat would help.
- The top-level help says "Every other verb says it is not built yet (exit 2)",
  but `ldh check --help` and the other built verbs are fine; no issue, just a
  reminder that the printed "Built so far" list is the authority.
