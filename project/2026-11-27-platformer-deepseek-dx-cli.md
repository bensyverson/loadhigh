# report-cli.md — the `ldh` command line and its help

Game: `game.ldh` at `/Users/ben/dx/2026-11-27/platformer`.
Everything below was done with the `ldh` help text in this environment,
`gbcli 0.2.0` and the README in this folder. I did not run `git` or `job`.

## What was clear

- **`ldh` with no arguments** is a good front page: it names the verbs,
  says which are built, shows the first command to run, and points at
  `ldh help`, `ldh help recipes` and `ldh help <CODE>`. I started there
  and never needed a separate manual.
- **`ldh help`** is a useful index. The topics I used most were
  `types`, `numbers`, `scripts`, `waiting`, `actors`, `scenes`, `events`,
  `input`, `drawing`, `pixels`, `text`, `tests`, `std.platformer`,
  `std.framing`, `traps`, `codes`, `exit-codes`, and `recipes jump`,
  `recipes scroll`, `recipes score`.
- **`ldh help recipes jump`** was directly usable. Its `std.platformer`
  example (Body, State, `control`, `step`, a cell-8 map with `solid:
  [block]`) became the core of this game almost unchanged. The recipes
  are the single most useful page in the tool.
- **`ldh help std.platformer`** lists every type, constant, fn and proc
  with the units called out (`fx` velocities, `px` positions, box
  defaults `box_x: 2, box_y: 1, box_w: 12, box_h: 15`). It is enough to
  write a platformer without reading any source.
- **`ldh <verb> --help`** gives usage, flags, exit codes and a worked
  example. I used `check`, `test`, `run`, `build`, `measure`, `budget`,
  `trace` and `fmt` this way. The exit-code tables are consistent with
  `ldh help exit-codes`.
- **Diagnostics are excellent.** Every error prints
  `FILE:LINE:COL[ in ITEM]: error[CODE]: message`, then a `remedy`, and
  often a `fix:` line naming the exact replacement. Example:

  ```
  game.ldh:19:65 in let HERO: warning[W-INEXACT-LITERAL]: 0.35 is not exact in fx; using 0.3515625 (90/256); neighbor 0.34765625 (89/256)
  remedy: write 0.3515625, the value it stores (ldh fix writes it), or the neighbor if that is what you meant
  fix: game.ldh:19 0.35 → 0.3515625
  ```

  `ldh help W-INEXACT-LITERAL` (via `ldh help <CODE>`) explains it. This
  is as good as compiler feedback gets.
- **`ldh test --on both`** prints one row per test with `interp:` and
  `rom:` columns, then a summary line. It told me immediately when the
  ROM diverged. It ran 12 tests on both machines with no flags beyond
  `--on both`.
- **`ldh measure`** is a first-class tool, not an afterthought. It found
  a real problem I did not know I had (287 of 388 Play ticks over the
  17,556-cycle frame) and named the costliest routines with M-cycle
  figures. It led directly to the `edits` → `ram` map change and the
  cheaper slime patrol.
- **`ldh trace`** (one JSON record per tick, `--state` names like
  `actors.Hero[0].pos.x`) made the movement, camera and death behaviour
  legible without a debugger.
- **`ldh fmt --check`** exits 1 when a file is not canonical and prints
  the file; `ldh fmt` rewrote only two long lines and kept the map
  literal and `//` comments exactly. Good.
- **`ldh budget`** gives ROM by bank/class and WRAM/HRAM; `ldh budget
  --rom` and `--wram` select one. The numbers matched what the build
  actually produced.
- **`ldh run --shot`** and **`ldh run --on rom --shot`** both wrote
  160×144 PNGs. The ROM path also prints a pixel fingerprint
  (`pixels ecfa67224ebe656b`) so two runs can be compared. The
  interpreter's shot and the ROM's shot looked the same.
- **`ldh run --state`** prints one row per field with names shared by
  `--trace`, and names unused keys at the end. Very clear.

## What misled me

- **`ldh` lists "help, doctor, version" as if all three exist.**

  ```
  ldh doctor
  ldh: not_built: ldh doctor is not built yet
  remedy: built verbs: help, check, lint, budget, ir, assets show, fmt, fix, run, test, build, trace, measure; `ldh` lists what each does
  ```

  `ldh version` gives the same `not_built`. I expected either a working
  version/doctor command or no listing on the front page. The front page
  is the first thing a new user reads; a "not built yet" entry there
  undermines the "built so far" list a few lines above.

