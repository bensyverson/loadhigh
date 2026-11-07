# Game 8 (falling blocks + link): strain report

These are four implementations of spec §8, written from the primers alone: [blocks.tick](blocks.tick), [blocks.rules](blocks.rules), [blocks.ts](blocks.ts) and [blocks.c](blocks.c). All four share one design, so the differences below come from the notations themselves.

## The shared design

- **The playfield is background tiles, double-buffered.** The map `well` is 32×18. Buffer 0 (wall, 10 cells, wall) sits at map columns 0–11 and buffer 1 at columns 16–27. Scroll x 0 or 128 picks which one is on screen. The side panel goes on the window layer at screen column 12 (WX = 103), so it doesn't move when the buffers flip. The settled stack exists only as tiles: collision and line tests all read `tile(well, …)` from the front buffer. The falling piece and the NEXT preview are sprites.
- **Why two buffers (T5).** After a 4-line clear, every row above the cleared lines moves, which can mean up to 170 tile writes. Doing that in place would either break the budget or show a half-moved field. So the new stack is written into the hidden buffer at 4 rows (40 tiles) per frame, over 5 frames, and the scroll flips on the next frame. Garbage rising is handled by the same rebuild. Both happen in a single plan: drop the cleared rows, then shift everything up by the waiting garbage.
- **Timeline after a lock on frame L:**
  - The 4 piece tiles are written at L.
  - If lines were cleared, the flash runs from L+1 to L+24: blank at L+1, 9 and 17; restore at L+5, 13 and 21.
  - The rebuild takes 5 frames. It starts the frame after the flash, or at L+1 when there is only garbage.
  - The flip and the next spawn happen on the frame after the rebuild.
  - With nothing to clear and no garbage waiting, the next piece spawns at L.
- **Frame order (Play):**
  1. Link exchange.
  2. DAS bookkeeping. This runs every Play frame, but the piece only moves while falling.
  3. Rotate (A takes priority over B), with kicks of 0, −1, then +1.
  4. Shift.
  5. Lock-delay reset, if something moved, `lock_t > 0` and fewer than 8 resets have been used.
  6. Gravity: `grav += 1`, and the piece falls when `grav >= G` (or `>= 2` during a soft drop).
  7. Grounded check: if `lock_t >= 30`, lock; otherwise `lock_t += 1`.

  The order is what produces the spec's numbers. Locking checks before it increments, so the piece locks exactly 30 frames after touchdown or after its 8th reset. Gravity increments before it checks, so a piece first falls 48 frames after it spawns.
- **Rotation data.** I wrote it myself, since the spec gives none. It is SRS-shaped: 3-wide pieces turn about cell (1,1), and I and O turn about the point (1.5, 0.5). The piece's box spawns at column 3, row 0, so the I's vertical states reach row −1. Space above the field counts as open. A piece that locks with any cell above row 0 tops out.
- **Randomness.** The 7-bag uses `rand` with Fisher–Yates (i = 6…1). Garbage gap columns come from the sender's own 8-bit LCG (`g = g·109 + 89 mod 256`, column = `((g>>4)·10)>>4`), seeded with the game seed. This keeps the two units' bags identical (see "Spec problems" below).

### Link protocol (identical in all four)

Each frame, each unit makes exactly one `link(byte)` call, at the start of the frame before any game logic. The high nibble of the byte is a tag and the low nibble is the payload.

| byte | meaning |
|---|---|
| `0x00` | NOP / alive |
| `0x10` | LOBBY: I'm in the 2P lobby (enables PRESS START on the other unit) |
| `0x2h` | SEED_HI: I pressed Start; my 8-bit seed's high nibble is h |
| `0x3l` | SEED_LO: the low nibble, sent on the next frame |
| `0x4g` | GARB: one garbage row with its gap at column g; more rows of this batch follow |
| `0x5g` | GARB_END: the last row of the batch, gap at g |
| `0x60` | TOPOUT: I topped out |

