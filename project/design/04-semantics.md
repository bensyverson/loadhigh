# LoadHigh: semantics

Part of the [LoadHigh design](../2026-11-07-loadhigh-design.md). This finalizes the [draft frame semantics](../2026-11-07-frame-semantics.md). Sections keep the draft's numbering; **Changed** marks a departure from the draft, with the reason; **Revision 1** marks a change made after the [review](../2026-11-07-loadhigh-design-review.md). Everything not marked is adopted as drafted. Four of the draft's five rulings are ruled ([rulings](../2026-11-07-rulings-design-review.md) ▸ The five semantics defaults); the fifth is restated at the end with its mechanism.

## 1. Time

Adopted. One tick = one input sample = one run of the logic. Lag frames are not ticks. Added:

- **Tick count** `ticks` (`u32`) is readable and is the oracle's clock. It starts at 0 at the first tick after power-on. It does not advance while the LCD is off inside a `cut` (§7).
- **Target frame rate** is 1 tick per frame. Edition 1 has no "30 fps mode"; a game that needs two frames per tick writes `yield` twice. (A declared tick divisor is in the backlog; ruled.)

## 2. Things that run

Adopted, with:

- **Owners:** program (`var`s, no script), scene, actor. A scene's fields and script, and every actor spawned while it runs, die with it. There is no actor that outlives its scene; persistence is `var`.
- **Handlers can wait** (the shmup asked, shmup/S:27). While a handler is waiting its trigger is ignored, not queued, not restarted. A lint (L-HANDLER-WAITS) points out that a waiting handler drops triggers, when the trigger is `on hit` or `on press`.
- **Input is not consumed.** Every handler and script sees the same `pressed` sample (the shmup's Start-starts-and-pauses case, shmup/S:30, is handled by the `goto` rule in §5: the new scene's handlers first see input on the *next* tick, so one press cannot both start and pause).

## 3. Order within a tick

The six phases are adopted: 1. Input. 2. Timers. 3. Logic. 4. Collisions. 5. Lifecycle. 6. View. Phase 3 is now stated completely, because the bake-off's order-sensitive cases (DAS: blocks/S:77; condition-before-or-after-handlers: blocks/S:79) depend on it (review F6).

**Phase 3, normative.** Owners run in order: the scene, then its actors in spawn order. Within one owner, the scheduler walks the owner's trails **in declaration order**: for each handler, in the order written, if it is idle and its trigger fired this tick it *enters*; if it is mid-wait and its wait is satisfied it *resumes*; a handler that is mid-wait and not yet due is skipped. After the handlers, the main script's trail runs, and inside it the branches of a `race`/`par` in textual order. So a handler's resumption lands in its declaration slot, before the main script, in every tick: DAS written as `on press right { move(); wait 16; while held.right { move(); wait 6 } }` above an `every frame { lock_check() }` moves before the lock check, which is what blocks/S:77 needed.

- **`emit`** runs the matching handlers' entry blocks synchronously, inside the emitting statement, owners in order then declaration order (ruling 2: synchronous, with a compile-time depth bound). A handler that is mid-wait when its event is emitted ignores it (§2). A handler entered by `emit` that then waits leaves a trail that resumes in its own declaration slot in later ticks, not at the emitter.
- **`wait until c`** tests `c` *at the waiting trail's turn* in phase 3, after that owner's earlier handlers. A condition already true costs 0 ticks (topdown/S:23). The same holds for `when c`: evaluated at the handler's turn, edge on false→true. **The edge state is initialized to false when the owner starts**, so a condition that is already true fires once at the owner's first turn. (**Revision 1:** the draft said "initialized to the value at declaration time", which would have swallowed that first edge; review F6.)
- **`every N`** first fires N ticks after its owner starts; `every frame` fires in the owner's first tick. The count-down is in phase 2, so all `every` timers of a tick are consistent regardless of owner order.
- **Kill during iteration:** `for s in pool` iterates the slots live *at loop entry*; a slot killed mid-loop is skipped if not yet reached (its generation changed). Spawns during the loop are not visited (shmup/T:89-91).
- **Collision pairs** (phase 4) are ordered by the older owner, and `on hit` fires on *both* actors (each with the other bound by `as`), older first. `on hit` handlers are entered in phase 4, immediately, in that order; a waiting `on hit` handler ignores the hit.
- **Lifecycle** (phase 5): kills apply first, then spawns, in statement order within each; a spawned actor runs from the next tick (ruling 1). A `goto` issued this tick takes effect here: the old scene's live trails are aborted and their `finally` blocks run now, in this tick, in reverse nesting order; the new scene starts next tick with its fields at their defaults and its pools empty. `goto` the current scene restarts it (scroller/S:28). A `finally` body is a proc body and additionally may not `goto`, `emit`, `spawn` or `kill` (D-FINALLY-EFFECT), so aborting is not observable except through writes. (**Revision 1:** the draft said both "aborts at once" and "in the old scene's last tick"; this is the one order; review N5.)

