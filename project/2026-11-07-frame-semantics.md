# Frame semantics (draft, 2026-11-07)

What a gbhl game *means*, independent of the syntax it is written in. Any surface notation (Tick, or TypeScript with waiting; see [2026-11-07-semantics-plan.md](2026-11-07-semantics-plan.md)) is a spelling of these rules, and the reference interpreter and the compiler must both implement them exactly. This is what makes the spec a test oracle: given the same inputs, the two must reach the same logical state at every tick.

It answers the open questions from the bake-off. Those are in [bakeoff/notes/calibration.md](bakeoff/notes/calibration.md) and the `strain.md` files; the background is in [2026-11-07-notation-bakeoff-findings.md](2026-11-07-notation-bakeoff-findings.md). Each ruling below is a default for Ben to confirm or overturn; the ones that need his eye are listed at the end.

## 1. Time

- **The tick.** A game advances in *ticks*. One tick consumes one input sample and runs the game's logic once. On hardware, a tick normally takes one frame (1/59.73 s; the spec's "60 per second" is shorthand).
- **Logical time, not frames.** All durations in the language (`wait 60`, `every 8`, timers) count ticks.
  - **A tick that overruns** its frame's CPU budget *lags*: the hardware shows the previous picture again, and the tick finishes in the next frame.
  - **Lag frames don't count as ticks**, sample no input, and change no logical state. The oracle compares state at tick boundaries, so lag is never a mismatch. Instead, the build and gbcli report it as a budget violation.
- **Input.** Each tick samples all eight buttons once.
  - `held(b)` means the button is down in this sample.
  - `pressed(b)` means it is down now and was up in the previous tick's sample; `released(b)` is the reverse.
  - A press shorter than one frame may be missed. That's the hardware too.

## 2. Things that run

- **Scene.** A game is in exactly one scene at a time. A scene owns a script and every actor spawned while it runs. The scene is the unit of memory: its actors' and scripts' state live in a block allocated when it starts and freed when it ends.
- **Actor.** An object with fields (always `pos`, `frame`, `flip`, `pal`, `visible`), a script and handlers. It lives until it's killed or its scene ends. Its script finishing doesn't kill it.
- **Pool.** A fixed number of actor slots. Spawning into a full pool fails and returns `none`; the compiler sizes memory from pool capacities.
- **Script.** Sequential code that runs until it *waits*. Scenes and actors each have one main script; `par`/`race` branches and handlers are scripts too.
- **Handler.** A script attached to an owner (a scene or an actor) and started by a trigger.
  - **Triggers:** a button press or release, a condition becoming true (`when`), a collision starting, an event, or a period (`every`).
  - **While a handler is still running** (it waited), its trigger is ignored. It doesn't re-enter or queue.
  - **Event names are scoped:** a scene's handlers hear events broadcast to the scene, and an actor's hear events sent to it or broadcast.

## 3. Order within a tick

Every tick runs these phases in order. "In order" always means: the scene first, then actors in **spawn order** (oldest first).

1. **Input.** Sample the buttons and compute pressed/released.
2. **Timers.** Every waiting `wait N` and running `every N` counts down by 1, except in suspended scripts (§5).
3. **Logic.** For each owner in order:
   1. **Handlers whose trigger fired**, in declaration order. A `when c` condition is evaluated here, at the owner's turn, using state as it stands at that moment, and fires on false→true. An `every N` handler fires when its count reaches 0, then resets to N. `every 1` (`every frame`) fires each tick, starting in the tick it was declared.
   2. **Then the main script and its `par`/`race` branches** resume, branches in textual order. Each runs until it waits again or ends.
   3. **Writes are visible immediately** to everything that runs later in the tick.
4. **Collisions.** Overlaps are computed from positions as they stand now. A `hit` handler fires on the first tick of an overlap (an edge) and runs immediately in this phase, ordered by the older object of each pair. `touching(a, b)` is the level-triggered test, usable anywhere.
5. **Lifecycle.**
   - **Kills:** a killed actor stops running at the moment of the kill, and its slot frees here.
   - **Spawns:** a spawned actor exists and is drawn from its spawn tick, but its script and handlers first run in the next tick.
   - **Scene changes:** `goto` aborts the current scene immediately (no further code of it runs this tick), and the new scene starts in the next tick, with fresh actors and memory.
6. **View.** Sprites are drawn from actors' fields. Background changes made this tick are committed (§7).

**Events** (`emit`) are synchronous: the matching handlers run at once, nested inside the emitter, in owner order, before `emit` returns. The compiler rejects event cycles it can find, and the runtime caps nesting depth at 8.

## 4. Waiting

