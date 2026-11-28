# report-language.md — the LoadHigh language

Game: `game.ldh` in this folder. It builds, and all 12 tests pass on the
interpreter and the ROM. This file is the list of language papercuts,
limits and requests I hit while writing it. Each finding says what I
tried, the exact behaviour or message, and what I expected.

> **Correction (2026-11-27, main thread):** finding 1's cause is not a spawn
> limit. A legend spawn arms as the camera reaches its cell (05 ▸ Spawn points
> in maps), and the 20-tick run never scrolled, so columns 23 and 25 were not
> armed yet; the Haiku pass established the same behavior. The real gap is that
> `ldh help` does not say it, already filed as `IudPTx`. Finding 2's x = 200
> disappearance is separate and is filed as a bug to reproduce.

## Findings

### 1. A map-legend spawn outside the first screen silently does nothing

**What I tried.** The jump recipe uses:

```
map level cell 8 legend { '.': sky, '#': block, '@': sky spawn Hero } ...
```

At that point the map was declared `cell 8 edits 64`. I put the hero's
`@` in the first row area (column 2) and it worked. To check a theory
about a later enemy, I moved the `@` along the same row (column 15, 19,
20, 21, 23, 25) and ran
`ldh run --scene Play --logic-ticks 20 --state`.

**What happened.** Columns 15, 19, 20 and 21 spawned `Hero`. Columns 23
and 25 produced no `Hero` at all: the state had the six `Slime` actors
and no `actors.Hero[0]` rows. There was no warning, no diagnostic and
no error. The map was 96 columns wide, the legend entry was still
`'@': sky spawn Hero`, and the map row was 96 characters. When I moved
the `@` back to column 2 the hero appeared again. I did not find any
`ldh help` page that says a legend spawn is limited to the initial
window.

**What I expected.** Either (a) the actor spawns when its cell is first
drawn/streamed in (a scrolling level is the point), or (b) a diagnostic
such as "a legend spawn beyond the first screen cannot be spawned" with
a remedy (spawn it from the scene script instead). Silently dropping the
actor is the worst option: the tests then fail with "no actor" and the
connection to the map legend is not visible.

**Workaround.** The hero and the slimes are now spawned from the
`Play` scene script:

```
spawn Hero(pos: (16, 104))
spawn Slime(pos: (216, 112), lo: 200, hi: 280) in slimes
```

The map legend no longer contains a `spawn` at all. This also gave me
control over the slime patrol bounds, which I needed for the frame
budget.

**Impact.** For a platformer this is the single biggest limit I found:
the natural way to place coins/enemies in a wide map is the legend, and
it only works for the first ~22 columns. Everything deeper must be
script-spawned with hard-coded pixel positions.

### 2. A legend-spawned actor vanishes if it is moved past x = 200

**What I tried.** While looking for a way to photograph the end of the
level, I temporarily added this to `Hero`'s `every frame` (the hero was
still spawned by the map legend, and the map was still `edits 64`):

```
if pressed.b { pos = (200, 96) }
```

and ran `ldh run --scene Play --logic-ticks 12 --keys "B@5" --state`.

**What happened.** At x = 199 the hero remained (`actors.Hero[0].pos.x
50944`, i.e. 199). At x = 200 the hero disappeared from the actor list
in the same tick, with `vars.lives` still 3 and no diagnostic. Walking
past x = 200 normally was fine (traces showed the hero at x = 221, 251,
etc.), and a hero spawned from the scene script and set to x = 200 or
x = 400 was fine. The boundary is exact: 199 works, 200 does not.

**What I expected.** `pos` is a position: assigning it should move the
actor, as `if released.b { pos = (76, 68) }` in `ldh help input` does.
If a map-spawned actor is tied to its streamed window, the language
should say so and/or keep the actor alive. The silent removal is a bug
or an undocumented limit; it also makes a checkpoint respawn suspect
(the reason I checked).

**Workaround.** Spawn the hero from the scene script (finding 1). With
that, `set Hero.pos = (400, 96)` and the checkpoint respawn in `hurt`
work on both machines (test T10).

### 3. A large camera jump stops the run, with no code or remedy

**What I tried.** A camera that simply follows the hero:

```
camera = (clamp(pos.x - 76, 0, 608), 0)
```

and, for a screenshot, `cam_x = 600` in one tick, or a checkpoint
respawn 300 px away in one tick.

**What happened.**

```
ran 5 of 30 logic ticks; scene Play
debug check in tick 5: the screen showed map column 76 before the camera streamer had drawn it: the camera moved faster than the write budget streams
```

