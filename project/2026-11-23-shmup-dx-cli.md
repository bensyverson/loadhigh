# Shmup build: feedback on `ldh` and its help text (2026-11-23)

Agent shmup93 built `examples/shmup` (Nova Lance, a vertical shoot-'em-up)
from `ldh help` alone, with `ldh` at `target/debug/ldh` (main at d5df7906) and
`LDH_GBCLI=/Users/ben/git/gbcli/target/debug/gbcli`. This report is about the
CLI and the help text; tooling and art are in
[2026-11-23-shmup-tooling.md](2026-11-23-shmup-tooling.md), the language in
[2026-11-23-shmup-language.md](2026-11-23-shmup-language.md).

The short version: `ldh help` taught me nearly the whole language in one
sitting, and `check`, `fix`, `test --on both` and `measure` are excellent. What
cost the most time was (1) things that check and run but do not build, found
one at a time at `ldh build`, (2) text that is invisible on the ROM unless an
undocumented header key is set, and (3) performance work with no breakdown
from `ldh measure`.

## What worked well

- **The help's shape.** `ldh help` lists 19 topics of about 70 lines, each with
  a complete program, its codes and its traps. Reading all of them (about
  1,600 lines) was enough to write a 600-line first draft that checked after
  three rounds of fixes.
- **Diagnostics with remedies.** Every `ldh check` error I hit named the fix:
  D-PROC-IN-EXPRESSION hoists the call, D-REF-ACROSS-WAIT says "declare it
  Boss? and narrow after the wait", D-OPTIONAL-RESULT shows the `let … else`
  form. The sprite-white refusal at build ("paints a color … shade 0, which no
  sprite can show on the DMG") explained the hardware rule in one line.
- **`ldh test --on both`.** Ten tests, including one that plays the whole stage
  (about 4,300 ticks) through the boss, agree tick for tick between the
  interpreter and the ROM. A test that calls game code is reported skipped on
  the ROM, with why. The failure output (`shown("STAGE 1") is still false
  after 20 ticks`) told me exactly what to look at.
- **The overflow messages.** `D-ROM-OVERFLOW: bank 0 overflows by 996 bytes:
  game.ldh:43:bullets spawn (1,285), …animation step (1,206), …` named the
  biggest items, which pointed straight at the pool size and an animation.
- **`ldh run --state`** printing raw fields was my debugger: it is how I found
  that level-4 volleys recycled every lance before it reached the boss.

## Problems, in the order they cost time

### 1. Text never appears on the ROM without `font:` in the game header

What I did: declared `font arcade fixed from "assets/fonts/arcade.yaff"`, as
`ldh help text` shows. `ldh run --shot` drew the text. The ROM drew a blank
screen, title included (`gbcli view tiles` showed the glyph tiles empty).

What I expected: one declared fixed font to be the font, or a check error.
`ldh help text` says "the built-in font is fixed, 8 by 8, ASCII 32 to 126",
but `ldh run --shot` warns "ldh-std ships no built-in font yet", and a game
with no font also builds a ROM with blank text.

How I got unstuck: grepped `examples/adventure` and found
`game Adventure { …, font: pixel }`. The `font:` key appears nowhere in
`ldh help`. Ask: document `font:` in `ldh help text`, and have `ldh check`
refuse (or warn on) a program that draws text with no game font, since the
ROM will show nothing.

### 2. Build-only gaps surface one at a time, after `check` and `run` pass

Each of these checked and ran, then stopped `ldh build` with exit 5, one per
build:

| Construct | Message |
|---|---|
| `par { await a() } with { await b() }` | "does not lower a `race` branch that awaits" (it was a `par`) |
| `std.shmup.fan/aimed/burst/auto` | "does not lower a spawn of a protocol yet" |
| `aim(...)` inside a proc | "a call of the built-in `aim` through a frame" |
| `std.shmup.heading` | "the built-in `rotated` through a frame" |
| `std.shmup.bearing` | "the built-in `angle_of` as a value" |
| `let bx: px = rand(40, 104)` | "a `rand` wider than a byte" |
| `[for i in 0..64: (sin(...) * 32) as i8]` | "an array rule over its name that does not fold" |
| `for s in shots { for d in darts { … } }` | "a nested `for` over a pool" |

The worst was std.shmup: `ldh help std shmup` presents the module as the
way to build this genre, and almost all of it (`fan`, `burst`, `aimed`,
`auto`, `advance`, `spiral`, `heading`, `bearing`) cannot reach a ROM. I
kept only `Shield`, `shield`, `absorb` and `fan_first`, and rewrote the rest.
Asks: mark interpreter-only std members in `ldh help std <m>`; give `ldh check`
(or `ldh lint`) a way to list every construct the backend would refuse, all
at once; and fix the `par` message to say `par`.

### 3. `ldh measure` gives the worst tick but not what it spent

The game first overran the frame on 1,990 of 2,222 Play ticks (`ldh measure
examples/shmup --logic-ticks 2400 --keys-file play.keys`, first draft). The
warning says "see the tick's top statements in the report", but no report
prints them, text or `--json`. I found the costs with
`gbcli run --profile --top 25` and by matching routine names (`S29_B0`) to
`build/shmup.map` SECTION comments (`["game.ldh:214:struck"]`). That showed
`sprites cycle` (CycleOrder) at a third of the run's busy cycles, a
multiply in `steer`, and px compares in the collision loop. Asks: the top
statements the warning promises, by source line; and an `ldh measure
--profile` that does the map lookup. After the fixes: 166 of 1,100 Play
ticks over (same command, 3,000 ticks; the bot dies at tick 1,100).

### 4. The bank-overflow remedy points the wrong way for spawning procs

"Move code into procs, which the plan places apart" is the remedy for the
Play bank overflowing. But a proc that spawns, or that takes an actor, is
copied into each caller (`ldh ir --json` lists only spawn-free procs under
`routines`), so moving `fan()` into a proc made the bank bigger, five copies
of a spawn loop in the boss alone. I ended with one spawn site fed by a
`ring<Volley, 8>` queue. Ask: say in the remedy which procs stay apart, or
place spawning procs apart too.

### 5. Asset lookup ignores `.pixels`, and songs want `assets/song/`

`sprite dot 8x8 (d)` looks only for `assets/sprites/dot.png`, though gbcli's
help says pixel text "is the same name with .pixels" and builds take either.
`from "assets/sprites/dot.pixels"` works, but `from` must come before the
frame list (`sprite dot 8x8 (d) from "…"` is D-SYNTAX), and no `ldh help`
page shows `from` on a sprite; only D-ASSET-MISSING's remedy mentions it.
For songs, `ldh` wants `assets/song/theme.song` while `gbcli help music` says
`assets/music/`. Asks: look for `NAME.pixels` beside `NAME.png`; show
`sprite … from "…" (frames)` in `ldh help drawing`; settle on one music
folder.

### 6. `sfx` has no way to make a sound

`sfx blip` checks, builds and plays nothing: `play blip` writes no sound
register (`gbcli run … --audio-log` reports `writes=0`). D-TONE-NOTE ("sfx
{name}: {note} is no note from C2 to C8") implies a tone syntax I could not
find. And `sfx blip bogus words here` checks clean, since each word declares
another effect. I made every effect with `std.sound` in procs instead,
which works well (the Play scene owns pulse1, pulse2 and noise, and the
song's wave bass plays on under them).

### 7. Smaller things

- `center("STAGE 1", 8)` on a `hud top 1 overlay 8` row shows nothing, on the
  interpreter and the ROM; `text "STAGE 1" at (6, 8)` shows. Found by a
  three-line repro program.
- `ldh check` needs gbcli once the game declares a font (`toolchain_missing …
  for ldh check`), surprising for a read verb. The message was clear.
- `ldh fix` applies its fixes and still exits 1 when other errors remain; the
  hoisted names (`s2`, `s3`, `s4`) always need renaming.
- `ldh build` names the ROM after the folder (`build/shmup93-font.gb` for
  `game F`), though `ldh build --help` says `build/<game>.gb`.
- `ldh new` is not built, but `ldh help recipes loop` starts with it.
- W-OAM-OVERSUBSCRIBED suggests `sprites cycle`; nothing says it can cost a
  third of the frame. Its help line could carry the cost, as `ldh help
  canvas` does for its drawing calls.
- `ldh run --keys` counts logic ticks and gbcli's `--keys` counts frames, so
  profiling a key script on the ROM meant replaying it by `wTicks` in a
  shell loop.
