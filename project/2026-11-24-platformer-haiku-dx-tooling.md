# Platformer build, DX report 2: tooling and assets

Date: 2026-11-24. The same agent as report 1. Game: `examples/haiku-platformer/`.
Tools: `ldh` (debug build), `gbcli` at `/opt/homebrew/bin/gbcli`, RGBDS through
`ldh build`. Report 1 covers the CLI text; this one covers art, gbcli, shots,
the ROM and the two interpreter-versus-ROM divergences.

## Art

- **Format.** A `.pixels` file is text with a `format gbcli-pixels 1` line, a
  `size W H` line, `color` lines and `rows X Y` blocks. `ldh help pixels` and
  `gbcli help pixels` document it, and it was clear enough to write by hand for
  one frame.
- **Why I wrote a generator.** Hero, walker and tile art is six 16x16 and 8x8
  frames, each a grid of characters. Typing that by hand and keeping every row
  the right width is error-prone, and I wanted the width checked. I wrote
  `examples/haiku-platformer/art/make_art.py`, which writes `hero.pixels`
  (stand, run1, run2), `walker.pixels` (w1, w2) and `world.pixels` (sky, ground,
  brick, coin, spike, flag). It asserts each row's width and each frame's height.
  Nothing in the toolchain builds `.pixels` from a description, so the script
  is the only way I found to make the art reproducible. Rerun it with
  `python3 art/make_art.py` from the game folder.
- **Checking the art.** `gbcli pixels <file>` reads a `.pixels` file and prints
  its size, colors and tile count:
  ```
  pixels path=examples/haiku-platformer/art/hero.pixels form=text size=48x16 colors=3 clear=1 tiles=8
  ```
  This worked for all three files. I did not use `--preview` (a 4x PNG), which
  the help describes for looking at art; it would have been the better check
  for readability, and I did not run it.
- **Colors.** Sprites use `.` as clear and the three grays `1` to `3`, since a
  sprite cannot show shade 0 (`ldh help pixels` says so). Tiles use `0` for white
  sky. This matched the DMG palette with no `palette` declaration.

## gbcli and shots

- `ldh run ... --shot FILE` writes a 160x144 PNG, which is the native size. At
  that size it is hard to judge the art, and `ldh run --help` has no scale flag.
  I looked at the shots at native size, which was enough to see the HUD, the
  hero, the platforms and the coins, but not enough to judge the sprites closely.
  Expected: a `--scale 4` (or similar) option for shots, so a human or an agent
  can read them.
- `ldh run --on rom --shot FILE` works, and says `ran 120 logic ticks on the
  ROM` and a fingerprint, which helped confirm two runs share a picture. I used
  it once (`/private/tmp/.../scratchpad/rom_stage.png`); the interpreter shot
  (`interp_title.png`) was the title.
- The ROM path needs `gbcli` on PATH or `LDH_GBCLI`. It was on PATH, so nothing
  had to be set.

## Build output

- `ldh build examples/haiku-platformer` wrote `build/haiku-platformer.gb`, with
  `.sym` and `.layout.json` named in its output, and a `.gitignore` of `*` in
  `build/`. It also left a `haiku-platformer.map` file that the build output
  does not list. The ROM is 32768 bytes. I did not check the size budget with
  `ldh budget --rom`, so I cannot say how much room is left.
- The build printed no warnings for the platformer. I did not time it.

## Divergences between the interpreter and the ROM

Both are toolchain bugs by the project's rule (a divergence between the
interpreter and the ROM is a bug), not game bugs. I did not fix them (they are
outside this task). Each one is a real `ldh test --on both` result. My workaround is
in the game, and the workaround is what made the suite pass.

1. **Animation frame counters.** With `sprite hero ... { run: [run1, run2]
   every 8 }` and `anim run` in the hero's `every frame`, the ROM and the
   interpreter disagreed on the frame index:
   ```
   O1 diverged "the last life ends the game"
     interp: pass, rom: diverged
     rom: at tick 9, actors.Hero[0].frame is 1 on the interpreter and 2 on the ROM
   ```
   With the hero's `anim` removed, the same kind of disagreement appeared for
   the walker's `{ step: [w1, w2] every 10 }` animation:
   ```
   O1 diverged "the last life ends the game"
     interp: pass, rom: diverged
     rom: at tick 11, actors.Walker[0].frame is 0 on the interpreter and 1 on the ROM
   ```
   So the disagreement is in `anim` itself, not in one sprite. Workaround: no
   `anim` at all. Each actor keeps a `u8` counter, advanced with `+%=`, and sets
   `frame = if (stride / 8) % 2 == 0 { run1 } else { run2 }` (the walker uses
   `/ 10`). Both executors then agree on every test. Expected: `anim` reads the
   same on both, or the `every` cadence is documented as ROM-only.

2. **`shown` after a scene change.** The win test first read
   `set outcome = Outcome.Won; tick 2; expect within 60: shown("LEVEL CLEAR")`.
   The interpreter passed at tick 19, and the ROM reported:
   ```
   G1 diverged "the flag clears the level"
     interp: pass, rom: diverged
     rom: at tick 19, shown("LEVEL CLEAR") is true on the interpreter and false on the ROM
   ```
   Widening the window did not help, so the screen read disagrees on the ROM
   after the cut fade into the Clear scene. I changed the test to read the
   `outcome` variable, which both executors agree on, and left the screen check
   out. Expected: `shown` agrees on both, since `ldh help tests` says the screen
   is read on both executors.

## Scratch probes

I used a scratch copy of the game under the scratchpad to probe questions the
tests could not answer directly (the walker count at tick 1, the walker count
after a teleport, and where a hurt came from). Each probe was a copy of
`game.ldh` with extra `expect` lines, run with `ldh test <copy> --only`. The
copies are not in the repo.

The tool gap: a test stops at its first failed `expect`, and `ldh run --state`
only prints the state at the end of a run. I did not use `ldh run --trace FILE`
(one JSON record per tick, per the run help), which would have shown every
tick's walker count and positions without the expect-and-stop cycle. I did not
try it, so I cannot say whether it would have answered the questions; I expect
it would have.