- **Comments are not documented, and `#` is a syntax error.**

  I put `# How the hero runs and jumps.` above the `HERO` constant,
  because `#` is the comment character in `.pixels` files and in the
  `ldh help pixels` examples. Result:

  ```
  game.ldh:19:1: error[D-SYNTAX]: unexpected `#`; expected a token; no token starts with this character
  remedy: rewrite it as ldh help shows
  ```

  `ldh help` has no `comments` topic, no page mentions a comment
  character, and the error does not suggest one. Only `ldh fmt --help`
  mentions "Comments, map literals, strings ... stay as written". I
  tried `//` on a copy of the game and it was accepted. A one-line
  "comments are `//`" in `ldh help` (or in the D-SYNTAX remedy) would
  save a newcomer the guess. This is a CLI/docs issue as much as a
  language one; see `report-language.md`.

- **`ldh fmt --check` only prints a file name.** It exits 1 and prints
  `game.ldh`, with no diff and no count. That is enough to know it
  wants a rewrite, but not what would change. I ran `ldh fmt` on a copy
  and diffed it myself. A `--json` or a `-v` diff would help.

- **`--scene` is interpreter-only, and `--on rom` requires `--shot`.**

  ```
  ldh run --on rom --scene Play --shot x.png
  ldh: bad_request: --scene reads the interpreter, so --on rom does not take it
  remedy: `ldh help` and the verb's --help describe --scene
  ```

  Both restrictions are in `ldh run --help`, so they are documented, but
  they made it hard to inspect the ROM's level scene directly: I had to
  press Start and drive the game with keys to get the ROM to draw it.
  A `--scene` for `--on rom` (or a way to start the ROM in a scene)
  would make "look at the build" much easier.

- **The camera-streamer debug check has no code and no remedy.**

  ```
  ran 137 of 200 logic ticks; scene Play
  debug check in tick 137: the screen showed map column 5 before the camera streamer had drawn it: the camera moved faster than the write budget streams
  ```

  The condition is described in `ldh help drawing` ("a jump of five
  columns ... keeps up; showing a column before it is drawn stops ldh
  run"), but the message gives no `remedy:` line and no way to know the
  safe per-tick limit is about 8 pixels (a column and a half is ~12px,
  but I settled on 8). A remedy such as "move the camera at most 8 px a
  tick, or use `goto X` for a big move" would have saved a debugging
  cycle.

- **`ldh help` calls the docs page "drawing" but not "maps".** Map
  syntax (legend, cell, edits/ram, spawn) lives inside `ldh help
  drawing`. It is discoverable from `ldh help` only by guessing. A
  "maps" alias/topic would help; `ldh help recipes scroll` also covers
  it.

## What was missing

- A **comments** topic (or a line in `ldh help` / the D-SYNTAX remedy).
- A **map / legend spawn** topic. `ldh help drawing` shows `@: grass
  spawn Hero` but does not say that legend spawns happen only for the
  first screenful of a scrolling map, or that a legend-spawned actor
  moved far from its cell disappears. That limitation is a language
  bug/limit (`report-language.md`), but the help could at least warn.
- **`ldh doctor` and `ldh version`** are listed but not built.
- **A ROM-side `--scene`** (or a test-only "start at position" for
  `ldh run --shot`). Tests can `set Hero.pos`, but tests cannot write a
  PNG. To photograph the goal I had to temporarily change the spawn in
  the source.
- **A scaled screenshot.** `ldh run --shot` writes exactly 160×144.
  `gbcli pixels --preview` scales *art* 4×, not game shots. I used
  macOS `sips` to enlarge shots for inspection; an `--shot-scale` (or a
  documented converter) would keep that out of a user's workflow.
- **A comment-preserving `fmt --check` diff** (nice to have).

## Commands that worked first time

`ldh check`, `ldh test`, `ldh test --on both`, `ldh build`, `ldh budget
--rom`, `ldh budget --wram`, `ldh trace`, `ldh lint`, `ldh run --shot`,
`ldh run --on rom --shot`, `ldh fmt`. The only command-line errors were
my own (a `#` comment, a `--scene` with `--on rom`), and each produced a
clear message.

## Final numbers from the CLI

```
ldh test --on both
12 tests on both: 12 pass, 0 fail, 0 diverged, 0 skipped, 0 rom-only, 0 error

ldh budget
rom mbc5: 19,159 of 4,194,304 bytes, in 2 of 256 banks
  bank 0  12,231 of 16,384 (74.7%): code 9,654, tables 329, tiles 320, text 139, maps 1,789
  bank 1   6,928 of 16,384 (42.3%): code 6,928
wram 4,387 of 8,192 bytes (53.6%)

ldh measure --keys-file tools/keys-play.txt --logic-ticks 800
scene Play: worst tick 154, 14,315 M-cycles (81.5%), of 620 ticks
  display-off tick 6: 15,004 M-cycles (85.5%), exempt
  scene change at tick 5 to Play: 45,640 M-cycles (260.0%), exempt
scene Win: worst tick 629, 6,484 M-cycles (36.9%), of 171 ticks
  display-off tick 628: 11,006 M-cycles (62.7%), exempt
```

The keys file is a real winning playthrough: it reaches `Win` with 21
coins and 2 lives, from power-on, with no teleporting.