## 4. Waiting

Adopted, with one **change**:

- **Changed: `proc` exists.** The draft said "there is no separate proc: a task is a procedure that may wait". That is true dynamically but hides a fact the reader needs: `await control()` where `control` never waits reads as a tick boundary and isn't one (round3/respawn.tick:9). A `proc` cannot wait (checked), a `task` may, and `await` appears only on tasks ([03-types.md](03-types.md) ▸ Callables). The dynamic rule is unchanged: calling anything costs no tick by itself.
- **The primitive waits table** is adopted; `cut` joins it (§7). `wait 0` is D-WAIT-ZERO (use nothing, or `yield`).
- **Loop-must-wait applies to scripts and tasks.** There, a `loop`/`while` body with a path that reaches the loop head without a primitive wait is D-LOOP-WITHOUT-WAIT, naming the path; `repeat n` and `for` over an array or pool are exempt (bounded). **In a `fn` or `proc`, every `while` carries a static bound, `while c max N { }`**, checked by the interpreter (it stops at N+1 iterations) and reported by `ldh budget` as the loop's worst case; a `while` without `max` there is D-LOOP-UNBOUNDED. The RPG's member loop (round3/battle.tick:47–53), which skips dead members and steps *backward* on B, is `while i < 2 max 8 { … }` in a task and is legal: a task's loop may have no-wait paths as long as the loop itself is bounded, so the rule for tasks is "a primitive wait on every path to the head, **or** `max N`". (**Revision 1:** the draft's rule rejected every search loop in a proc and the RPG's own round loop; review F5.)
- **`race` branch that can't block** (a branch whose body contains only handler declarations or completes without waiting) ends the race at once; that is almost never meant, so it is D-RACE-BRANCH-NEVER-WAITS (platformer/S:25).
- **`finally`** runs at abort or normal completion, must not wait (checked: it's a proc body), and runs before the aborting code continues (§3 says when, for `goto`).

## 5. Suspension

Adopted. Clarified: `suspend others { }` is relative to the *scene*: the suspending script keeps running, every other script, handler, timer and `when` in the scene is frozen, and `every frame` handlers of frozen owners don't fire. `suspend walkers, shots { }` freezes named pools or kinds. Nested suspensions union. Drawing and `raster` bands continue; music continues (a `music pause` is explicit). A `cut` suspends others for its whole duration (§7).

## 6. Numbers

**This section is the single definition of every arithmetic result type and rounding rule.** [03-types.md](03-types.md) links here and restates nothing. The interpreter and the compiler call the same Rust primitives (`ldh-tables`, [07-toolchain-cli.md](07-toolchain-cli.md)), and S2 checks every row against the ROM.

**Result types of binary `+ - * / %` and comparisons.** Both operands are converted to the *common type* below, the operation is done in that type, and the result has that type (comparisons compare in it and yield `bool`).

| operands | common type | note |
|---|---|---|
| same signedness, integer | the wider | `u8 + u16` is `u16` |
| mixed signedness, integer | the smallest of `i16`, `i32` that holds both operand ranges; `u32` with any signed type is `i32`, wrapping, with W-MIXED-U32 | `u8 + i8` is `i16`; `u16 + i8` is `i32` |
| **`-` on two unsigned operands** | **the signed type one width up** (`u32 - u32` stays `i32`, wrapping) | `u8 - u8` is `i16`, so `hp - d` is never a silent underflow; `max(0, hp - d)` is `i16` and needs `as u8` |
| **`*` on two integers** | **the next width up** from the wider operand (`u32`/`i32` stay, wrapping) | `u8 * u8` is `u16`: `56 * age` with a `u8` age cannot wrap (≤ 14,280) |
| `u8`/`i8` with `fx` | `fx`; the integer converts exactly | |
| wider integer with `fx` | **error** D-MIXED-WIDTH: "convert explicitly: `(ticks as fx)` is interpreter-checked, or use px" | `fx` holds ±127.996, so a `u16` can't convert silently (review F3.4) |
| integer up to 16 bits with `px` | `px`; the integer converts exactly | `pos.x += vx` with an `i8` |
| `u32`/`i32` with `px` | error D-MIXED-WIDTH | |
| `fx` with `px` | `px` | |

**Rounding, per operation.**

| operation | definition | rounds |
|---|---|---|
| integer `/` | truncate toward zero; `%` takes the dividend's sign (C99). Division by zero: the interpreter stops with an error; the ROM's routine yields all-ones / 0; the oracle treats an interpreter divide-by-zero as a test failure, never as a mismatch | toward zero |
| `fx × fx` | the 32-bit signed product, **arithmetic shift right by 8**, wrapped to 16 bits | toward −∞ (floor) |
| `px × fx` | the 40-bit signed product, arithmetic shift right by 8, wrapped to 24 bits | floor |
| `fx ÷ fx`, `px ÷ fx` | `(a << 8) / b` in 32 (40) bits, truncating | toward zero |
| `as` from `fx`/`px` to an integer | **arithmetic shift out the 8 fractional bits, then take the low bits** of the target width; checked in the interpreter unless `as!` | floor |
| `as` between integers | take the low bits of the two's-complement representation | n/a |
| `floor`, `ceil`, `round` | explicit, on `fx`/`px`, returning the same type with a zero fraction; `round` is half away from zero | as named |
| `>>` on a signed value | arithmetic shift | floor (W-SHIFT-SIGNED-DIVIDE when it feeds arithmetic; raster/S:14) |
| literals | round to nearest 1/256, ties away from zero, with W-INEXACT-LITERAL (ruling 5) | nearest |
| `+|`, `+|=`, `-|`, `-|=` | saturating add and subtract at the type's bounds (ruling 3, Zig's spelling) | n/a |
| everything else | wraps (ruling 3) | n/a |

