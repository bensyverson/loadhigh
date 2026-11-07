# Shmup (game 5): where each notation strained

Written by one agent from `specs.md` §5 and the six primers only. I didn't read the pong or sokoban examples or the notes. Sizes come from `wc -l`/`wc -c` on each file, and each file includes the same 32-row star-map literal:

| file | lines | bytes | INVENTED | CANNOT |
|---|---|---|---|---|
| shmup.tick | 279 | 7,322 | 4 | 0 |
| shmup.rules | 156 | 8,678 | 4 | 1 |
| shmup.json | 273 | 12,313 | 5 | 0 |
| shmup.ts | 307 | 11,208 | 5 | 0 |
| shmup.c | 354 | 12,975 | 4 | 0 |

## Gaps every notation hit (runtime/spec, not notation)

These show up in every file, so they say more about common.md and the spec than about any one notation:

- **`window(row, rows=n)`**: the spec puts the HUD on the window layer at the *top*. common.md's `window(row)` only shows the window "from row down", so a top HUD would cover the whole screen. Every file invents a band form. (Real hardware needs a mid-frame window toggle to do this.)
- **Zero-padded number text** (`SCORE 001200`): common.md's `text(s, …)` takes a string. Tick, Rules, JSON and Elm-TS invent `text(n, …, digits=6)`. C formats the digits itself.
- **fx range**: common.md's `fx` is ±127.996, but screen x reaches 160 and y 144. The four high-level files note this and assume the compiler widens positions. C can't paper over it (see C below).
- **Text on a scrolling background**: `center("PAUSE", 8)` writes background row 8, which scrolls away with the stars. Every file computes the row now visible, `(sy/8 + 8) % 32`, and repaints the stars afterward (`load(stars)`), except Elm-TS, whose declarative view drops the text by itself. Nobody needed an invention here, but every author has to notice it.

## Tick