- **Time passes only at a primitive wait.** Calling a task, procedure or function never costs a tick by itself. A task that returns without reaching a primitive wait runs entirely within the caller's tick; that's the RPG agent's 17-frames-per-cell bug, fixed. There is therefore no separate "proc": a task is a procedure that *may* wait.
- **The primitive waits:**

  | wait | resumes |
  |---|---|
  | `wait N` (N ≥ 1) | N ticks later, at the same phase |
  | `wait until c` | at once if `c` is true now; otherwise in the first later tick where `c` is true when this script's turn comes |
  | `wait press b` / `wait release b` | in the first later tick where that edge happens |
  | `yield` | next tick (`wait 1`) |
  | a multi-frame runtime call: `fade`, `flash`, `dialog`, `menu`, `freeze`, `cut` | when it completes, returning its result |

- **`race` and `par`.**
  - `race` ends in the tick its first branch finishes. The other branches are aborted at once, including their nested waits and handlers, and the code after the `race` continues in the same tick.
  - `par` ends when all its branches have finished.
  - Branches run in textual order within a tick.
- **Abort is clean.** A script aborted mid-wait just stops. Cleanup code can be attached with `finally`, which runs immediately and must not wait.
- **The compiler rejects a loop with no wait on some path**, because a loop like that would hang the tick. Fixed-count loops over arrays are fine.

## 5. Suspension

- `suspend others { … }` runs its body while every other script and handler in the scene is frozen. Frozen scripts don't run, their timers don't count down, and their `when` conditions aren't evaluated. That covers modal dialogue and pause.
  - **Pause** is `on press start: suspend others { wait press start }`.
  - **Collisions** between frozen actors aren't checked.
  - **Drawing continues.**
- `suspend group { … }` freezes only the named actors or pools, for example "enemies freeze while the boss intro plays".
- A frozen script's *pending* edges are dropped, not queued: a button pressed during a pause doesn't fire a frozen handler when the pause ends.

## 6. Numbers