`ldh help drawing` does say "a jump of five columns ... keeps up;
showing a column before it is drawn stops ldh run", so the rule is
documented. But the message has no `remedy:` line and no code (`D-...`)
that `ldh help <CODE>` could explain, and the safe rate is left as a
guess (five columns is 40 px; I used 8 px/tick).

**What I expected.** Either the streamer would catch up over a few ticks
(the display-off cut exists for exactly this), or the check would name a
remedy such as "move the camera at most 8 px a tick" and/or a code.
After a death, a camera snap back to the checkpoint is the obvious
implementation, and it fails.

**Workaround.** `cam_x` moves toward the target by at most 8 px/tick:

```
let want: px = clamp(pos.x - 72, 0, 608)
if want > cam_x + 8 { cam_x += 8 } else {
  if want < cam_x - 8 { cam_x -= 8 } else { cam_x = want }
}
camera = (cam_x, 0)
```

This is smooth in play and also makes the checkpoint respawn work.

### 4. Comments: `#` is a syntax error; `//` works but is undocumented

**What I tried.** A `#` comment above `let HERO`, then `//` on a copy.

**What happened.**

```
game.ldh:19:1: error[D-SYNTAX]: unexpected `#`; expected a token; no token starts with this character
remedy: rewrite it as ldh help shows
```

`ldh help` has no `comments` topic and no page names a comment marker.
`ldh fmt --help` mentions "Comments, map literals, strings ... stay as
written", which is the only hint that comments exist. `//` was accepted
and `ldh fmt` kept it.

**What I expected.** A comment syntax in `ldh help` (a `ldh help
comments` page or a line in the topic list), and a D-SYNTAX remedy that
says "comments start with `//`". This is a five-second fix for a
newcomer and a real papercut when the other file format in the toolchain
(`.pixels`) uses `#`.

### 5. `D-CHECKER-GAP` for a map/legend mismatch names nothing

**What I tried.** I removed `'@': sky spawn Hero` from the legend but
left an `@` in the map (a temporary edit). `ldh check` said:

```
game.ldh:29:1: error[D-CHECKER-GAP]: the checker cannot type this yet: a map cell whose character the legend lacks: level
remedy: write it another way for now: this is a gap in ldh check, not a rule of the language
```

**What I expected.** A normal diagnostic that names the character and
cell, e.g. "row 13 column 2 is `@`, which the legend does not name".
The message says "whose character the legend lacks" but not *which*
character or where; I found it with a Python scan of the map rows. Also,
reporting a checker gap as an `error` with no file/line precision is
confusing: the file/line is the map declaration, not the cell.

### 6. `edits` maps are much slower than `ram` maps for a map that fits in WRAM

**What I tried.** The map was `cell 8 edits 64` (the help's suggestion
for a big map). `ldh measure` on a playthrough:

```
scene Play: worst tick 330, 25,575 M-cycles (145.7%), of 388 ticks; 287 over the frame
  top routines in scene Play, tick 330 (M-cycles: own, with callees):
     10,677  36,144  runtime.asm:91 start-up (0 calls)
      9,633   9,838  maps.asm:19 map reads (27 calls)
      2,817   7,809  game.ldh:74 Slime.every frame (6 calls)
      1,839   5,380  <std>:0 platformer.touch (1 call)
```

Changing the map to `cell 8 ram` (96×18 = 1,728 bytes) and removing
`clear_edits(level)` gave:

```
scene Play: worst tick 129, 16,509 M-cycles (94.0%), of 143 ticks
```

Then replacing the slimes' two `platformer.solid_at` calls a tick with
fixed `lo`/`hi` bounds, and trimming the enemy count to five, gave a
final worst Play tick of `14,315 (81.5%)` over 620 ticks of a winning
run, with no over-frame ticks at all.
The scene change rose to 45,640 M-cycles (260%) because the 1,728-byte
RAM copy happens at scene start; that tick is display-off and exempt.

