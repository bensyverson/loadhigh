# Shmup build: language papercuts, requests and limits (2026-11-23)

Agent shmup93 built `examples/shmup` (Nova Lance) in LoadHigh. This report is
about the language and what the backend can carry; the CLI is in
[2026-11-23-shmup-dx-cli.md](2026-11-23-shmup-dx-cli.md), art and tooling in
[2026-11-23-shmup-tooling.md](2026-11-23-shmup-tooling.md).

The game is about 700 lines over seven files. The language held up: actors,
pools, handlers, `when`, records, rings and tables let the waves be data and
the boss a state machine. The limits that shaped the code were all about
size and speed on the ROM, and each forced a design the help never mentions.

## Limits that shaped the design

### `on hit` costs ROM for every pair of slots

My first draft had `on hit Shot as s` in four enemy kinds. `Play walk`
alone took 20,789 bytes, past a 16 KiB bank. Shrinking `pool shots` from 8 to
2 cut it to 9,569 (`ldh build`, the draft, with each size): about 140 bytes
per (shot slot, enemy slot) pair, whatever the handler's body. I replaced
shot hits with a `struck(…)` proc each enemy calls, one loop over `shots`.
Asks: say in `ldh help events` that a hit costs code per pair of slots; or
emit the pair test once, looped.

### A proc that spawns is copied into every caller

`fan()` spawned bullets; the boss alone called it five times, and each call
site carried the whole spawn loop. Procs without spawns stay single
routines. The fix was to queue: `fan()` pushes a `Volley` onto a
`ring<Volley, 8>`, and the scene's `every frame` spawns from the queue in one
place. The same pattern carries `Blast`s and the ship's `ouch` flag. It reads
fine, but nothing in the help predicts the cost, and the overflow remedy
("move code into procs") suggests the opposite.

### px arithmetic is slow enough to dominate a frame

One bullet's `pos += vel` plus an off-screen test took about 1,100 T-cycles
(`gbcli run --profile`, 12 bullets: `fly_all` 17,156 T in one tick). Twelve
bullets and eight lances are a fifth of the frame before anything else. What
helped was comparing screen bytes, not px:

    fn gone(p: v2) -> bool {
      return ((p.y as! u8) -% 144) < 104 || ((p.x as! u8) -% 160) < 88
    }

and the same `(x -% x0) < w` trick in the collision loop, which cut it from
about 4,100 to 2,400 T a call. Even so, the stage overruns the frame on 166
of 1,100 Play ticks under the bot (`ldh measure examples/shmup --logic-ticks
3000 --keys-file play.keys`), and on 1,703 of 4,993 at full power with an
invulnerable ship (a scratch copy with level 4 and no damage, same keys, 5,000
ticks). Asks, in order of payoff: cheaper codegen for `v2 += vel2` and px
compares; a documented screen-byte read (`pos.sx`, a u8) so the `as!` trick
is not needed; a cheaper `sprites cycle` (it was a third of the busy cycles,
so the game runs without it and may drop a sprite on a crowded line).

### std.shmup does not reach the ROM

`fan`, `burst`, `aimed`, `auto`, `advance` and `spiral` spawn into
`pool Projectile`, which the backend does not lower; `heading` and `bearing`
use built-ins it does not lower in a frame. I wrote my own: a 32-direction
table (`tables.ldh`), an arctangent from a quadratic per octant (`bearing`
in `shots.ldh`, within about 1/256 turn), and the volley queue. Ask: lower
the protocol spawn, or ship std.shmup in the shape that builds today.

### Other backend gaps I designed around

- `race`/`par` branches that `await`: the game-over check became
  `when lives == 0 { wait 90; goto Over }`, which is cleaner anyway.
- `rand` into a px: roll a u8, then `as px`.
- Nested `for` over pools: one loop per enemy instead of shots by enemies.
- Array rules over `sin`/`cos` do not fold: a script writes the literal
  table.

## Papercuts

- **Procs in expressions.** D-PROC-IN-EXPRESSION fired about eight times: procs that
  return a value (`struck`, `shmup.absorb`, `shmup.auto`, `rand`) are called
  in conditions constantly. `ldh fix` hoists, with names like `s2`. A value
  returning proc reads naturally in `if struck(…) > 0`; allowing a proc call
  as a whole condition would remove most of these.
- **Reserved and built-in names.** `saved` is reserved; `it` and `ticks` are
  built-ins, so `as it` and a parameter named `ticks` are refused. Natural
  names in a shmup; the codes are clear, but a list in `ldh help types`
  would let me avoid them up front.
- **`0 -% 16` as an argument** is D-LITERAL-RANGE ("does not fit u8"), though
  the aim recipe's `0 -% SPREAD` (a u8 constant) works. Constant folding
  treats two literals as an unbounded integer before the wrap.
- **`ring.size`** is D-CHECKER-GAP, though `ldh help types` lists it.
  `while true max 8 { let v = q.pop() else { break } … }` works.
- **Optionals in tests**: `expect shots[0]?.pos.y < 100` is refused; the
  `?? 200` form works and reads fine once known.
- **`hold a`** in a test needs `for N` or `until`; `hold a until
  shown("STAGE 1 CLEAR") within 900` turned out to be exactly right.
- **`center()` on an overlay row** shows nothing (both targets); `text … at`
  does.
- **A folder is one program** across files, which is how the game is split,
  but `use` is per file and no help page says either. I learned it by trying
  `use tables` (refused) and then a bare reference (worked).

## Requests

1. A per-statement cost view (the CLI report has details): every design
   change above began as a guess.
2. A stock 8x8 fixed font, and `font:` in the help.
3. Real `sfx` content, or the help pointing to std.sound for effects.
4. A high score that survives power-off was cut: ROM0 was at 96.1% (`ldh
   budget examples/shmup --rom`), and I did not try saving. A note on what a
   `save` costs in ROM0 would let a game plan for it.

## What I would tell the next author

Keep shot-versus-enemy collisions in a loop, spawn in one place, prefer
tables to `sin`/`cos`, compare screen bytes, skip `sprites cycle`, and run
`ldh build` early and often: `check` and `run` say nothing about the ROM.
