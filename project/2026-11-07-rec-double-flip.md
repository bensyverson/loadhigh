# Recommendation: the `double` flip delay from S3(b) run 3 (2026-11-07)

Job leaf `4BHt8V`. Inputs: [S3(a)(b)](2026-11-07-spike-s3ab-vblank.md) ▸ run 3, [S3(c)(d)](2026-11-07-spike-s3cd-stat.md), [04](design/04-semantics.md) §7 and §11, [06](design/06-compilation.md) ▸ Interrupts and Trace, [10](design/10-risks-spikes.md) ▸ S3(b), [rulings](2026-11-07-rulings-design-review.md) ▸ Tenth round 3 (B = 170, E = 5) and Eleventh round 4 (process). A breaker on another model reviews this next. Nothing here is applied.

**Recommendation.** Take option 1, with two additions. (a) **Tick-locked drain:** the VBlank handler drains only for a published frame (and while main code is blocked on a full queue), so a backlog drains B per tick, never per frame. (b) **The flip shows when the drain reaches it**, and the interpreter runs the same drain over the same charges, so both sides show it on the same tick. (c) **Two lanes:** visible-map writes drain ahead of the `double` lane, so a HUD write never waits behind a catch-up. (d) **A read-only `pending` flag** on a `double` map, true until its flip shows, which gives option 3 as an opt-in (`wait until !well.pending`). Option 2 goes to the backlog.

## What was measured

The interpreter's flip tick can be computed from B and E. A model of the drain (per tick: budget 170, stop before an item that does not fit; an entry costs `length + E`, a group header E, a flip E) puts run 3's second flip at c = 16, three ticks after its commit at c = 13. I re-checked the spike's ROMs against that picture. I copied `spikes/s3/` to a scratch directory and changed two lines: `s3b.py`'s `w_run3` applies redraw B at `c == 16` instead of `c == 13`, and `include/b_common.inc` sets `DRAIN_B EQU 170`. Then I ran `python3 s3.py b WORKDIR`, sandbox off, for `b3_double` and `b3h_double_hud`. Results:

- **600/600 frames match in both ROMs**, with and without the HUD.
- The same captures re-checked with the flip at c = 13 fail on 57 frames, and at c = 15 or c = 17 on 19 frames each (`S3_REUSE=1`). The model is exact to the tick.
- **S3(c)(d)'s 60 undiagnosed HUD frames** stay at B = 176 and are gone at B = 170. Nothing else changed, but the cause is still not diagnosed. My hypothesis: the 176-byte drain overran line 0 under the STAT work, which left a 7 M margin.

These runs had no lag frames, so per-frame and per-tick draining agree here. The tick lock itself is unbuilt and unmeasured.

## The options

**Option 1 (recommended).** The display lags; logic does not. Run 3: 3 ticks, on both sides. Worst case (model, B = 170): two full-screen redraws, each committed in one tick, back to back: 2 ticks for the first and 7 for the second; with 32-cell rows, 8. A full queue stalls the tick first, so queue capacity bounds the lag. The oracle compares the drain model directly (the trace fields below), bit for bit. On lag frames the backlog no longer drains, which is lost bandwidth, but nothing is wrong: a lag frame then truly changes nothing on screen, which 04 §7 already says it should. **What the author sees:** while a flip is queued, objects, scroll and palette move over the older background, just as during a redraw's own groups. `ldh budget` prints each redraw's worst flip lag. The author can space redraws apart, shrink them, or wait on `pending`. **Objects:** a sprite tied to map cells (a piece over the blocks stack) can sit over the pre-redraw cells for the lag. `pending` is the fix where it matters. **HUD:** without lanes, a `text` on the window queued behind 450 charged bytes of twins lags 2–3 ticks, and a multi-entry HUD group can straddle a budget stop. That is an unallowed tear, so the run fails, in a tick that is under B by itself. Run 3 has no visible writes, so this is by reading, not measured. Lanes remove it.