**Changed** from the draft: fixed-point products floor (arithmetic shift) rather than truncating toward zero, because that is what the SM83 does in bounded cycles and what every GBDK fixed-point library does [R]; `as` to an integer floors for the same reason. **Revision 1:** the draft had the product rule both ways between parts 3 and 4 (review F3); the subtraction and product widening rules are new, chosen so the review's two cited bugs (`hp - d` underflow, `56 * age` overflow) are caught or prevented by type, which the draft claimed and did not deliver. Both are in S2's torture corpus.

- **`sin`, `rand`, `aim`** as drafted. The `SIN`, `ATAN` and `rand` sequences are emitted by `ldh schema tables --json` from one Rust function that both the interpreter and the compiler's table emitter call, so there is one source.
- **`rand` streams:** `rand(a, b)` uses the scene's default stream; `rng name` declares a named stream as a `var`-like item (`rng bag seeded 7`), used as `bag.rand(a, b)`. A link game's garbage lines would use their own stream (blocks/S:216; link is outside edition 1).

## 7. Drawing

Adopted, with the display physics stated (review F1, F7). Hardware figures: [V] marks a figure the review verified against Pan Docs on 2026-11-07 (page named), [I] my arithmetic from those.

- **Text goes to the window by default** when the scene declares one (`hud`, `messages`), otherwise to the background. `text … on bg` and `text … on win` are explicit. This is the shmup's "text scrolls away" (shmup/S:20): the default is the layer that doesn't scroll. Where the only window is a top HUD, `text … on win at (c, r)` with `r` below the HUD shows through a second window segment (the compiler adds an LYC entry that re-enables the window at line 8r; the window's line counter continues from the HUD's rows, Pan Docs ▸ Window [V], so the overlay's tiles sit in the window map after the HUD's rows). That is the home for the shmup's "PAUSE" (review F22).
- **`text` coordinates are screen tiles** for the window and **map cells** for `on bg` (blocks/S:186 asked).
- **Sprites:** screen position is `floor(pos) − floor(camera)` per axis, as drafted. An actor whose sprite is off-screen costs no OAM entry. **OAM order is one rule:** the scene's single actors in spawn order, then pools in declaration order, slots in index order; the flicker kernel rotates the start index. (**Revision 1:** 04 and 05 stated it two ways; review N2.)
- **Commit groups.** Every background write made during a tick (`settile`, `text`, `blit`, `anim` tile data, the camera streamer's columns) is appended to the write queue and tagged with the tick's *commit group*. The group closes when the tick's logic ends. **The VBlank handler commits only closed groups**, whole, never a partial one: it drains up to the committed boundary the main loop published, so a tick still running when VBlank arrives commits nothing new and the previous picture stays (that is a lag frame). The hardware facts behind the budget: VBlank is 10 lines of 456 dots = 4,560 dots = 1,140 M-cycles [V Pan Docs ▸ Rendering]; OAM DMA takes 160 M-cycles [V ▸ OAM DMA]; the rest is the queue's and the audio driver's. B, the bytes one VBlank can commit after DMA and bookkeeping, is **about 150 by arithmetic** [I: (1,140 − 160 − ~120) ÷ ~5.5 M-cycles per byte for the best stack-popping copy] and is **measured in S3**; the mechanism in [05-runtime-kernels.md](05-runtime-kernels.md) ▸ Background.
- **A group larger than B cannot be committed atomically with the LCD on**: the PPU draws whatever the tile map holds every frame, so nothing "holds" a picture [V Pan Docs ▸ Rendering]. The draft's "the display is held" named no mechanism (review F1). There are exactly two physical ways to get atomicity above B, and the language exposes both:
  1. **`cut { }`**: the LCD is turned off (legal only inside VBlank [V ▸ LCDC]), the body's writes go straight to VRAM without a budget, the LCD is turned on; the screen is white for those frames and the first frame after re-enabling [V ▸ LCDC: "the screen will stay blank during the first frame"].
  2. **A back buffer, `map … double`**: the second background map (LCDC bit 3 selects `$9800` or `$9C00` [V ▸ LCDC]) is the hidden copy; writes to a `double` map go to the hidden map over as many closed groups as they take, and the group that completes the redraw ends with one LCDC write in VBlank that flips the maps. The old picture shows until the flip: **that is "lag, not tear"**, and it is what the blocks agent built by hand with SCX (blocks/S:7–8). Cost: the second map's 1 KB of VRAM (tile *data* is unaffected) and, in edition 1, the window cannot be used in the same scene (the window map would need the same region; D-DOUBLE-WITH-WINDOW), so a `double` scene's panel text is written to both buffers (2× the bytes) or drawn with sprites.
- **A group over B outside those two is an error by default, and tearing is the author's opt-in** (ruled, rulings ▸ Second round 1). A constant-size tick (every `text`, `blit`, `settile` in one straight-line tick) that sums over B is D-WRITES-EXCEED-BUDGET at compile time; a dynamic one is a debug error in `ldh run` (exit 1 unless `--allow-debug`). The author may opt in for a block, `allow tear { … }`, or a whole scene, `scene Boss allow tear { … }`: inside, a group over B is committed in order over several VBlanks while logic runs at full rate, the trace counts each **`tear`**, and the oracle compares the count but does not treat an opted-in tear as a failure. *Why (Ben):* the author should be in control; they may like the effect, or want full speed during one transition or fight. A tear outside an opt-in can still happen on the ROM when a dynamic group slips past the interpreter's runs; it is counted the same way and the oracle reports it as a divergence from a run that did not tear. The ROM never stalls the picture, because it can't.
- **Logic-readable maps.** Logic that reads a map it also writes (Sokoban's cells, the blocks stack) cannot read VRAM: it is stale until the commit and inaccessible during mode 3 [V ▸ Rendering]. A map declares its storage: **`ram`** keeps a WRAM shadow of width × height bytes (Sokoban's 10×8 level is 80 bytes; the blocks well 10×18 is 180) that reads and writes go through, counted in `ldh budget --wram`; **`edits N`** keeps the ROM map plus an edit log of N `(cell, tile)` entries for streamed maps too large to shadow (the scroller's 128×17 = 2,176 bytes would not fit), where a read is a ROM lookup patched by a log scan; a map that is never written needs neither. Writing a map that declared neither is D-MAP-NEEDS-STORAGE.
- **`cut [fade N] { body }`, pacing and tick count** (review F7). The statement is a primitive wait. Its timeline, identical in the interpreter and the ROM: (1) **fade-out**, N ticks, during which every other owner in the scene is suspended as by `suspend others`, `ticks` advances, input is sampled but no other owner sees it; (2) **the body**, which may not wait (it is a proc body), runs at the start of the *next* tick's phase 3 in the cutting trail's slot, its writes unbudgeted; (3) **fade-in**, N ticks, others still suspended; then the cutting script continues in the tick after. Total logical cost: 2N ticks (A5's "32 frames ± 2" for `cut fade 16` is exactly 32) and 0 ticks for a bare `cut { }`. On the ROM the body's writes need the LCD off: the VBlank handler before the body's tick turns the LCD off (it is in VBlank), the main loop runs the body writing VRAM directly, turns the LCD on, and waits for the next VBlank, which starts the following tick. The frames with the LCD off are real frames, **not ticks**: `ticks` does not advance, the tick-ready flag is not set, and they are counted in the trace as `lcd_off` frames, which the oracle ignores and gbcli measures. While the LCD is off there is no VBlank interrupt [V ▸ Interrupt Sources: VBlank is requested on entering mode 1], so **the timer interrupt paces the audio driver** at 64 Hz [I: TIMA at 4,096 Hz with TMA = 192 overflows every 64 counts] for those frames; a cut's music runs ≤ 7% fast for its duration, which is 2–4 frames for a 360-tile redraw [I: 360 × 16 bytes of tile data would be 5,760 bytes at ~5 M-cycles each = 28,800 M-cycles ≈ 1.6 frames; a 360-byte map redraw is a tenth of that]. S3(e) measures both. The fades step BGP/OBP0/OBP1 every N/4 ticks through 4 shades to white (fade-out) and back; on GBC the same schedule drives the palette registers.
- **Scene start is an implicit `cut { }` by default, with `goto X seamless` as the opt-out** (ruled, rulings ▸ Second round 4). By default the new scene's map and first-tick draws happen with the LCD off, so a scene never shows a half-drawn first frame; the cost is the white frames above, and `cut fade N { goto X }` is how an author gets a fade instead. Under `seamless` there are no blank frames: the new scene's first-tick writes go through the normal budget, or into a `double` back buffer if its map declares one, and a first frame that does not fit is the over-B case above (an error, or a counted tear inside an opt-in).
- **Camera**: `camera` is a `v2`; the runtime streams rows and columns. `camera` is clamped to the map; writes beyond the map's size warn in the interpreter. Max camera speed compatible with B is checked statically from `const`s where possible and at run time in the interpreter otherwise.
- **Raster bands** as drafted, with one restriction: a band expression may use `line` only as an index (`road[line]`, `sin(line + t, 32)`), not in open arithmetic (D-BAND-NOT-TABLE: "precompute into a table"), because a per-line multiply over 96 lines costs most of a frame ([06-compilation.md](06-compilation.md) ▸ Interrupts; review F8). Band expressions are `fn`-pure (checked). The compiler reports, per band, "LYC split" or "HBlank table, N M-cycles per line, M to fill".

## 8. Data

Adopted (arrays, tables, templates, text layout, saving). `blit(picture, col, row)` draws a picture as background tiles (rpg/S asked for `blit`); a full-screen `blit` outside a cut, a `double` map or an `allow tear` is D-WRITES-EXCEED-BUDGET by §7. `has_save(slot)` as drafted.

## 9. Menus

Adopted. `menu` is a `std` task written in LoadHigh (ruled; [05-runtime-kernels.md](05-runtime-kernels.md)); its cursor state lives in the task frame of the caller, so two menus never share a cursor (rpg/S:45, 133). `menu [items…]` shows the texts; `menu targets arr` takes an array of records with a `name: text` field and an `hp` field, or a pool, shows the names, skips entries with `hp == 0` or dead slots, and returns the chosen *index* (an `arr.Index`, or a `Kind?` for a pool), so background-tile enemies are targetable (review F14). `disabled [i, j]` takes indexes. The result type is the built-in union `Choice { Pick(index: u8), Back }`, and `if c == back` and `match c { Pick(i) => …, Back => … }` both work.

## 10. Link cable

Lockstep, lossless, one byte each way per tick that calls `link`, as drafted, **but outside edition 1** (ruled: gbcli cannot run two linked units, so it cannot be oracled). The sketch stays so the blocks game remains expressible on paper; the wire protocol, roles, stall rules and a two-unit `test` form are the backlog entry's content. D-LINK-TWICE and L-LINK-NOT-FIRST stay in the catalog as the checks that sketch implies.

## 11. The oracle

Adopted. The compared state is defined precisely in [06-compilation.md](06-compilation.md) ▸ Trace: every `var`, every scene field, every live actor's fields and generation, every pool's occupancy, the camera, `ticks`, each RNG stream's state, and the counters `lag`, `tear` and `lcd_off`. Not compared: script resume points, OAM order, timers' internal counters. **The interpreter runs the typed AST, not the compiler's IR** (ruled; review F9), so a disagreement means one side is wrong and the oracle's job is to say which tick and which field.

## Rulings

Rulings 1, 2, 3 and 5 of the draft are accepted as recommended ([rulings](../2026-11-07-rulings-design-review.md)): spawn and `goto` take effect next tick; events are synchronous with a compile-time depth bound; integer overflow wraps, with `+|=` saturating; inexact literals warn and `ldh fix` rewrites them.

**Ruling 4 is ruled** ([rulings](../2026-11-07-rulings-design-review.md) ▸ Second round 1): **errors by default, tearing as the author's opt-in.** The draft's default, "over-budget background writes hold the display (lag, never tear)", is physically available only two ways, a back buffer or the LCD off (§7), and those stay the atomic paths. A group over B with neither is a compile-time error when constant and an interpreter debug error when dynamic; `allow tear { … }` or `scene X allow tear` lets the commit trickle out in order over several VBlanks at full logic rate, counted in the trace and not a failure for the oracle. The designer's recommendation had been "error early, tear last and report it" with no opt-in; Ben added the opt-in so the author decides, and the spelling is the designer's. The platformer's and Sokoban's per-tick writes (≤ 24 bytes [I: two cells × 4 tiles × old and new, plus a HUD counter]) are an order of magnitude under the arithmetic B, so the three edition-1 games never meet this case outside their level loads, which are cuts.

Also ruled in the second round, and applied in this part: `goto X seamless` opts out of the implicit cut at a scene start (§7); B is one measured constant for edition 1 and a per-game override waits.

## Semantics the draft didn't cover

- **Power-on:** `var`s take their initializers; `saved` vars take their initializers too (not SRAM) until `restore` is called, so a game decides when to load. The start scene begins at tick 0, inside its implicit cut.
- **Determinism inputs:** the only sources of nondeterminism are input, SRAM contents and the power-on seed (default 1). `target()` is a constant per build, not a runtime probe, so DMG/GBC branches are compiled out. (A `both` build is outside edition 1, ruled; the boot-time model select goes with it, review N3.)
- **Scene memory on `goto`:** §3 ▸ Lifecycle.
