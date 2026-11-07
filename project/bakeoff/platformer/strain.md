# Platformer (game 3): where each notation strained

Written by the bake-platformer agent on 2026-11-07, working only from `specs.md` §3 and `primers/`. Files: `platformer.{tick,rules,json,ts,c}`.

## Shared decisions (identical in all five)

These are spec resolutions, not notation choices. They are made the same way in every file so that the comparison stays about notation.

- **Map coordinates.** The map literal is 20×18 and its row 0 is solid `#`, hidden behind the window HUD. Map cells are then screen cells, and the row-0 ceiling keeps a 34 px jump on screen. `floor` names the empty tile because common.md says spawns leave "floor by default".
- **Coyote and buffer counting.** "The k-th frame after leaving" is the k-th frame that *starts* airborne. A jump is allowed while `air ≤ 6` (frames started airborne; 0 = grounded). The buffer counts symmetrically: a press 1–4 frames before the first frame that starts grounded still jumps (`since_a ≤ 4`). Jumping sets both counters past their windows, so there is no double jump. A Python model of this logic (scratch only, not kept) gave F1 vx = 1.5 (capped), F2 apex = 34.0, F3 tap apex = 6.5, and F4 k=5 jumps, k=6 jumps, k=7 does not.
- **Jump frame.** On the jump frame, vy = −4 replaces gravity. Releasing A (`released.a`, an edge) while vy < −1 sets vy = −1 after gravity and before the move.
- **Hitbox.** The player's 12×15 box is bottom-centered in the sprite at offset (2, 1), so the feet are at `pos.y + 16`. The walker's box is its full 16×16 sprite. A stomp needs `vy > 0` and `feet ≤ walker.top + 4`, checked after both have moved. Anything else kills.
- **Walkers.** A walker probes the cell under the pixel just past its leading edge and turns if that cell is not `block` or `ledge`. It also turns on `move().hitx`. Its direction lives in `dir` because `move` zeroes the blocked velocity.
- **Death.** vy = −3, gravity applies, and there is no collision. The corpse stops moving once `pos.y ≥ 144`, so the 8-bit OAM y can't wrap it back on screen. Lives drop after 90 frames.
- **Coins, spikes and the door are tiles.** They are found by checking which cells lie under the hitbox.

## Tick: 6 INVENTED, 0 CANNOT

**Invented:** wide 16.8 positions; `hitbox 12x15 at (2, 1)`; `touching(obj, map, tile)` returning cells; `int(fx)`; `window(0, rows=1)`; `{expr}` interpolation in `text`.

**Strained most:**
- Statement syntax is underspecified. The primer shows `loop` with no colon but `every frame:` and `when cond:` with one, and never shows `if`. I used no colon on `if/elif/else/while/for` and a colon on the handler forms.
- The ordering of `on hit Walker as w:` relative to the Hero's own `while alive` body is undefined: does it run before or after this frame's `move`? The stomp test reads `vel.y`, so the answer changes F5 at the margins.
- `for i in 0..90` is assumed to be exclusive.
- `race:` + `every frame:` looks like the natural "fall for 90 frames" idiom, but `every` doesn't block, so that branch would finish at once and leave the handler running forever. I fell back to `for … yield`. That trap is easy to fall into.

**Strongest:** the death sequence and the walker's life cycle. `frame = dead … for i in 0..90 … yield … lives -= 1 … respawn` reads exactly like the spec. So does `while not squashed … frame = squashed; await 30; kill`. `when coins == COINS:` makes the door opening one edge-triggered block.

**Confidence a compiler runs it unambiguously: 3/5.** Handler-vs-script order and the block syntax are guesses.

## Rules: 10 INVENTED, 0 CANNOT

**Invented:** wide positions; `const`; `hitbox … at`; a `tile` field type (`probe: tile`); `cell 8` on a pixel map so that `[door] -> [door_open]` can rewrite tiles; `window(0, rows=1)`; interpolation; `touching()`; `c in <list>` as a rule binding; `int(fx)`.

**Strained most:**
- Every hero rule starts `Play: frame, Hero h, h.alive, …`, which is 21 repetitions of the same guard. There is no way to scope a block of rules to "the live hero".
- Physics order is carried entirely by line order. The jump works only because the gravity rule sits *above* the jump rule, and the jump overwrites vy. Reorder two lines and F2 silently becomes 33.75.
- Without a ternary or locals, the walker's ledge probe takes three rules: probe right, probe left, test the probe. That needs a stored `probe` field and an invented field type.
- Animation is six mutually exclusive rules.
- Event timing is ambiguous. It's unclear whether `emit Coin` fires rules placed above the emitter, so every event rule is placed below its emitter. It's also unclear whether `hit Hero h, Walker w` uses overlap pairs computed at that line or at frame start.

**Strongest:** the timers and the contact logic. `timer dying` + `dying done =>` is the cleanest "90 frames later" of the five. The stomp-or-die pair of `hit` rules is two lines. The countdown that ends in `kill w` is two lines. Per-binding firing gives multi-coin pickup for free.

**Confidence: 3/5.** Event and `hit` evaluation timing, plus whether objects spawned by `load` in an `enter` rule are visible to the next `enter` rule (`h.home = h.pos`).

## JSON: 8 INVENTED, 0 CANNOT

**Invented:** `"//"` comment keys (JSON has no comments, and every INVENTED marker needed one); wide positions; a `consts` block; `"hitbox": "12x15 at (2,1)"`; `touching()`; `int(fx)`; `window` `rows=1`; interpolation.