**Option 2 (`double` implies `ram`; the catch-up copies dirty cells from the shadow).** It only helps if the dirty set drops the cells the next redraw rewrites. Run 3: 2 ticks (model, optimistic: 216 of A's 360 cells). Worst case: 6 instead of 7. It still lags, so it still needs option 1's tick lock for the oracle. It costs a WRAM shadow even for maps that logic never reads, and a dirty-row scan with interrupts off that eats into B.

**Option 3 (`commit` waits until the flip shows).** Logic lags; the picture does not get better. Only the committing trail waits; every other owner's sprites still move over the old background, so the 57 mixed frames remain. Freezing everything stalls the game for 3–8 ticks per redraw. The resume tick is compared state, and per-frame draining makes it depend on lag frames, so it needs the tick lock too. `commit` becomes a wait, legal only in a task, which changes `std.blocks`. Better as option 1's opt-in.

**Considered:** `double` withdrawn for `cut` (part 10's other fallback) gives no lag but 2 white frames per redraw, a flash on every blocks line clear. Draining in spare HBlanks (06's lever) is timing-bound and backlogged already.

## Costs (estimates unless marked)

Lag is counted in ticks. With no lag frames, a tick is a frame. Each lag frame adds one frame, but under the tick lock it adds no tick.

| | lag, run 3 | lag, worst | interpreter = ROM | WRAM | cycles | ROM | author control |
|---|---|---|---|---|---|---|---|
| status quo | 3 (ROM), 0 (interp.) | 7–8 | no: per-frame drain | — | — | — | none |
| **1 + lanes + `pending`** | **3, measured** | 7–8, queue-bounded | yes: compared `display` | +3 B HRAM (lane limit, `pending`) | lag frames skip the drain (saves); second lane ~15–25 M/frame, so B ≈ 165, re-measure | ~60–90 B | spacing, size, `wait until !m.pending` |
| 2 (on top of 1) | 2 | 6 | with 1's lock | +W×H shadow (360–576 B) + ~20 B dirty rows | dirty-row scan ~180 M with IME off, so B ≈ 130 | ~200 B | `ram` forced |
| 3 | display 3, logic 3 | 7–8 each | with 1's lock | +1 B | as 1 | ~30 B | none; `commit` is task-only |

Interpreter cost of option 1: a drain model of roughly 200–300 lines of Rust. It must reproduce the compiler's entry segmentation (page splits, row runs), which becomes shared semantics. Comparing `display.backlog` catches any drift.

## Assumptions (for the breaker)

1. A tick publishes at most once per VBlank, and exactly one VBlank applies it. The spike built this: a tick starts only while `hFrameReady` is clear (spike choice 6).
2. The drain's stop rule counts charge only, never the clock. Timing variation lands in the 5% margin; a drain past the deadline loses writes, which is a B bug.
3. No logic reads VRAM or the shown map today, and the oracle doesn't compare pixels. So the flip only shows up in state through the new `display` and `pending`.
4. Only blocks and `goto X seamless` use `double`. Pong, Sokoban and the platformer use `cut`.
5. Visible-lane and `double`-lane entries address disjoint cells (the window's rows vs the background's rows, 04 §7 K4), so the order between lanes never shows.

**Gaps this exposes, not fixed here:** 04 §7's "whole closed groups, never a partial one" contradicts the budget stop. A `goto X seamless` with a `double` backlog from the old scene would drain it into the new map. 06's 256 B queue cannot hold one full-screen redraw plus its twins in the spike's record format (about 1 KB). 05 ▸ Background and part 10 ▸ S3(b)'s criterion ("equals the interpreter's picture of the shown tick") need the same edit.

## The edits (to apply on agreement)

**04 §7, commit-groups bullet.** Replace "a backlog from an earlier publication keeps draining on lag frames, because the limit is the handler's own copy." with:

> **The drain is tick-locked** (S3(b) run 3; rec-double-flip): it runs once per published frame, and on a frame with nothing published only while main code waits on a full queue, so a backlog drains B per tick, never per frame, and the interpreter, running the same drain over the same charges (an entry `length + E`, a group header E, a flip E), knows after every tick what has landed. The queue has two lanes: the **visible lane** (the window, a map that is not `double`, `allow tear` groups) drains first, and the **`double` lane** (hidden entries, flips, catch-up twins) gets what remains of B; they address disjoint cells.

**04 §7, `double` item.** After "it is what the blocks agent built by hand with SCX (blocks/S:7–8)." insert:

> The lag is defined to the tick: the flip shows in the first tick whose drain reaches it, on both sides. A redraw committed while an earlier catch-up is draining flips late (run 3: 3 ticks); until then the tick's objects, scroll and palette show over the older background, as during the redraw's own groups. A `double` map's read-only `pending` (spelling the designer's) is true from `commit` until the flip shows, so `wait until !well.pending` makes logic wait; `ldh budget --writes` prints each `double` map's worst flip lag.

**04 §7, over-B bullet.** Replace "the interpreter cannot predict the ROM's tear count, because a lag frame gives the drain an extra VBlank, so `tear` is a ROM *measurement*, reported in the trace and not compared" with "the tick-locked drain makes the tear count a function of the ticks, so `tear` is compared".

**04 §11.** Replace "**the ROM's timing measurements `lag`, `tear` and `lcd_off`**" with "**the ROM's timing measurements `lag` and `lcd_off`**", and add: "`tear` and the trace's `display` (each lane's backlog in charged bytes, each `double` map's shown buffer and `pending`) are compared, since the drain is tick-locked (§7)."

**06 ▸ Interrupts, step 3.** Replace "(3) Drain the write queue from its head up to `hDrainEnd`," with:

> (3) **Only if step 2 ran, or `hQueueWait` is set** (main code blocked on a full queue): drain the visible lane, then the `double` lane with what is left of B, each from its head up to its own limit (step 2 copies both),

**06 ▸ Trace format.** Replace "`measured:{lag, tear, tear_unallowed, lcd_off}`" with "`display:{backlog:{visible, double}, shown, pending, tear}, measured:{lag, tear_unallowed, lcd_off}`", and "so `lag`, `tear` and `lcd_off` are reported" with "so `lag` and `lcd_off` are reported".

## For Ben, in plain terms

When the game redraws a whole screen twice in quick succession, the second redraw can show up to a few frames late. Meanwhile the moving characters are drawn over the old background, never a broken picture. Should that short delay be allowed and predicted exactly by the test tool, with an opt-in for a game to wait for the redraw to show (recommended)? Or should the game's own logic always pause until the new screen shows?