- **Handshake.** The leader sends HI on frame f and LO on f+1. Both units then enter Play together. If both press Start on the same frame, both are leaders and both use `max(mine, theirs)`.
- **Garbage.** The sender picks the gap columns and queues one byte per row (an 8-byte outbox). The receiver collects rows in a staging area and commits them to its incoming queue only when GARB_END arrives. That way a batch never straddles a spawn: clearing 4 lines adds exactly 4 rows (T6). Committed rows are applied at the receiver's next lock. The first row received ends up highest. Both units agree because the gap columns travel in the bytes rather than being derived on each side.
- **Results.** A unit that tops out sends TOPOUT on the next frame. If the byte it receives on that same frame is also TOPOUT, the result is DRAW; otherwise it is YOU LOSE. A unit that receives TOPOUT while still playing shows YOU WIN. Both units see the same pair of bytes, so they always agree.
- **Assumption.** `link()` is lossless and frame-locked (both units exchange the byte for the same frame). Everything above depends on that.

### Verification

I compiled the C against a throwaway stub runtime in `$TMPDIR` (not kept). It produced:

| test | result |
|---|---|
| T1 | 50 bags, every one a permutation |
| T2 | moves on frames 0, 16, 22, then it hit the wall |
| T3 | +3600 at level 2 |
| T4 | locked at 170 = 140 + 30 |
| T5 | at most 40 tile writes per frame during a 4-line clear |
| T6 | 4 bytes sent, the last one a GARB_END; the receiver got 2 rows with the right gaps, first one highest |
| T7 | falls on frames 48, 96, 144, … |

I also compiled the `.ts` with `tsc` against a stub `gbhl` and ran it under node. T2 gave 0, 16, 22, 28; T4 locked at 170; T5 peaked at 40 writes; T6 sent 4 bytes ending in END; T7 fell on 48, 96, …. I did not re-run T3 at level 2 on the TS; its level-0 check gave 1200. The `.tick` and `.rules` files were hand-mirrored from the same design and never executed.

---

## Tick

**INVENTED (3):**
1. Typed arrays, `const X: T[n] = [...]` and `var a: T[n]`. Needed for the cell table, gravity table, bag, queues and flash save.
2. `u32`, for the score.
3. A `fn` that assigns globals and calls `settile`/`text`/`link` (an instant procedure).

**CANNOT:** none.

**Where it strained most:**

- **No instant subroutine.** Tick's `fn` is pure, and `await task()` costs at least one frame ("every await … waits at least one frame"). But lock → line check → score → spawn must all happen in one frame. So `lock_piece`, `spawn_piece`, `exchange`, `track_das` and `plan_rebuild` all had to be the invented impure `fn`. That is a core need, not a convenience.
- **DAS couldn't be written the Tick way.** The natural form would be `on Right: move; await 16; loop: move; await 6`. But a shift must reset the lock timer *before* this frame's grounded check, and the order of `par`/`race` branches inside a frame is unspecified. So DAS became a counter in `track_das()`, run from an `every frame:` handler, which is the same counter as in C.
- **Draw order is a hidden trap.** Scene handlers run before the scene script, so a `sprite()` call from a scene handler would show last frame's piece. The pieces are drawn by `Mino` actors instead, because actors run after the scene script. The link handler, on the other hand, *must* be declared first so its results are known before the script runs.
- **`race` against `await until result != R_NONE`.** Is the condition tested before or after this frame's handlers? The primer says "at the start of a frame". If that means before the handlers, the game branch runs one extra step after the opponent's TOPOUT arrives. I had to add guards (`if result == R_NONE`) to make that harmless.

**Strongest:**

- **The line-clear sequence reads as the timeline.** `run_game` is a 9-line loop: `spawn → await fall() → lock → await flash() → plan → await rebuild()`.
- **`flash()`** is `yield; for t in 0..3: blank; await 4; restore; await 4`. That is the spec sentence, and it matches the frame numbers above exactly.
- **The lobby handshake** is straight-line code with a `yield` between HI and LO.
- **`race`** makes "the opponent topped out first" a single line.

**Confidence a compiler runs it as written: 3/5.** The inventions are small and easy to read, but several frame-order questions decide the numbers:
- Is `0..n` exclusive?
- When a task returns, does the caller continue in the same frame?
- Does `goto Play` start the new scene this frame? If so, Play's handler would call `link()` a second time in the handshake's last frame.
- Is `await until` checked before or after the handlers?

## Rules