**What I expected.** `ldh help drawing` presents `ram` and `edits` as
alternatives for a map you write to ("ram keeps a copy in RAM, edits 64
keeps a log of 64 changes for a big map"). It does not say that reads
through an `edits` map are several times more expensive, nor that a map
that fits in WRAM should use `ram`. For a platformer, map reads happen
every tick (collision, touch), so this is a major difference. A sentence
in `ldh help drawing` or a `ldh budget` note would save a performance
investigation.

**Also a language question:** with a `ram` map, does a new scene start
reload the map from ROM? I inferred yes from test T12 (collect a coin,
game over, start again, the coin is back) and the test passes on both
machines. `ldh help drawing` says an `edits` log "lasts across scenes"
and `clear_edits` restores it; the `ram` reload rule is not stated.

### 7. Small papercuts

- **A pooled kind cannot be named alone.** `Slime.pos.x` in a test:

  ```
  game.ldh:221:12 in test T6: error[D-NOT-SINGLE-KIND]: Slime.pos: Slime has pool slimes, so Slime names no one actor
  remedy: iterate the pool, or unwrap its first: if let p = slimes.first
  ```

  Clear and correct. I used `slimes.first?.pos.x ?? 0`, which reads well
  and runs on both. No complaint, just a note that the remedy assumes
  the reader knows the optional-chain syntax from `ldh help types`.
- **Optional chaining in tests is lovely.** `let x0 = slimes.first?.pos.x
  ?? 0` worked on both. So did `set Hero.pos = (400, 96)`, `set lives =
  1`, `camera.x > 0`, `tile_at(level, 5, 14) == world.sky`, and
  `expect within 10: shown("GAME OVER")`. The test language is one of
  the strongest parts of the system.
- **`--state` shows the sound driver's internals.** After declaring two
  `sfx` effects, `ldh run --state` prints `vars.sound.cells[0]` …
  `vars.sound.cells[15]` on every run. They are harmless but they bury
  the game's own vars in the state output. A way to hide library vars,
  or naming them under `sound.*` rather than `vars.sound.*`, would keep
  `--state` readable.
- **`inout` of two fields to a proc is a little awkward.** `hurt` needs
  to write the hero's position and velocity:

  ```
  proc hurt(inout p: v2, inout v: vel2) { ... }
  ...
  hurt(&self.pos, &vel)
  ```

  This is documented and works, but a proc cannot reach an actor's
  `pos`; every helper that moves the hero needs both arguments. Not a
  bug; just a friction point.
- **`if` as an expression** worked in `let ahead: px = if dir < 0 {
  pos.x - 1 } else { pos.x + 8 }`. I added the annotation because the
  two branches are px; without it I did not test whether inference
  would find the type. Fine either way.
- **No recursion** is a non-issue here; the level logic is all loops and
  handlers.
- **`goto` from an actor's `every frame`** works (`if hit.exit { goto
  Win }`), which is what a platformer needs. Good.
- **`on hit` + `kill` + a bounce** works exactly as documented
  (`on hit Slime as s { if vel.y > 0 { kill s; vel.y = -3 } ... }`).
  The "correct" stomp test needed the handler order (handlers before
  `every frame`) to be understood; the docs say handlers run in written
  order, so I put `on hit` first.

## What worked well

- `std.platformer` is the right level of abstraction: `Body` for tuning,
  `State` for the kernel's memory, `control`, `step`, `solid_at`, and a
  `Hit` with `ground`, `exit`, `hazard`, `picked`, `pickup`. Variable
  jump is just `jump: -4, release: -1`; I did not have to write physics.
- `tileprops` `solid`/`pickup`/`hazard`/`exit` gave coins, spikes and
  the goal with no actor hitboxes: `settile(level, x, y, world.sky)`
  removes a coin, `hit.picked` counts it, `hit.exit` ends the level.
- `ram` maps + `settile` are a neat way to make a destructible level.
- `animtiles spin (coin, coin2) every 16` worked first time and makes
  the coins feel alive.
- `as`-casting, `-|` saturation and the checked arithmetic caught my
  mistakes early (`lives -|= 1`).
- `when lives == 0 { goto GameOver }` fires at scene start if the
  condition already holds, which made the game-over transition one line.
- `map` + `camera` clamping and `std.framing.centered` are exactly what
  a side-scroller needs; the only friction is the streamer rate above.
- The `ldh` diagnostics and `ldh test --on both` made a 12-test suite
  cheap to write and trustworthy.

## Summary of limits that blocked or shaped the design

1. Map legend spawns only work in the first screen (silent) — shaped the
   whole spawn strategy.
2. A legend-spawned actor moved past x=200 disappears (silent) — forced
   the hero to be script-spawned.
3. A camera jump stops the run — forced a clamped 8 px/tick camera pan.
4. `edits` maps are slow for per-tick reads — forced `ram` and a
   rewrite of the slime patrol.

Nothing in the game design itself was blocked: the platformer, variable
jump, scrolling, coins, stomping, hurt, checkpoint respawn, goal, lives
and game-over all work on the interpreter and the ROM. The four limits
above are the exact places where the language forced a workaround.
