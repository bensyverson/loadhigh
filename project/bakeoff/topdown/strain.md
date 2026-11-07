# Game 4 (top-down adventure room): strain report

Author: one agent, writing from `specs.md` §4 and `primers/` only. Files: `topdown.{tick,rules,json,ts,c}`.

These decisions apply to all five files, so the versions stay comparable:

- **Rooms.** Each room is a 20×16 literal. Room 1's locked door is two tiles wide (cols 9–10, row 0). Room 2's doorway is the floor gap at cols 9–10, row 15. Room 2's `@` sits just inside that doorway at (72, 104), so the map itself says where the hero arrives.
- **Transitions.** Leaving room 1 triggers on `hero.y < 8` (the hero has stepped into the open door's row). Leaving room 2 triggers on `hero.y > 104` (the hero's feet are in row 15). The hero returns to room 1 at (72, 8) facing down and arrives in room 2 facing up. That is A5's "facing away from the door".
- **Talking range.** "Facing the Old Man, within 4 px" means the hero's 16×16 box, shifted 4 px in its facing direction, overlaps his box. "Facing the sign" samples the tile 12 px ahead of the hero's center.
- **Door state.** `door_opened` is a flag that is re-applied with `settile` after each `load(room1)`, because `load` resets tiles to the literal.
- **Freezing.** Freezing during dialogue (and during fades, which the spec doesn't require but which is cleaner) uses one global: `busy` in Tick and JSON, `mode` in Rules and TS. C gets it for free from blocking calls.
- **Random walks.** The Old Man's random direction is `rand(0, 3)` mapped onto `up down left right`.
- **"Next step blocked".** This means `move()` reported `hitx`/`hity`, or the next step would overlap the hero.

---

## Tick

**INVENTED (6):** `tile_palette` (a GBC background palette per tile), `var room: map` (a map-typed variable), `fn name(args) = expr` (a pure helper), `held[d]` (a button read by a `Dir` value), `let x = await f(...)` (binding a multi-frame call's result), `Dir(n)` (an int to enum). **CANNOT:** none.

**Strained most:**
- **Freezing is not a language concept.** Every waiting loop in the Old Man needs `await until not busy`, including his idle wait. `await idle(rand(90, 120))` exists only because a plain `await 90` would keep counting during dialogue. One missed guard is a silent A2 failure. A `pause`/`freeze scope` construct, or a scene-level "suspend actors while", would remove four guards.
- **`await until cond` when `cond` is already true is unspecified.** Does it pass through in zero frames or cost one? My loops assume zero frames and add an explicit `yield`. If it costs a frame, the Old Man walks at half speed and the idle counts double.
- **Getting a result out of `dialog` is unspecified.** `let pick = await dialog(..., choice=[...])` is the only natural spelling, but the primer never shows `await` producing a value.
- **The Hero script is shared by both rooms but needs the current map.** That forced a map-typed global (`var room: map`) and a scene that must set it before `load()`.
- **The frame/flip computation is a 6-line `if` chain** (`let base = 4 / if facing == down ...`) because Tick has no conditional expression and no per-frame lookup table.

**Strongest:** the scenes read exactly like the spec. Room 1's script is `load`, re-apply the door, `await fade(in)`, `await until Hero.pos.y < 8`, `await fade(out)`, `goto Room2`. The talk task is the dialogue tree written as nested `if`s with `await dialog(...)`. YES/NO and the follow-up page take no state machine at all. The Old Man's loop (`await idle`, pick, `while steps > 0 ... yield`) is the spec's sentence.

**Confidence a compiler runs it unambiguously: 3/5.** The invented pieces are small and obvious. The real risks are `await until` timing, the order scripts run in within a frame (Hero vs. scene `when` vs. OldMan), and whether `load()` also chooses which map is displayed.

---

## Rules

**INVENTED (9):** `tile_palette`, `enum` (Rules has none), the `handle` type, `var room: map`, `fn`, rules continued over several lines, `pressed.dir` outside a grid rule, `held[d]`, `Dir(n)`. **CANNOT:** none.

**Strained most:**
- **Every multi-frame call becomes a hand-built state machine.** Fades and dialogue need `mode`, `topic`, `h` and `st`, plus 11 rules (`mode == talk => st = step(h)` / `st != running, topic == offer, st == 0 => ...`). The dialogue tree, three nested `if`s in Tick, is four rules whose correctness depends on **order**:
  - The `pressed.a` rules that open a dialogue must sit *above* the `step(h)` rules. Otherwise the A press that closes a dialogue reopens it on the same pass.
  - The "closing" rule must come before the "offer" rules. Otherwise the YES branch's new page closes immediately.
  - The Old Man's start-walk rule must precede his countdown rule, or every wait is a frame short.

  None of this is visible in the syntax. Each is a one-line comment away from a bug.
- **Calling `step(h)` is a side effect, but conditions should be pure.** So it lives in its own rule that writes `st`, which the following rules read. That reads like assembly.
- **"Blocked" needs a trick.** `move()` returns `{hitx, hity}`, but an effect list has no locals. The Old Man's "blocked" test relies on `move()` zeroing his single-axis velocity (`o.vel == (0, 0)`), a cleverness the next reader must decode. The hero's bump uses `move(...).hity` directly.
- **The scene-change timing is unspecified.** Does `scene = X` fire `enter` in the same pass, or on the next frame? I guarded with a separate `entering` mode so either works.
- **The "most recently pressed direction" needs five rules**: `pressed.dir` plus four fallback rules whose order sets priority.

**Strongest:** the per-frame physics and the rules that touch the whole world. The walk-cycle rules (one per facing), the door rule (`Room1: frame, ..., p.bump, p.facing == up, has_key, tile(...) == door_locked => ...`) and "the hero is blocked by any Old Man" (`Hero p, OldMan o, touching(...)`) are each one declarative line. Room-scoped rules (`Room1:`) give per-room behavior with no `if room == ...`.

**Confidence: 2/5.** It's mechanically clear, but the meaning depends on top-to-bottom order across sections, same-pass visibility of writes, and when `enter` fires. Those are three semantic rules the primer states loosely or not at all, and the program is wrong if any one goes the other way.

---

## JSON

**INVENTED (7 constructs, 5 marks):** `"//"` comment keys and `{"//": ...}` no-op events; `tilePalettes`; `held[d]`; `map` meaning the current scene's map; named args as sibling keys (`"solid"`, `"choice"`, `"color"`); a JSON array as a call arg (a list of page strings); `Dir(n)`. **CANNOT:** none.

**Strained most:**
- **Comments.** The primer is silent, and an INVENTED/CANNOT marking scheme needs them. `"//"` keys are a convention, not JSON.
- **Literal data inside expression strings.** `dialog` takes a list of strings, but args are expression strings. Without the array-arg invention it would be `"[\"It's dangerous to go alone.\", \"Want my key?\"]"`. Named args (`choice=`, `solid=`) have no defined place.
- **The order of triggers vs. resumed lists is unspecified.** The `press:a` list runs `dialog`, and the A that closes it could retrigger `press:a` on the same frame. I added `{"wait": 1}` before clearing `busy` and documented why; a reader can't tell whether that is needed.
- **Re-entrancy.** Can `press:a` start a second copy while the first is still waiting? Unspecified; guarded with `!busy`.
- **Facing tests are long expression strings.** For example `"abs(hero.pos.x + hero.facing.x * 4 - oldman.pos.x) < 16 && ..."`. There are no helper functions, only `scripts` (which don't return values), so the overlap test is written out three times.
- **Nesting.** The Old Man's walk loop is six levels of `[ { "while": ..., "do": [ { "if": ..., "else": [ ...`. It is easy to get the brackets right with a tool, and painful to review.

**Strongest:** the structure maps one-to-one onto the spec's nouns: two scenes with their maps, two actors, two scripts. The scene `init` lists are as linear as Tick's (`waitUntil hero.pos.y < 8`, `fade`, `goto`). `call ... as pick` delivers the dialogue choice, which Tick had to invent. It's also trivially machine-validated (`python3 -m json.tool topdown.json` passes).

**Confidence: 3/5.** Structurally unambiguous, but the expression sublanguage is underspecified (ternaries, `held[...]`, `it` in `any`), and so are trigger/list ordering and re-entrancy.

---

## Elm-TS

**INVENTED (4):** the `Handle` type, `palettes`/`tilePalettes` asset keys, `map.spawn(kind)` (a spawn character's pixel position), named args as a trailing options object (`fade("in", 16, { color })`, `dialog(pages, { choice })`, `move(o, map, { solid })`). **CANNOT:** none.

**Strained most:**
- **Same state machine as Rules.** `mode` / `topic` / `h` and a `switch` in `update`. The dialogue tree (`talking`) is a 3-branch function that re-arms `m.h`. It is less fragile than Rules because control flow is explicit (`switch` returns early, so the closing A cannot reopen a dialogue), but it is still a hand-rolled coroutine.
- **Maps vs. model.** `load(map)` "respawns its objects", but in the Elm architecture objects live in the model. So the legend's `spawn hero` needed an accessor (`room1.spawn("hero")`) to copy into the model. The primer doesn't say how map spawns reach the model.
- **`v2` is an object type.** TypeScript would alias `hero.vel = UNIT[d]`, and `move()` then zeroes a component of the shared constant. I wrote `setVel` to copy fields and assign `pos.x`/`pos.y` separately. Value semantics for `v2` is a real gap in the primer.
- **No integer division.** Tile lookup needs `(px / 8) | 0`; integer types are only aliases.
- **`h: Handle | null`.** There is no "no handle" value, so there are `!` assertions at each `step`.

**Strongest:** ordinary functions. `touching`, `setVel`, `interact`, `walkHero` and `wander` are named, typed, and testable one by one. The dialogue choice, door unlock and transitions are plain `if`s. No invention was needed for helpers, lookups (`Record<Dir, …>`), or conditional expressions. `view` cleanly isolates the DMG/GBC palette difference.

**Confidence: 4/5.** TypeScript semantics are fixed. The open questions are runtime-level: options-object spelling, `Handle`, `spawn`, `u8` wrap-around on `walk++`, and `v2` copy semantics.

---

## C

**INVENTED (4 groups):** `PALETTE()` + `tile_palette()`; runtime C types (`legend_t`, `map_t`, `v2`, `actor_t`, `hit_t`, `GBC`); `map_spawn(map, ch)`; C signatures for the runtime's named args (`move(o, map, solid, n)`, `fade(FADE_IN, 16, WHITE)`, `dialog(pages, n, choices, nc)`). **CANNOT:** none.

**Strained most:**
- **Every runtime type had to be guessed.** The primer gives function names but no structs, so `move(&player.a, ...)` presupposes an `actor_t` the primer never defines. The legend table can't be tied to a `MAP()` without knowing the macro's output.
- **Names collide.** `SPRITE(hero, ...)` claims `hero`, so game state is `player`. The runtime's `rand(a, b)` collides with GBDK's `rand()` from `<rand.h>` and `<stdlib.h>`, so `abs` must also come from `gbhl.h`.
- **`fx` is signed 8.8 (max 127.996), but screen x reaches 144.** `player.a.x = FX(144)` overflows. This is a primer/runtime bug, noted in the file, not worked around.
- **Single-string dialogue pages** need a `SAY()` macro with a static array, because C has no array literals in calls.

**Strongest:** blocking `dialog()`/`fade()` make the hard parts trivial. While `talk()` or `leave()` runs, nothing else does, so A2 ("nothing moves for 300 frames") and the fade timing hold by construction with no `busy` flag at all. The dialogue tree is as direct as Tick's, and each subsystem is a short function.

**Confidence: 4/5** that a C compiler plus a `gbhl.h` matching my guessed signatures runs it as written. The fx-range bug is real, but it is the runtime's.

---

## Cross-notation comparison

The spec's four stresses split the notations cleanly:

| stress | best | worst |
|---|---|---|
| sequential scripts (wander loop, typed text, fades) | Tick, C (blocking), JSON | Rules |
| dialogue with a choice | Tick, C | Rules (order-dependent state machine) |
| persistent flags / door across rooms | all equal (a flag plus a re-apply after `load`) | — |
| freeze while dialogue is open | C (free), TS/Rules (one `mode` gate) | Tick/JSON (a guard in every waiting loop) |
| DMG/GBC | all equal; all needed an invented tile-palette binding | — |

Tick and JSON share the waiting model and the same weakness. Waiting is per-script, so "everything stops" must be re-implemented in every script. Rules and TS share the no-waiting model and its weakness: every multi-frame call is a hand-rolled state machine. C escapes both because blocking freezes the world, but it pays with untyped runtime guesses and no help from the notation.

**For the next adventure game I'd write in Tick**, if it gained two things: a way to suspend a scene's actors (`pause actors while busy`, or `freeze` that takes a condition) and a defined `let x = await f()`. With those, the scripted parts — the talk tree and the door/fade sequence, which are what an adventure game *is* — read like the spec. That's the property that matters most for an agent writing and a human reviewing. Elm-TS is the safer runner-up: it is more verbose for dialogue and fades, but it was the least ambiguous and needed the fewest inventions that touched semantics.