**INVENTED (4):**
1. Typed arrays (as in Tick).
2. `u32`.
3. `fn name(args) -> T = expr`, a named pure expression. Without it, the 4-cell `fits` test would be pasted into about 10 rules.
4. Rules that continue onto indented lines after a comma.

**CANNOT:** none.

**Where it strained most:**

- **No loops.** Every visit to a cell became a binding over helper objects: `Row` ×18 and `Col` ×10, both invisible, plus the 4 non-preview `Mino`s as the piece's cells.
  - A full-row test is two rules: `Row w, Col c, tile(...) != empty => w.n += 1`, then `Row w, w.n == W => w.full = true`.
  - Spawning the helpers is a 30-item `enter` rule.
  - Sending garbage uses `Row d, d.y < send` as a counter. The END byte is right only if bindings visit rows in spawn order, which the primer doesn't specify.
- **The shuffle** is unrolled into one rule with six `k = rand(0, i), swap` groups.
- **Frame order had to be built by hand.** Each phase must take effect next frame, but rules see writes from earlier in the same pass. So the frame begins by snapshotting `ph = phase`, every phase rule tests `ph`, and same-frame chains go through flags (`lock_now`, `plan_now`, `spawn_now`, `rot_try`, `drop`, `dropped`, `topped`, `send`). That adds about 20 scratch variables. The kicks are 4 consecutive rules guarded by `rot_try`.
- **Grid rewrites didn't fit at all.** They need a `cell 16` map and a direction trigger, and they rewrite a local line of cells. A line clear is a row-wise compaction, a lock writes 4 scattered cells, and nothing chunks writes across frames.

**Strongest:**

- **DAS as a `timer`** is four rules that read like the spec: `pressed.RIGHT => das = 16, shift = 1` and `das done, held.right => das = 6, shift = 1`. That holds if the timer ticks down before the rules pass, which "true for exactly the pass in which it reached 0" implies.
- **The collapse plan** is declarative. `Row a, Row b, b.full, b.y > a.y => a.drop += 1` states "a kept row falls by the number of full rows below it." Then `dest = y + drop − take`. It's the cleanest statement of the clear of the four versions.
- **Link determinism comes free.** The link rules sit at the top of the list, the result is computed once, and `ph = OVER` stops this frame's falling rules.

**Confidence: 2/5.** The numbers depend on behavior the primer doesn't define:
- the order bindings are visited in;
- whether two bindings of the same kind (`Row a, Row b`) form a cross product;
- exactly when a timer decrements;
- whether `enter` and `frame` rules both fire on the entry frame;
- whether objects spawned this pass can be bound in the same pass;
- whether a kind without a `sprite` is drawn;
- signed/unsigned comparison (`d.y < clr_n - take` can be negative).

## Elm-TS

**INVENTED (3):**
1. A `u32` type alias.
2. An options object, `{ layer: "win" }`, for common.md's `layer=` keyword.
3. `fmt(n, width)` for zero-padded numbers. The subset allows only literal strings, so `"{score:06}"` has no TypeScript spelling.

**CANNOT:** none.

**Where it strained most:**

- **The map lives outside the model.** `settile(WELL, …)` mutates a module constant, because the primer says tile writes act "on the map value itself". So the stack, the game's main state, is not in `Model`, and `view` reads it through `v.map(WELL)`. That breaks the model/view split exactly where this game lives.
- **The Model has about 45 fields**, with fixed capacities only in comments (`u8[] // [18]`).
- **TypeScript `/` is float division**, so integer math needs `>> 2` or `| 0`. That looks like noise to a reader.
- **`Object.assign` resets** looked natural but allocate after `init`, so I wrote the fields out one by one.

**Strongest:**

- It is ordinary code. `fallStep` is 20 lines that match the frame order one to one, and the phase `switch` makes "one phase per frame" structural rather than hand-built.
- It is the only notation I could execute without a translator, and it reproduced T2, T4, T5, T6 and T7.

**Confidence: 4/5.** Only the formatting and keyword-argument spellings are invented. The open question is what the subset rejects, for example `new Array(n).fill(0)` in `init` and `for…of`.

## C

**INVENTED (3):**
1. `legend_t`, and pairing a legend table to `MAP` by name.
2. `text_win(s, col, row)` for `layer=win`.
3. `WINDOW_OFF` for `window(off)`. C has no keyword arguments, and the primer only says "same names".

