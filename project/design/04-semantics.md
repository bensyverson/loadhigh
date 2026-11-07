# LoadHigh: semantics

Part of the [LoadHigh design](../2026-11-07-loadhigh-design.md). This finalizes the [draft frame semantics](../2026-11-07-frame-semantics.md). Sections keep the draft's numbering; **Changed** marks a departure from the draft, with the reason. Everything not marked is adopted as drafted. The five rulings the draft flagged for Ben are in ▸ Rulings, with a recommendation each.

## 1. Time

Adopted. One tick = one input sample = one run of the logic. Lag frames are not ticks. Added:

- **Tick count** `ticks` (`u32`) is readable and is the oracle's clock. It starts at 0 at the first tick after power-on.
- **Target frame rate** is 1 tick per frame. Edition 1 has no "30 fps mode"; a game that needs two frames per tick writes `yield` twice. (A declared tick divisor is a backlog item.)

## 2. Things that run

Adopted, with:

- **Owners:** program (`var`s, no script), scene, actor. A scene's fields and script, and every actor spawned while it runs, die with it. There is no actor that outlives its scene; persistence is `var`.
- **Handlers can wait** (the shmup asked, shmup/S:27). While a handler is waiting its trigger is ignored, not queued, not restarted. A lint (L-HANDLER-WAITS) points out that a waiting handler drops triggers, when the trigger is `on hit` or `on press`.
- **Input is not consumed.** Every handler and script sees the same `pressed` sample (the shmup's Start-starts-and-pauses case, shmup/S:30, is handled by the `goto` rule in §5: the new scene's handlers first see input on the *next* tick, so one press cannot both start and pause).

## 3. Order within a tick

Adopted exactly, with these clarifications the bake-off asked for (inventory items 5–11):

1. Input. 2. Timers. 3. Logic: for each owner in order (scene first, then actors in spawn order): fired handlers in declaration order, then the main script and its branches in textual order. 4. Collisions. 5. Lifecycle. 6. View.

- **`wait until c`** tests `c` *at the waiting script's turn* in phase 3, after that owner's handlers. A condition already true costs 0 ticks (topdown/S:23). The same holds for `when c`: evaluated at the owner's turn, edge on false→true, initialized to the value at declaration time so a condition true at spawn fires once at the first turn.
- **`every N`** first fires N ticks after its declaration's owner starts; `every frame` fires in the owner's first tick (the draft said so; restated because blocks/S:78 asked). The count-down is in phase 2, so all `every` timers of a tick are consistent regardless of owner order.
- **Branch order** of `race`/`par` is textual (blocks/S:77 needed it for DAS).
- **Kill during iteration:** `for s in pool` iterates the slots live *at loop entry*; a slot killed mid-loop is skipped if not yet reached (its generation changed). Spawns during the loop are not visited (shmup/T:89-91).
- **Collision pairs** are ordered by the older owner, and `on hit` fires on *both* actors (each with the other bound by `as`), older first.
- **`goto` the current scene restarts it** (scroller/S:28): the scene ends and starts fresh next tick.

## 4. Waiting

Adopted, with one **change**:

- **Changed: `proc` exists.** The draft said "there is no separate proc: a task is a procedure that may wait". That is true dynamically but hides a fact the reader needs: `await control()` where `control` never waits reads as a tick boundary and isn't one (round3/respawn.tick:9). A `proc` cannot wait (checked), a `task` may, and `await` appears only on tasks ([03-types.md](03-types.md) ▸ Callables). The dynamic rule is unchanged: calling anything costs no tick by itself.
- **The primitive waits table** is adopted. `wait 0` is D-WAIT-ZERO (use nothing, or `yield`).
- **Loop-must-wait** is checked on the control-flow graph after inlining the `waits` facts of callees: a `loop`/`while` body with a path that reaches the loop head without a primitive wait is D-LOOP-WITHOUT-WAIT, naming the path. `repeat n` and `for` over an array or pool are exempt (bounded).
- **`race` branch that can't block** (a branch whose body contains only handler declarations or completes without waiting) ends the race at once; that is almost never meant, so it is D-RACE-BRANCH-NEVER-WAITS (platformer/S:25).
- **`finally`** runs at abort or normal completion, must not wait (checked: it's a proc body), and runs before the aborting code continues.

## 5. Suspension

Adopted. Clarified: `suspend others { }` is relative to the *scene*: the suspending script keeps running, every other script, handler, timer and `when` in the scene is frozen, and `every frame` handlers of frozen owners don't fire. `suspend walkers, shots { }` freezes named pools or kinds. Nested suspensions union. Drawing and `raster` bands continue; music continues (a `music pause` is explicit).

## 6. Numbers

Adopted from the draft and [03-types.md](03-types.md). Bit-exact definitions that the oracle depends on:

- **`as` narrowing:** take the low bits of the two's-complement representation, after shifting out the fractional bits when converting fx/px → integer (that is truncation toward zero for positives and toward −∞ for negatives; `floor`/`round`/`ceil` are explicit when it matters, and the interpreter warns on a negative fractional `as`).
- **fx × fx:** `(a × b) >> 8` on the signed 32-bit product, arithmetic shift, then wrap to 16. Note this is floor, not truncation toward zero, for negative products; the draft said "truncated toward zero". **Changed** to arithmetic shift because that is what the SM83 can do in bounded cycles and it is what every GBDK fixed-point library does [R]. The interpreter does the same. A spike check (S2) confirms the two agree on a negative-product corpus.
- **fx ÷ fx:** `(a << 8) / b` with truncation toward zero (a software routine either way, so the C rule is kept).
- **Integer `/` and `%`:** truncate toward zero; `%` takes the sign of the dividend (C99). Division by zero: the interpreter stops with an error; the ROM yields 0xFF.../0 (defined by the routine), and the oracle treats a divide-by-zero in the interpreter as a test failure, never as a mismatch.
- **`sin`, `rand`, `aim`** as drafted. The `SIN`, `ATAN` and `rand` sequences are emitted by `ldh schema tables --json` from one Rust function that both the interpreter and the compiler's table emitter call, so there is one source.
- **`rand` streams:** `rand(a, b)` uses the scene's default stream; `rng name` declares a named stream as a `var`-like item (`rng bag seeded 7`), used as `bag.rand(a, b)`. The link game's garbage lines use their own stream (blocks/S:216).

## 7. Drawing

Adopted, with:

- **Text goes to the HUD/window by default** when the scene has one, otherwise to the background. `text … on bg` is explicit. This is the shmup's "text scrolls away" (shmup/S:20): the default is the layer that doesn't scroll.
- **`text` coordinates are screen tiles** for the window and HUD, and **map cells** for `on bg` (blocks/S:186 asked).
- **Sprites:** screen position is `floor(pos) − floor(camera)` per axis, as drafted. An actor whose sprite is off-screen costs no OAM entry. OAM order is pool declaration order then slot order, and the flicker kernel rotates it (05-runtime).
- **Staged commits:** every background write (`settile`, `text on bg`, `blit`, streaming) made during a tick is queued and committed in the following VBlank. The queue has a fixed capacity (B, a runtime constant *to be measured*, risk R3); a tick that overfills it holds the display (lag) and the interpreter reports it. Inside `cut { }` the queue is unbounded in logical terms (the ROM commits with the screen off, over as many frames as needed).
- **Camera**: `camera` is a `v2`; the runtime streams rows and columns. `camera` is clamped to the map; writes beyond the map's size warn in the interpreter. Max camera speed compatible with B is checked statically from `const`s where possible and at run time in the interpreter otherwise.
- **Raster bands** as drafted. `line` is bound inside a band expression. Band expressions are `fn`-pure (checked). The compiler reports, per band, "LYC split" or "HBlank table, N cycles of the worst-case HBlank budget".

## 8. Data

Adopted (arrays, tables, templates, text layout, saving). `blit picture at (col, row)` draws a picture as background tiles (rpg/S asked for `blit`). `has_save(slot)` as drafted.

## 9. Menus

Adopted. `menu` is a runtime task; its cursor state lives in the task frame of the caller, so two menus never share a cursor (rpg/S:45, 133). `targets expr` takes a pool or an array of actor references and skips `none` and dead entries. The result type is `u8 | back`, modeled as the built-in union `Choice { Pick(index: u8), Back }`, and the grammar lets `if c == back` and `match c { Pick(i) => …, Back => … }` both work.

## 10. Link cable

Adopted as drafted: lockstep, lossless, one byte each way per tick that calls `link`. Added: a tick that calls `link` twice is D-LINK-TWICE (blocks/S:91), and a scene handler for link is conventionally declared first (declaration order is semantic, §3; L-LINK-NOT-FIRST warns when a `link` call isn't the owner's first handler).

## 11. The oracle

Adopted. The compared state is defined precisely in [06-compilation.md](06-compilation.md) ▸ Trace: every `var`, every scene field, every live actor's fields and generation, every pool's occupancy, the camera, `ticks`, and each RNG stream's state. Not compared: script resume points (an implementation detail that both sides lower identically from the same IR, but the ROM may fuse labels), OAM order, timers' internal counters.

## Rulings for Ben (the draft's five, with recommendations)

| # | question | draft default | recommendation | why |
|---|---|---|---|---|
| 1 | Spawned actors run from the next tick; `goto` takes effect next tick | next tick | **Keep.** | Same-tick would let a spawned actor's script see a partially-run tick, and would make the Start-starts-and-pauses case real (shmup/S:30). Costs one tick of latency on spawn, which no acceptance behavior in the corpus notices. |
| 2 | Events synchronous and nested | synchronous | **Keep, with a static depth bound.** The compiler computes the maximum emit nesting from the call graph (events can't be recursive: D-EVENT-CYCLE), so the runtime cap of 8 becomes a compile-time number. | Queued events add a tick to every chain and make `emit` + `wait until` patterns subtly wrong. |
| 3 | Integer overflow wraps | wrap | **Keep wrap, add `+=` saturation as a lint-suggested spelling:** `score +|= 100` saturating add. | Saturation everywhere costs cycles in every loop; scores are the one place authors want it, and a visible operator beats a global policy. |
| 4 | Over-budget background writes hold the display | lag | **Keep lag at run time; add compile-time errors where provable** (a constant-size `blit` or `text` outside a cut that exceeds B is D-WRITES-EXCEED-BUDGET). | Tearing is never acceptable; lag is visible in `ldh run`'s budget report and in gbcli's. Both halves of the draft's alternative are compatible. |
| 5 | Inexact literals warn | warn | **Keep warn, with `ldh fix` rewriting to the exact value.** | An error would be noise in the common case (0.1 as a speed); the fix makes the spelling canonical in one command. |

## Semantics the draft didn't cover

- **Power-on:** `var`s take their initializers; `saved` vars take their initializers too (not SRAM) until `restore` is called, so a game decides when to load. The start scene begins at tick 0.
- **Determinism inputs:** the only sources of nondeterminism are input, SRAM contents, the power-on seed (default 1) and, on GBC, nothing else. `target()` is a constant per build, not a runtime probe, so DMG/GBC branches are compiled out; a `both` build has two ROMs' worth of code paths selected once at boot [I: the hardware reports the model in register A at boot, Pan Docs ▸ Power-Up Sequence; V to be re-checked].
- **Scene memory on `goto`:** fields of the new scene take their defaults; pools of the old scene are emptied; `finally` blocks of aborted scripts run in the old scene's last tick.
