# Game 6 (scrolling platformer): strain report

Four versions of specs.md §6, written only from `primers/` (common, tick, rules, elm, c):
[scroller.tick](scroller.tick), [scroller.rules](scroller.rules), [scroller.ts](scroller.ts) and [scroller.c](scroller.c). All four share one design, so the differences come from the notation and not from game choices:

- **The same two 128×17 maps** come out of one generator, abbreviated with `{c*n}` (written out in full in C, which has no repeat syntax). Every row expands to 128 columns. Each level has 8 coins, 4 walker spawns, a checkpoint, spikes, a water pit, one-way platforms, a 2-tile door and two lifts. Level 1 has a horizontal lift over water and a vertical lift up beside an 8-tile wall. Level 2 has two horizontal lifts over a 30-tile water pit.
- **The camera** keeps a dead zone of 64–96 around the hero's center (`x + 8`) and is clamped to 0..864. It is updated after the hero moves, so X1 holds on the frame it is drawn.
- **Spawning** happens when a spawn cell is within 2 tiles of *either* screen edge but not on screen, and also anywhere in that band on the frame after a camera cut. A walker is removed when it is 4 tiles beyond *either* edge. A squashed walker marks its spawn as gone for good.
- **Lifts** are one-way from above, like `=`. A lift carries its rider through `move()` so it can't push the rider into a wall, and turns around at either end. Riding is order-independent: whichever of lift and hero runs first in a frame, the hero ends up on the lift's top. I checked this with a small simulation: 120 frames standing on the horizontal lift (X5), and 400 frames on the vertical one through both turnarounds.
- **Game 3's feel numbers carry over unchanged** (F1–F8 arithmetic): buffer 5→0 so a press up to 4 frames before the grounded frame still jumps, coyote `air <= 6`, and the jump frame replaces gravity.

## Tick

**Inventions (7) and CANNOT (1).**
- `tiles … bank auto` (common.md gives `bank` only to maps).
- `var cur: map`: a variable of map type.
- Legend `point`, a cell marker that places nothing, read with `point('A')`.
- Legend spawns with field initializers and `in pool`: `'a': spawn Lift(end=point('A')) in lifts`.
- Actor `pos` is in map space once a camera is set, and the runtime subtracts the camera and the HUD band.
- `x in [a, b]` and `kind in tiles_under(...)` as membership tests.
- `riding: Lift = none`: an actor-reference field.
- CANNOT X7.

**Strained most.**
- **Procedures that change state but don't wait.** `fn` is pure, and `await task()` costs at least a frame. So the four-line carry (`let v = Hero.vel / Hero.vel = step / move(Hero…) / Hero.vel = v`) is written out inside `Lift`, and could not be shared with anything else.
- **Name collisions.** `ground` is both a tile and the obvious field name, and `dead` is both a sprite frame and the obvious flag. The fields became `grounded` and `downed`. Tick has one flat namespace for tiles, frames, sfx and fields.
- **Order across actors.** The order is spawn order, which a map legend doesn't let the author control. I designed the lift carry so it doesn't depend on order rather than rely on it. The `fresh = 2` countdown exists only because I can't tell whether a spawner runs before or after the hero in the frame of a cut.
- **Restarting the scene for a level change** (`cur = level2; goto Play`) assumes that going to the current scene restarts it. The primer doesn't say.

**Strongest.**
- **The `Spawner` actor.** Its whole lifecycle is six readable lines: `await until near(pos.x)` → spawn → `await until w.flat or far(w.pos.x)` → die or kill and loop. Spawning by camera, removal by distance and "squashed never respawns" are each one line. Persistence across scrolling is free, because the spawner is an actor that lives as long as the level.
- **The death sequence.** `race: loop … --- await 90` reads exactly like the spec.
- **Squash timing.** `frame = squashed / await 30 / kill` gives exactly 30 frames.

**Confidence a compiler runs it unambiguously: 3/5.** The physics is unambiguous. The open questions are where actors are drawn in space, whether `goto` can re-enter the current scene, and when `await until` is tested relative to the scene's handlers.

## Rules