1. **INVENTED**: `pool enemies: Dart|Turret|Boss[8]`, a pool shared by several actor kinds whose name works where a Kind does (`any(enemies, …)`, `on hit`); `window(0, rows=1)`; `text(score, …, digits=6)`; `await freeze(until pressed.start)`, an open-ended freeze in which frozen frames don't count toward any `await`. **CANNOT**: none.
2. **Strained most**:
   - *Pause.* Tick can wait, but it has no way to suspend *every* script and handler for an unknown length of time. `freeze(frames)` almost fits, so I invented the open-ended form. The semantics it needs (frozen frames don't advance `await 20`) are exactly what H8 tests.
   - *Boss flash.* `on hit shots as s: … pal = flash; yield; pal = 0` waits inside an `on` handler. The primer never says a handler may wait.
   - *Edge vs. level.* `on hit` is edge-triggered (`when overlaps` becomes true). A ship still sitting inside an enemy when its invulnerability runs out would never get hit, so the ship uses a level test instead: `await until invuln == 0 and (any(enemies, overlaps(self, it)) or …)`.
   - *Small unknowns.* Does `every 45` first fire at 0 or at 45? Is `frame` a name (`frame = bank`) or an index (`frame = f`)? I used both. Is `for i in 0..5` exclusive? I assumed so. Does a failed `spawn` return something falsy? `if spawn Shot(…)` assumes it does.
   - *One Start press.* `await Start` → `goto Play` → Play's `on Start:`. Can one press both start and pause the game? The primer doesn't say.
3. **Strongest**: the waves, the boss and death are stories, and Tick tells them as stories. The wave section reads like the spec's table: `await wave(360)`, two spawns, `await wave(600)`, `spawn …; await 15`. The "later of time or previous wave cleared" rule is a one-line task. Boss phases are `race:` { fire loop } --- { `await until hp <= 15` } followed by phase 2, which makes H5 obvious. Death → explosion → respawn → invulnerability is a linear loop in the ship. It's the smallest file by bytes.
4. **Confidence a compiler runs it unambiguously: 3/5.** The structure is clear. The waits inside handlers, `every N` phase and scene-change edge semantics need rulings.

## Rules

1. **INVENTED**: `group Enemy = Dart Turret Boss`, a kind group that binds any member, can read fields common to all members, and can carry a pool cap; `overlay Pause over Play`, which keeps Play's objects, runs no Play rules, holds every timer and skips `enter` on return; `window(0, rows=1)`; `text(score, …, digits=6)`. **CANNOT**: `shoot-sfx`. `sfx shoot` plays on every fire attempt, even when the 4-shot pool is full, because nothing can test whether a spawn succeeded and no count exists.
2. **Strained most**:
   - *Rule order is semantics.* A rule sees the effects of every rule above it in the same pass, so I had to order rules by hand against cascades:
     - the wave-start rules run latest-state first;
     - the V-wave step rules run `step == 2`, then `1`, then `0`, because a `gap done` that stays true for the whole pass would otherwise fire all three steps in one frame;
     - `Pause: pressed.start` sits above `Play: pressed.start`, and both sit above `Title: pressed.start`, so one press can't run title→play→pause→unpause.

     None of this shows in the text. Whether `gap done` stays true for the whole pass after the timer is restarted isn't specified either.
   - *Sequencing.* The four-row wave table became 3 state variables (`wave`, `step`, timer `gap`) and 10 rules.
   - *Pause.* Timers count down on their own, so pause can't be a guard condition. Solving it took a new scene concept.
   - *Long effect lists.* With no local `let`, the boss's 3-way spread is one rule of more than 300 characters that repeats `aim(b.pos + (16, 16), s.pos + (8, 8), 1.5)` three times.
   - *Per-object timers.* `timer` is global only, so per-object cadence uses `age % 45 == 0`.
   - *No start scene.* The primer has no `start` declaration, so I assumed the first scene listed starts the game.
3. **Strongest**: per-frame physics and collision are one line each. `hit Shot s, Enemy e => kill s, e.hp -= 1`, the death rule `frame, Enemy e, e.hp == 0 => kill e, spawn Boom(…), score += e.pts`, and the invulnerability blink in one rule are as dense as anything here. Boss phases are just conditions on `hp`, so H5 is re-checked every frame and can't lag. It's the shortest file by lines.
4. **Confidence: 2/5.** Correctness rests on rule-order and same-pass event semantics that the primer states only loosely. A reader can't see the ordering constraints, and an edit can silently break them.

## JSON

1. **INVENTED**: `"//"` comment keys and `{"//": …}` comment events (JSON has no comments, and the experiment requires inline markers); top-level `"pools"` shared by several actors, with `"pool": "enemies"` on an actor; `window` rows; `text` digits; `{"freezeUntil": "pressed.start"}`. **CANNOT**: none.
2. **Strained most**:
   - *Strings inside strings.* Expressions are strings, so a string literal is a quoted string inside a string: `"args": ["\"PAUSE\"", "(sy / 8 + 8) % 32"]`. Frame names (`"dpad.x == 0 ? center : bank"`) and named arguments (`"layer=win"`) are smuggled in the same way.
   - *Script context.* `{"script": "enemy_hit"}` relies on `self` and `other` passing through to a named script, which the primer doesn't say.
   - *Hit triggers.* `hit:<actor>` names one template, so the ship needs four hit lists (`ebullet`, `dart`, `turret`, `boss`). Whether `hit:` fires on contact or on every overlapping frame decides whether H7 and post-invulnerability contact behave.
   - *No race.* The boss's phase logic moved from a script into `update` as a countdown state machine (`cd`, `entered`). The entry stayed in `init`, so one actor's behavior is split across two triggers.
   - *Overloaded fields.* `"pool"` is an integer in the primer, and mine overloads it with a string.
3. **Strongest**: the Play `init` list is the same linear wave story as Tick (`wave` script, spawns, waits), and the scene list `init` → `waitPress` → `goto` reads plainly. Everything is schema-checkable (`json.load` passes). It suits generation by tool.
4. **Confidence: 2/5.** The structure is unambiguous, but the meaning hangs on unstated details: script context, hit-trigger frequency, and the expression grammar inside strings (ternary, string escapes, named arguments).

## Elm-TS

1. **INVENTED**: `Pool.kill(item)` (safe inside `.live`), `Pool.count`, `Pool.clear()`, `v.window(0, 1)`, `v.text(n, …, {digits: 6})`. **CANNOT**: none.
2. **Strained most**:
   - *Pool API.* The primer gives pools only `.spawn` and `.live`, and a shmup needs removal and counting constantly. Three of the five inventions are this.
   - *Reference semantics.* My first draft did `s.pos = RESPAWN` and then mutated `s.pos.x`, which corrupts the constant. A TS author would catch it, but a GB compiler has to decide whether `v2` is a value or a reference, and the primer doesn't say. The fix was copies everywhere: `{ x: RESPAWN.x, y: RESPAWN.y }` and `at(e.pos, 0, 0)`.
   - *TS narrowing.* After `switch (m.scene)` narrows `scene` to `"play"`, a later `m.scene !== "play"` check is a type error. `steerAndFire` had to return a boolean instead.
   - *No operator overloading.* `pos + (4, -8)` becomes the helper `at(p, 4, -8)`.
   - *Integer vs. fx division.* `56 * b.age / 120` is ambiguous, so the blink test uses bit operations (`(invuln >> 2) & 1`) to stay integral.
   - *Maps don't fit the view.* `view` can't display a map (no `v.map`), so `load("stars")` and `clear()` are side effects in `update`, an imperative seam in an otherwise declarative split.
   - *`flicker()`.* It's a render setting but has to be called from `update`.
   - *`overlaps()`.* It needs objects with hitboxes, and plain records have none, so the file defines its own `hit()`.
   - *One flat enemy record.* Enemies are a single record with fields some kinds ignore (`x0`, `dir`, `cd`), rather than a union in the pool.
3. **Strongest**: the wave table is data, `WAVES`, a literal transcription of the spec table, and one generic `runWaves` implements "the later of time or previous wave cleared" exactly once. Pause is two lines, and it obviously stops the wave clock (H8). Because the view is declarative, blink, flash, the PAUSE text and the HUD are expressions of the model. PAUSE disappears without repainting, and nothing can leave stale screen state behind. Every hitbox is explicit arithmetic.
4. **Confidence: 4/5.** TS semantics are mostly pinned down. The open questions are fx vs. integer division and value vs. reference `v2`.

## C

1. **INVENTED**: asset macros declare namespaced names (`spr_boom`, `sfx_boom`, `ship_center`, `pal_flash`, type `spr_t`). The spec names both a sprite and a sound `boom`, C has one namespace, and the frame name `center` collides with the library's `center()`; a stub-header `gcc -fsyntax-only` run flagged exactly that. Also `PALETTE(flash)`, `window(0, 1)`, and `text(s, col, row, LAYER_WIN)` (C has no named arguments). **CANNOT**: none.
2. **Strained most**:
   - *Number formats.* The primer's 8.8 `fx` can't hold screen coordinates, so positions use a 12.4 `q4` type with `Q()`, `QI()` and `FX_Q()` conversions.
   - *`aim()`.* It takes fx points, and a ±160 px delta overflows fx, so `fire()` aims along the half-delta: `(ship.x + Q(8) - cx) << 3`.
   - *16-bit overflow.* The boss entry `Q(56) * age / 120` overflows 16 bits, so it became `age * 112 / 15`.
   - *Pool bookkeeping.* Pools are `live` flags plus a `FREE_SLOT` scan, repeated for all four pools. My first draft shared a global loop index `i` (idiomatic GBDK for speed), and `spawn_boom`'s slot search clobbered the outer loop. That is a real bug class this notation invites.
3. **Strongest**: semantics are never in doubt. Pause is a blocking loop in `pause()` that obviously stops the clock. The wave table is const data like Elm-TS. Every frame's order (steer, move, collide, waves, draw) is visible in `stage()`.
4. **Confidence: 4/5.** C is unambiguous. Only the invented library signatures need confirming.

## Cross-notation comparison

- **Waves and boss phases** are sequences, and the waiting notations tell them as sequences: Tick best, then JSON. Elm-TS and C turn the wave table into data with one generic runner, which is arguably better for *this* spec's "later of" rule because it is written once.
- **Rules** is the outlier:
  - densest per line;
  - the only file with a CANNOT;
  - the only one whose correctness depends on invisible rule order.
- **Pause** sorts the notations cleanly:
  - trivial where the author owns the frame loop (Elm-TS, C);
  - an invention where the runtime owns it (Tick and JSON needed `freeze until`, Rules an overlay scene).
- **Pools shared by several kinds** were invented in three notations (Tick, Rules, JSON). The pool API was the Elm-TS gap.

**For the next shmup I'd write Tick.** The game's hard parts (wave timing, boss entry and phases, death and respawn) are timelines, and Tick states a timeline once with no state machine; it's also the smallest file. Its four inventions are small and general. Its open questions (waiting inside handlers, `every N` phase, edge vs. level `on hit`, open-ended freeze) should be settled in the primer first. If they aren't, Elm-TS is the safer choice today: its table-driven waves and declarative view had the fewest ambiguities of the high-level notations.
