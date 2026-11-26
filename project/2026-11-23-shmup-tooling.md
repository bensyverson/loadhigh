# Shmup build: feedback on tooling and asset creation (2026-11-23)

Agent shmup93 built `examples/shmup` (Nova Lance). This report covers art,
fonts, music, screenshots and profiling; the CLI is in
[2026-11-23-shmup-dx-cli.md](2026-11-23-shmup-dx-cli.md), the language in
[2026-11-23-shmup-language.md](2026-11-23-shmup-language.md).

## What I made, and with what

| Asset | Tool | Notes |
|---|---|---|
| 9 sprite sheets (ship, lance, orb, dart, pod, tank, boss, boom, item) | gbcli pixel text, by hand | `gbcli pixels FILE` to check, `--preview` to look |
| `arcade.yaff`, a bold 8x8 fixed font, 42 glyphs | YAFF by hand | `gbcli font FILE` to check |
| `theme.song`, a 2-order march | gbcli song text, by hand | `gbcli song FILE` to check |
| `tables.ldh` (bullet velocities, pod sway) | `tools/tables.py` | see below |

## Art: pixel text is the right format for an agent

Writing sprites as rows of characters with a legend worked first time, and
`gbcli pixels hero.pixels` catches a short row with its line and column. The
whole look (white background, ships in light gray with black outlines, enemy
bullets as black rings with a light core, the player's lances as narrow
black bars) came from three shades and a rule: no gray on gray.

- **The sprite-white rule** was taught by the build error, not by a doc I had
  read: sprites draw shades 1 to 3 only, since 0 is clear. The error message
  was good enough that this cost one build.
- **Looking at the result.** `ldh run --shot` writes 160x144, too small to
  judge. `gbcli pixels shot.png --preview big.png` makes a 4x copy with an 8x8
  grid, which is how I checked every screen; gbcli's own `--shot` is already
  4x. A `--scale` on `ldh run --shot` would save the step.
- **No transforms.** The boss is 32x32 and symmetric. Pixel text has no
  mirror, so I drew left halves and wrote a 20-line mirror script (kept in my
  scratch folder, then deleted once `boss.pixels` was the source). A `mirror`
  block option, or `rows … mirror`, would cover most symmetric sprites.
- **Asset lookup** wants `.png` unless the source names the file, so every
  sprite carries `from "assets/sprites/NAME.pixels"` (details in the CLI
  report).

## Font: the step nobody warns you about

The ROM shows no text at all until the game declares a fixed font and names
it in the header. There is no starter fixed font: `gbcli new` writes a
variable 2-6 px font, and D-FONT-NOT-FIXED refuses anything not 8 wide. I drew
42 glyphs (digits, capitals, `x`, `!`, `.`, and `=`/`-` as the shield gauge's
full and empty cells) in about 400 lines of YAFF. It reads well, but a stock
8x8 fixed ASCII font in ldh-std (the help already promises one) would remove
an hour from every new game.

## Music: easy to write, one folder mismatch

The song text format is pleasant: instruments, orders, and one pattern block
whose four columns show the channels side by side. `gbcli song theme.song`
validated it, and `gbcli run … --audio-summary` confirmed every channel sounds
(mixed -24.9 dBFS over 300 title frames). `ldh` wanted it at
`assets/song/theme.song`, while gbcli's help says `assets/music/`. In play the
scene owns pulse1, pulse2 and noise for effects, so only the song's wave bass
plays on under the game, which sounds intended.

## The generated tables (`tools/tables.py`)

`ldh build` does not fold `sin` and `cos` inside an array rule, so
`let DIRS: vel2[160] = [for i in 0..160: (cos(…) * s, sin(…) * s)]` runs on the
interpreter and refuses at build. Computing velocities at run time was the
single most expensive thing in the first draft: two tanks firing rings of 8
on one tick took 58,090 M-cycles, 3.3 frames (`ldh measure examples/shmup
--logic-ticks 2400 --keys-file play.keys`, the draft with `heading()` per
bullet). So `tools/tables.py` writes `tables.ldh`: 32 directions at five
speeds, the player's three lance vectors, and a 64-step sway, every value a
whole number of 256ths. It is the only script in the game. It emits
`ldh fmt`-clean text (two pairs a row), so `ldh fmt --check` stays quiet.

## Profiling: possible, but by hand

`ldh measure` gives each scene's worst tick and a count over the frame. To
find out why, I used:

1. `gbcli run build/shmup.gb --profile --top 25 --frame-budget`, which ranks
   routines by exclusive cycles and lists lag frames.
2. `build/shmup.map`, whose SECTION comments name the source
   (`["game.ldh:214:struck"]`), to turn `S29_B0` into a proc.
3. A shell loop that replays `play.keys` by logic tick (`run --until
   'u16[$C001] >= T'`, then `--keys`), since gbcli's `--keys` count frames and
   a lagging game drifts from `ldh`'s tick numbers.

That found every win, ranked by the first profile (700 frames, the first
draft): `sprites cycle` (CycleOrder, 11.1M of 33.5M busy T-cycles), the
per-tick projectile loop, the shot-against-enemy loop, and a fixed-point
multiply in the ship's movement. The whole loop should be one verb: `ldh
measure --profile` with source lines.

## Screenshots used to check readability

Taken with `ldh run --shot` and gbcli `--shot`, viewed at 4x: the title
(boss and ship emblems, blinking PRESS START), the HUD (`0003000 P4 x3 S`
and a solid gauge), a dart wave, and the boss with the shield up. Bullets
read clearly against both the white field and the boss's dark body; the
shield's dotted ring reads around the ship.