**CANNOT:** none.

**Where it strained most:**

- **The blocking style a GBDK programmer would reach for doesn't survive the link.** `for (i = 0; i < 3; i++) { blank(); wait 4; … }` is natural, but every frame must still call `link()` exactly once. Every wait loop would need the exchange, plus an early exit when the opponent tops out. So the play loop became the same phase state machine as Elm-TS.
- **Keyword arguments.** `sprite(block, k, x, y, false, 0)` must spell out `flip` and `pal`, and the window layer needed its own function.
- **Number formatting** goes through `sprintf("%06lu")`, which GBDK supports.

**Strongest:**

- The 4-D `CELLS[7][4][4][2]` table and `int8_t` field math are exact and unsurprising.
- Every frame-order question has one answer, because it is just the order of statements.
- It ran: T1–T7 all checked out against the stub.

**Confidence: 4/5.** The only open points are the runtime spellings: the legend, `text_win`, `WINDOW_OFF`, and whether `tile(&well)` takes a pointer.

---

## Focus

### A playfield of background tiles

`tile`/`settile` fit all four notations equally well. Collision is "is this cell `empty`", and locking is 4 `settile`s.

The hard part was not the notation; it was **atomic display under the VRAM budget**. No primer or common.md primitive covers "commit these tile writes together", and none offers a hidden buffer. Building one took a 32-wide map, raw `scroll`, a window panel, and `reg.wx`, because `window(row)` sets only WY and a right-hand panel needs WX.

Two common.md questions changed real code:
- **Does `text()` take screen or map coordinates?** I assumed map coordinates, and offset GAME OVER by the front buffer.
- **Does `text()` cost budget every frame?** Elm-TS's `view` redraws text every frame, so the runtime would have to diff it.

**Rules' grid rewrites were no use** (see the Rules section). Rows as objects worked instead, at the cost of 28 helper objects.

**Proposal:** a common.md primitive such as `stage(map) … commit` (writes go to a back copy and become visible together, spread across frames within the budget). That would delete the double-buffer machinery from all four files.

### Frame-exact timing (DAS, lock delay)

In all four versions, the numbers come from **the order of operations within the frame**, not from any timing construct:
- shift resets the lock timer before the grounded check;
- the lock check comes before its increment (giving exactly 30);
- the gravity increment comes before its check (giving exactly 48);
- DAS is tracked every frame but only moves the piece while it falls.

How each notation handled it:
- **C and Elm-TS:** the counters read plainly.
- **Rules:** the `timer` is the best DAS spelling of the four. Lock delay can't be a timer, because it must pause while the piece is airborne, so it is a counter.
- **Tick:** `await` is ideal for the flash (fixed, nothing else running) and wrong for DAS (it interleaves with other per-frame logic, and branch order is undefined).

The lesson: `await N` suits exclusive animations, while concurrent frame-exact rules need a defined order. The primers should state the order inside `par`/`race` and when timers tick.

### The link protocol and agreement between units

Every version uses the same model: one exchange at the start of the frame, before any logic, with all decisions made from that frame's pair of bytes. That gives both units the same view.

- **Rules** fits this best: put the rules first and the order is just the list.
- **Elm-TS and C:** "call `exchange()` first" is a single line.
- **Tick** needs the handler declared first, guards against `race`/`await until` timing, and has an open question about whether `goto` mid-frame causes a second `link()`.

**The real agreement hazard is the shared `rand`.** If gap columns came from `rand`, the sender's bag would drift from the receiver's. The fix (the sender picks the gaps and transmits them, from a separate generator) is a protocol decision none of the notations helped with.

All four depend on `link()` being frame-locked and lossless. The real serial link is not, so common.md should say whether the runtime guarantees that.

## Which notation next

**Today, as the primers stand: Elm-TS.** It has the fewest, shallowest inventions, it is unambiguous enough that it ran on a stub unchanged, and its phase `switch` makes frame order structural.

**If Tick adopted two things — arrays, and a non-waiting `proc` — and fixed the order of handlers, `race` and `await until` within a frame, I'd pick Tick.** The lock → flash → rebuild → spawn sequence and the handshake read as timelines there and nowhere else.

**Rules** was the most expressive for DAS and the collapse plan, but the least predictable to compile.