**Inventions (9) and CANNOT (1).**
- `tiles … bank auto`.
- `var cur: map`.
- Legend `point` and field initializers on a legend spawn.
- Rules continued on indented lines.
- Objects in map space under a camera.
- `in` as a membership test.
- `Cell c in cells_under(...)` as a binding over a list.
- `count(Walker)`, needed because a failed `spawn` is silent while the spawner's state must only change when the spawn succeeds.
- CANNOT X7.

**Strained most.** Order is meaning, and two rule pairs are correct only in one order:
- **The doors.** The level-2 door rule must come before the level-1 one. Otherwise the level-1 rule sets `cur = level2`, and the level-2 rule sees `door_open` in the *same cell* of the new map and declares a win.
- **The last life.** `dying done, lives == 1` must come before `dying done, lives > 1`. Otherwise the decrement from 2 to 1 makes the game-over rule fire as well.

Both bugs are invisible at the rule level, and I caught both only by tracing the pass by hand. Other strains:
- **Per-frame flags.** `h.jumping` has to be computed in one rule and read by the next two, because effects can't branch.
- **Scene changes.** `scene = Play` from inside Play is not a change, so level 2 needs a dummy scene, `Next`.
- **Long rules.** The walker's ledge probe needs a ternary nested inside `tile(...)` nested inside a membership test.
- **No `fn`.** The band and dead-zone arithmetic is written out inline.
- **No way to sequence "after the move, check the lift".** It is three rules sharing hero fields (`feet`, `grounded`, `riding`) that exist only to pass values between rules.

**Strongest.**
- **Spawners.** `Spawner s, s.state == READY, <band>` and the `Walker w, Spawner s, s.pos == w.home` join are compact, and declarative in a way that fits "activate when within 2 tiles".
- **Timers.** The `dying` timer plus `dying done` covers the 90-frame wait without a hand-written counter.

**Confidence: 2/5.** It depends on undefined semantics: effects running in sequence within one rule, `enter` firing for a scene that was just re-entered, when a timer decrements within a frame, and how `emit` in pass 1 relates to pass 2 for `Died`. The two order traps also mean a correct compiler can still run the wrong game if someone reorders the file.

## Elm-TS

**Inventions (9) and CANNOT (1).**
- `animtiles` and the tiles `bank` written in `assets()`.
- `Map(…, { bank })`.
- common.md's keyword arguments written as an options object (`{ solid, oneway }`, `{ layer }`).
- `.has` on the tile-kind set.
- Model fields that reference other model objects (`riding: Lift | null`, `home: Spawn`).
- A template string in `v.text` (the subset allows only literal strings).
- The shape of `v.map`'s camera argument.
- `int()` to truncate a `pos`.
- CANNOT X7.

**Strained most.**
- **Value versus reference.** `v2` is a TypeScript object, so `pos: s.pos` *aliases* the map's spawn record, and the walker would then move the map's data. `const v = h.vel` aliases the hero's velocity, which `move()` then zeroes. I needed a `cp()` helper and explicit copies in five places. The primer doesn't say whether `v2` behaves as a value. C gets this right for free with struct assignment.
- **Map persistence lives outside the model.** `settile(map, …)` and `load(map)` mutate a module-level `Map`, so "pure-ish update over a model" isn't true for the most important persistent state in this game.
- **Screen space is the author's job.** `view` draws sprites in screen pixels, so the author must know the HUD band offset (`+ 8`) and must floor both sides (`int(p.x) - int(camx)`). Flooring only the difference makes sprites jitter 1 px against the background. Tick and Rules hide both facts behind an invention.

**Strongest.**
- **Update order is plain code.** `stepLifts → stepWalkers → stepHero|stepDeath → follow → stepSpawns` makes every ordering question visible and local, and the comments read as the spec.
- **`Pool.spawn` returns false**, so "spawn, then mark live only if it worked" needs no invention.
- **Lift endpoints are ordinary spawn records** (`lift_a`/`end_a`), paired in a few lines with nothing invented.

**Confidence: 4/5.** It is ordinary TypeScript semantics, apart from the invented spellings and the `v2` value/reference question.

## C