**Strained most:**
- The hero's `update` is an `if !alive / else` with 4–5 levels of `[ { … } ]` nesting.
- Strings inside expression strings need escaping: `"\"♥{lives}  ●{coins}/{COINS}\""`.
- Named arguments become strings inside `args` (`"solid=[block]"`). Nothing in the primer says that works.
- Without loops over the map I **hardcoded the door cells** (`settile level 18 5`/`18 6`, which must match the two `D`s). That is idiomatic GB Studio and a real hazard when the map changes.
- I leaned hard on C-like ternaries in expression strings (`self.air > 0 ? (… ? jump : fall) : …`) to keep the structure flat. Strictly, that moves logic out of the JSON structure into strings.

**Strongest:** the multi-frame lists. `event:died` with `{"wait": 90}` in the middle, and the walker's `init` (`waitUntil squashed`, `wait 30`, `kill self`), read like Tick. `"as"` on `call` gives just enough locals.

**Confidence: 3/5.** Unclear: whether a `wait` inside an `event:` list is legal, and what happens if the event is re-emitted while it waits (guarded by `self.alive`); whether entering a scene with `"map"` reloads the map's tiles and spawns; whether `hit:walker` is edge or continuous.

## Elm-TS: 7 INVENTED, 0 CANNOT

**Invented:** `int(fx)`; `spawns(map, kind)`, because the primer never says how a map's spawn characters reach the model; wide positions; a `box` field that `move`/`overlaps` read; `v.map(LEVEL)` to show the background; `v.window(0, 1)`; a layer argument on `v.text`.

**Strained most:**
- Object lifetime under "no allocation after init". Restart can't rebuild the model, so `restart`/`placeHero` reset fields one by one (`h.pos.x = HERO_AT.x; h.pos.y = …`).
- It's unclear whether returning `{ x: cx, y: cy }` from `touching` counts as allocation.
- Timed behavior is model counters (`deathT`, walker `t` doing double duty as walk-animation and squash timer). That's fine, but the 90-frame death is spread across `die`, `stepCorpse` and `view`.
- `runT` had to count "frames already spent running" (updated at the *top* of `stepHero` from last frame's state) so that `view` gets exactly 8 frames per run pose.

**Strongest:** the physics. `stepHero` is the most readable statement of the spec of the five, with real ternaries and locals, and a `touching` helper written in the language instead of invented. `view`'s single frame-selection expression captures the whole animation table. The HUD needs no invention (a `DIGITS` table of literals). The tagged `state: "walk" | "squashed" | "gone"` beats booleans.

**Confidence: 4/5.** Mostly the runtime binding (`box`, `v.map`, `spawns`) is unspecified; the language semantics are TypeScript's.

## C: 7 INVENTED, 0 CANNOT

**Invented:** `fxl` (16.8 positions in `int32_t`); the `Obj`/`Hit` structs and the C signature of `move` (with `TILE_END`-terminated tile lists); `Legend` + `load(map, legend)`; `map_char()` to find spawns; `window(row, rows)` + `WINDOW_OFF`; `text_win()`; `FONT_HEART`/`FONT_COIN`.

**Strained most:**
- Every C invention is a *binding* gap: common.md lists functions but not their C types. The game logic needed nothing new.
- I renamed the player variable to `player` because `SPRITE(hero, …)` claims `hero`.
- Fixed-point bookkeeping is visible (`PX()`, `PIX()`, `player.o.y + PX(16) <= w->o.y + PX(STOMP_REACH)`).
- Number-to-text is a hand-built char array. It is legitimate, but only works because every value is one digit.

**Strongest:** it is unambiguous. Every ordering question that the other four leave open (handler order, event timing, edge-vs-continuous hits) is answered by the order of statements in `play_frame`. Spawns come from a plain loop. The HUD redraws only when it changes.

**Confidence: 4/5,** given a header matching the invented types. It passes `cc -std=c99 -Wall -Wextra -fsyntax-only` against a stub header, except for GBDK's customary `void main`.

## Cross-notation comparison

| | INVENTED | CANNOT | lines (`wc -l`) | confidence |
|---|---|---|---|---|
| Tick | 6 | 0 | 196 | 3 |
| Rules | 10 | 0 | 129 | 3 |
| JSON | 8 | 0 | 180 | 3 |
| Elm-TS | 7 | 0 | 204 | 4 |
| C | 7 | 0 | 262 | 4 |

About half of every file's inventions are the same five **runtime** gaps, not notation failures:

- positions don't fit in `fx`;
- `window(row)` can't show a one-row HUD at the top;
- the hitbox has no anchor;
- there is no query for which tiles lie under a hitbox;
- there is no number-to-text.

Fixing common.md would remove them all at once.

Net of those, the notations divide along one axis: **are time and order explicit?**

- **Tick** and the JSON event lists are best at what unfolds over time (death, squash, waiting for Start), but they leave intra-frame order to unstated scheduling rules.
- **Rules** makes order explicit but positional, so it is fragile, and it repeats its guards.
- **TS** and **C** make intra-frame order obvious, and they handle over-time behavior with counters.

**For the next platformer I would write Tick**, provided three things are pinned down: handler-versus-script order within a frame, `if`/block syntax, and a pure `fn` for helpers like `touching`. Platformer *physics* is per-frame code that reads equally well in any of them. What differs is the sequencing around it (death, respawn, squash, end screens), and Tick states that sequencing in the spec's own words. Until those three are fixed, Elm-TS is the safer choice: it was the clearest for the physics and had the fewest ambiguities a compiler would have to guess at.
