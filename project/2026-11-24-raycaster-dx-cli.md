# Raycaster DX: the `ldh` CLI

Game: `examples/raycaster/` (agent raycaster100, 2026-11-24). Read: `ldh help`, the topics types, numbers, scripts, canvas, drawing, tests, hardware, input, text, std, std draw, and `ldh {run,build,measure,test} --help`. Also read examples/rogue and shmup file headers to learn that a folder of .ldh files is one program. Nothing from project/ or crates/.

## What worked
- `ldh help <topic>` pages are the right size and each ends in a program that checks. Canvas, numbers and tests pages answered nearly everything I needed.
- Error messages carry a remedy and often the exact fix: `D-LITERAL-RANGE ... use px for an operand of /`, `D-RESERVED-NAME ... suggestion: back -> back2`. I fixed most errors in one step.
- `ldh check` output of `rev file h-...` lines is noise when it passes; harmless.
- `ldh measure` prints routines with own/inclusive M-cycles; enough to see that drawing, not casting, was first the cost.
- `ldh test --on both` printing `interp: pass, rom: pass` per test is excellent confidence.

## Had to guess / misled
- `while max 24 { }` is a syntax error; it needs a condition: `while true max 24`. The scripts page shows `while c max N` but never an unconditional form. (Error was a plain D-SYNTAX "expected `{`" with a generic remedy.)
- `ldh build` / `budget` print the generic `toolchain_missing: gbcli speaks protocol 9, this ldh was built against 12` when `gbcli` on PATH is stale. Clear, but only because I had LDH_GBCLI set for other commands; `budget` needs it too and does not say it builds.
- `ldh run --shot` draws a canvas blank (the help says so), so a canvas game cannot be looked at from ldh at all. I looked at the ROM with gbcli directly: `gbcli run game.gb --session s --from boot --frames 300 --keys "RIGHT@100 -RIGHT@130" --shot x.png`. `--from power-on` silently ignored my keys (frame count since boot vs power-on); `--from boot` works. `ldh` has no ROM-screenshot verb; this is the biggest CLI gap for a visual game.
- `gbcli run --read ang` fails (no .sym loaded) even though ldh wrote raycaster.sym beside the ROM; I copied the ROM to a scratch folder so the .sym was not found. Reading a var by name needs `--sym`.
- `ldh build examples/raycaster` writes `build/` into the game folder; it is not gitignored (`git status` shows the .gb, .map, .sym, .layout.json as untracked). I deleted it before finishing.
- `ldh fmt --check` lists files and exits 1 with no hint of what differs; `ldh fmt` (no flag) rewrote them silently except for printing names.
- `--keys` ticks vs gbcli frames: ldh documents it well; gbcli's own `--keys` is frames, so numbers differ when moving between the two.

## Wishes
- `ldh run --shot` for canvases, or `ldh shot --on rom --keys ...` that wraps the gbcli recipe above.
- `ldh measure` per-tick table (`--per-tick`), not just the worst tick: I could not see the median or how many ticks idle cost.
- A `while true max N` example on `ldh help scripts`.