| type | meaning |
|---|---|
| `u8 i8 u16 i16 u32 i32` | integers. Arithmetic wraps (two's complement), and the interpreter warns on wraparound in debug runs. |
| `bool` | true or false |
| `fx` | signed 8.8 fixed point, ±127.996, steps of 1/256. For velocities and small quantities. |
| `pos` | signed 16.8 fixed point. For positions in pixels, whether in world or screen space. |
| `v2`, `vel2` | a pair of `pos`, and a pair of `fx` |

- **Literals:** a decimal literal becomes the nearest representable value, with ties rounded away from zero. The compiler **warns when a literal isn't exact**: `0.05` becomes 13/256 = 0.05078, "warning: 0.05 is inexact, using 0.05078 (13/256)". Writing `13/256` or `0.05078` silences it. That fixes the raster game's 14-frame disagreement by making the choice visible and deterministic.
- **Division** of integers and fixed-point values truncates toward zero, like C. `floor(x)`, `ceil(x)` and `round(x)` (ties away from zero) are explicit.
- **Mixed arithmetic:**
  - integer with fixed point gives fixed point;
  - `fx` with `pos` gives `pos`;
  - a fixed-point product is computed at full precision, then truncated toward zero to the result type;
  - assigning to a narrower type truncates toward zero, and warns when the value is out of range in debug runs.
- **Ranges:** `a..b` excludes `b`; `a..=b` includes it.
- **`sin(t, period)`** is defined by a table, not by math, so the interpreter and the ROM agree bit for bit:
  - `SIN[i] = round(127 × sin(2πi / 256))` for i in 0..256;
  - `sin(t, period) = SIN[(t × 256 / period) mod 256] / 127` as an `fx`;
  - `cos` is `sin` shifted by 64 entries.
- **`rand`** is a defined generator, a 16-bit xorshift with shifts (7, 9, 8), seeded 1 at power-on. `rand(a, b) = a + next() mod (b − a + 1)`; the slight bias is accepted and identical everywhere.
  - Separate streams: `let r = rng(seed)`, then `r.rand(a, b)`. A link game uses one stream per purpose, so the two units never drift apart.
- **`aim(from, to, speed, dirs)`** is defined by an `atan2` table of 256 entries, quantized to `dirs`, then scaled by `speed` using the `SIN` table. The table's exact contents are part of the runtime spec.

## 7. Drawing

- **Sprites** are drawn from actors every tick. The screen position is `floor(pos) − floor(camera)`, flooring each side. That fixes the scroller's 1 px jitter.
- **The background is retained.** Tiles and text stay until overwritten. The runtime diffs nothing; it commits exactly the writes the game made.
- **Writes are staged.** All background writes made in one tick appear together, in the same frame, so the playfield is never seen half-updated.
  - If a tick's writes exceed the **per-frame VRAM budget B**, the runtime spreads the commit over the next frames and holds the display until all of it lands. The interpreter models this as lag (§1) and reports it.
  - B is a runtime constant, to be measured with gbcli, not guessed.
- **Cuts** are explicit. `cut { … }` blanks the screen (or `cut fade 16 { … }` fades it), runs the body, which may write any amount, and reveals the result. That covers level loads, respawns and room changes. Large redraws outside a cut are budget violations, never silent tearing.
- **Camera.** `camera` is a readable and writable `v2` (in world space) for maps larger than the hardware's 32×32 background. The runtime streams columns and rows as the camera moves, within B; the compiler checks that the camera's maximum speed fits B.
- **Layers.** Background, window, HUD bands (`hud top N` / `hud bottom N`), and **raster bands** (below) all share one scanline-interrupt schedule, which the compiler builds. Two features that need the same interrupt are merged, not in conflict.
- **Raster bands.** A per-line register value is declared, not timed:

  ```
  raster scx:
    lines 0..16:    0
    lines 16..48:   sky_x
    lines 48..144:  road[line]
  ```

  Each band's expression is evaluated from end-of-tick state and takes effect in the *next* frame. The compiler chooses one interrupt per band where the value is constant, or a per-line table filled during VBlank. It rejects a band it can't fit in the horizontal blank's worst case and reports the budget. Mid-line effects and hardware read-back remain the assembly escape hatch.

## 8. Data

- **Arrays** have a fixed size: `T[N]`, with `len`, indexing (bounds-checked in the interpreter, unchecked on hardware) and `for x in arr`.
- **Tables** are constant arrays of records, declared in a tabular literal, and can be indexed by number or by a named row. They live in ROM; the compiler may bank them.

  ```
  table enemies (hp, atk, def, spd, xp, gold):
    SLIME:  12  5 2 3  3  2
    BAT:     9  6 1 9  4  3
    GOLEM:  30  9 7 2 12 10
  ```

- **Strings** are immutable. They are literals, table fields, or **templates** (`"{name} takes {dmg} damage."`) whose holes are formatted when shown: `{n:06}` zero-pads, `{n:3}` right-aligns. A template is a value that can be stored, passed and shown, but there is no string concatenation or mutation at run time.
- **Text layout.** `say(template)` word-wraps into the message box, and the box declares its size. The compiler warns when a template's longest possible expansion overflows the box.
- **Saving.** Variables marked `saved` make up the save record. `save(slot)` writes it with a checksum; `has_save(slot)` checks it without loading; `restore(slot)` loads it and returns false, changing nothing, if the checksum fails.

## 9. Menus

`menu` is a runtime call that waits, like `dialog`, and returns a choice or `back`.

```
let act = menu ["FIGHT", "MAGIC", "ITEM", "RUN"] at (1, 13) wrap disabled [ITEM if potions == 0]
```

- **Options:** a list of items or of live actors (`targets`), an axis, wrapping, a cursor glyph, disabled entries, and an initial index.
- **Nesting** is ordinary control flow: `back` from an inner menu returns to the loop around it.
- **Notations that can't wait** get a `Handle`, as with `dialog`.

## 10. Link cable

`link(byte) → byte` is **lockstep and lossless** at the language level. Each tick that calls it exchanges exactly one byte each way, and both units' ticks stay paired. The runtime implements this over the serial port (one unit clocks, the other answers, with retries), and the extra time shows up as lag, never as different state. The interpreter runs two game instances paired tick by tick, so link games are testable without hardware.

## 11. The oracle, stated

For a game, an input script (button samples per tick), and a power-on state (seed, and SRAM contents), the reference interpreter and the ROM running in gbcli must agree on every saved variable, scene, and actor field at every tick boundary. Lag and budget reports are compared separately, as performance, not correctness.

## For Ben to confirm

These are two-way doors, chosen as defaults:

1. **Spawned actors run from the next tick, and `goto` takes effect next tick.** The alternative is the same tick: fewer surprises for authors, but the order within a tick gets harder to reason about.
2. **Events run synchronously and nested,** as in Céu. The alternative is to queue them to the end of the tick, which is easier to reason about but adds a tick of latency to chains of events.
3. **Integer overflow wraps,** with debug warnings. The alternative is saturation, which is safer for scores and costlier on the CPU.
4. **Over-budget background writes hold the display.** That means lag rather than tearing; the alternative is a compile error wherever it can be proved.
5. **Inexact literals warn rather than error.**