**Inventions (4) and CANNOT (1).**
- One block of signatures for common.md calls that use keyword arguments or sets: `move`, `tiles_under` as a bitmask, `cells_under` into a buffer, `text` with a layer, and frame constants named `<sprite>_<frame>`.
- `ANIMTILES(...)`.
- `map_t` remembers its ROM bank.
- `MAP()` exposes its spawn cells in `m->spawns[]`.
- CANNOT X7, with the escape hatch sketched: `set_bkg_submap` in VBlank after `SWITCH_ROM`.

GBDK's own `#pragma bank 255` and `BANKREF` are real and not counted. I also assumed, without marking it, that `text()` decodes the UTF-8 `♥` and `●`.

**Strained most.**
- **Bulk.** The maps are written out in full (34 lines of 128 characters) because C string literals can't repeat a character.
- **Banking needs a separate file per level.** A single-file listing can only say so in a comment.
- **Fixed point is noisy.** `POS(16)`, `FX(0.25)` and `PX(...) >> 3` appear on most lines. The `CELL_POS` macro is easy to get wrong.

**Strongest.**
- **Value semantics and explicit order.** `vel2_t v = hero.o.vel; … hero.o.vel = v;` is a correct carry in three lines.
- **Blocking.** `end_screen()` simply blocks.
- **The only real escape hatch.** C is the only version that could take over streaming itself if the runtime's streamer were wrong.

**Confidence: 4/5.** The C is unambiguous; the invented signatures are the only gap.

## Focus: camera, streaming, banking and map persistence

**What the author has to say:**
- the camera rule: the dead zone and the clamp, which is game feel;
- which tiles change at run time (`settile`);
- where spawns are, and the band that triggers them;
- that a level is big enough to bank (`bank auto`, or a pragma in C);
- when a camera move is a **cut** rather than a scroll.

**What the runtime should own:**
- column streaming and its order within VBlank;
- where persistent edits live (a RAM copy or an edit log, since ROM can't be written);
- bank switching for `tile()` and the streamer;
- drawing actors relative to the camera and the HUD band;
- tile animation.

All four notations got the first group across with almost no ceremony, which is the point of `camera()`/`show()`. X3 is free: coin persistence is just `settile` plus common.md's "writes persist even when the cell is off-screen".

**`camera()`/`show()` hide too much in one place: cuts.** Respawning at a checkpoint, and loading level 2, move the camera by a whole screen. That is about 340 tile writes, far over any per-frame budget. No notation can tell the runtime "this is a cut; blank or fade while you redraw". So whether X2 and X7 hold on those frames is entirely up to undocumented runtime behavior. I deliberately added no fade, to stay within the spec, so the problem stays visible.

**X7 can't be checked or influenced from any notation.** None of them can name the budget (common.md gives no number), query it, or rank writes (HUD text, `settile`, door tiles, columns) against it. The best an author can do is avoid needless writes. All four redraw the HUD only when it changes, and Tick/Rules/Elm *assume* the runtime skips unchanged cells. Hence a CANNOT for X7 in every file. X2 can be *influenced* only by not cutting and by keeping speeds under 1.5 px/f. Checking it belongs to gbcli.

**Streaming leaks in one place.** The spawn band (2 tiles) and the removal distance (4 tiles) are defined relative to the camera. So every notation keeps its own `camx`: common.md has a setter, `camera()`, but no getter.

**Riding a moving platform and the model of time and order:**

| Notation | How riding fit |
|---|---|
| Tick | Actor order is implicit (spawn order), so I made the carry order-free: the lift carries whoever has `riding == self`. It works, but the reasoning is subtle and lives in my head, not the code. |
| Rules | The carry is a rule placed above the lift's move rule. Correct, and the dependency is visible only as rule position. |
| Elm-TS, C | The explicit call order made it trivial: lifts, then the hero. Riding is one field, and the carry is three lines. |

## Which notation next

**Elm-TS.** For a game whose hard parts are ordering (lift → hero → camera → spawn) and data (maps, spawn tables, pools), explicit call order and ordinary data structures beat Tick's scripts. Rules' order-is-meaning model produced two silent bugs here. I would borrow Tick's one big win: a spawner as a small waiting script. In Elm-TS that is the `Spawn.state` enum, which is close enough. Elm-TS needs value-type `v2` and a stated drawing space before it is comfortable.
