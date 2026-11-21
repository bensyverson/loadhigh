# Recommendation: the `double` flip delay from S3(b) run 3 (2026-11-07)

> **Correction (2026-11-20, leaf `8XJh4q`):** the spike folders were retired (rulings ▸ Hundred-twenty-second round 7), so the commands below that run code or read data under `spikes/` no longer run on the current tree; check out a commit before 2026-11-20 to rerun them.

Job leaf `4BHt8V`. Inputs: [S3(a)(b)](2026-11-07-spike-s3ab-vblank.md) ▸ run 3, [S3(c)(d)](2026-11-07-spike-s3cd-stat.md), [04](design/04-semantics.md) §7 and §11, [06](design/06-compilation.md) ▸ Interrupts and Trace, [10](design/10-risks-spikes.md) ▸ S3(b), [rulings](2026-11-07-rulings-design-review.md) ▸ Tenth round 3 (B = 170, E = 5) and Eleventh round 4 (process). A breaker on another model reviews this next. Nothing here is applied.

**Recommendation.** Take option 1, with two additions. (a) **Tick-locked drain:** the VBlank handler drains only for a published frame (and while main code is blocked on a full queue), so a backlog drains B per tick, never per frame. (b) **The flip shows when the drain reaches it**, and the interpreter runs the same drain over the same charges, so both sides show it on the same tick. (c) **Two lanes:** visible-map writes drain ahead of the `double` lane, so a HUD write never waits behind a catch-up. (d) **A read-only `pending` flag** on a `double` map, true until its flip shows, which gives option 3 as an opt-in (`wait until !well.pending`). Option 2 goes to the backlog.

## What was measured

The interpreter's flip tick can be computed from B and E. A model of the drain (per tick: budget 170, stop before an item that does not fit; an entry costs `length + E`, a group header E, a flip E) puts run 3's second flip at c = 16, three ticks after its commit at c = 13. I re-checked the spike's ROMs against that picture. I copied `spikes/s3/` to a scratch directory and changed two lines: `s3b.py`'s `w_run3` applies redraw B at `c == 16` instead of `c == 13`, and `include/b_common.inc` sets `DRAIN_B EQU 170`. Then I ran `python3 s3.py b WORKDIR`, sandbox off, for `b3_double` and `b3h_double_hud`. Results:

- **600/600 frames match in both ROMs**, with and without the HUD.
- The same captures re-checked with the flip at c = 13 fail on 57 frames, and at c = 15 or c = 17 on 19 frames each (`S3_REUSE=1`). The model is exact to the tick.
- **S3(c)(d)'s 60 undiagnosed HUD frames** stay at B = 176 and are gone at B = 170. Nothing else changed, but the cause is still not diagnosed. My hypothesis: the 176-byte drain overran line 0 under the STAT work, which left a 7 M margin.

These runs had no lag frames, so per-frame and per-tick draining agree here. The tick lock itself is unbuilt and unmeasured.

> **Correction (2026-11-07, after the break).** Three claims above were weaker than stated. (1) The run did not test sensitivity to B: the model predicts the same flip ticks at B = 176 and at 170, and the original 57-frame result already was a flip at c = 16. Probe (i) below supplies that test. (2) The 60 HUD frames now have raster evidence, not just a hypothesis (below). (3) The tick lock has since been probed under forced lag (probe (ii) below), so it is no longer unmeasured.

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

> **Superseded in part (2026-11-07).** The edits as applied differ from this draft. They charge a group header H = 8 and a flip F = 11, not E, and they fold in the breaker's six amendments. The applied text is in 04 §7 and §11, 05 ▸ Background, 06 ▸ Interrupts, Memory layout, The target seam, Budgets and Trace, and 10 ▸ R17 and S3(b), each marked Revision 3. See "Application" at the end.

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

## Independent break (Fable, 2026-11-07): AGREE, with six amendments

Briefed with the proposal's conclusion, the findings and the design, not this doc's reasoning. Its verdict, verbatim from its report file (`4BHt8V-break.md`, session scratchpad; probe `4BHt8V-drainsim.py`), follows.

> # Breaker's verdict on the double-flip proposal (4BHt8V, 2026-11-07)
> 
> Read without `project/2026-11-07-rec-double-flip.md`, as briefed. Sources: 04 §3, §7, §11; 05 ▸ Background, Cuts; 06 ▸ Interrupts, Memory layout, Trace; 10 ▸ S3; the two S3 findings; the spike's `hwlayer.inc`, `harness.inc`, `b3_double.inc`, `b_common.inc`, `s3b.py`. One probe: a drain-model simulation at `/private/tmp/claude-501/-Users-ben-git-loadhigh/189418f0-7053-477e-af12-bdf5a1206a2f/scratchpad/4BHt8V-drainsim.py` (`python3 -I` on that path).
> 
> ## Verdict: AGREE, with six amendments that do not change the substance
> 
> The core move is sound: once the drain runs exactly once per published tick, the queue's state is a function of the program's writes alone, so the interpreter can replay it and the flip tick, the backlog and the tear count all become computable. I tried the cases the brief names and found no case where the two sides compute a different flip tick, provided the amendments below are adopted. I found no new divergence source that is not already a declared shared contract (like `ldh-tables`), and the two-lane order is observable but not in a way that is worse than today's single queue. The evidence is consistent with the model but weaker than claimed (below).
> 
> ## Case by case
> 
> - **Lag frames.** Tick-locking makes them invisible to the queue; the ROM's extra VBlanks do nothing. That is the whole point and it holds. Today's handler drains on every VBlank (`spikes/s3/include/hwlayer.inc:151` `jr z, .drain` and `:209–211`; line numbers are from the file as of 22:01, which S3(e)'s cut-timer work is editing concurrently), which is why `tear` could not be compared (04 §7 "a backlog … keeps draining on lag frames"; §11 check C5). The proposal reverses that sentence; 04 §7 and 05 ▸ Background must be edited, not appended to.
> - **Cuts and the implicit cut.** The LCD-off flush drains everything unbudgeted (`hwlayer.inc:751–784`, `FlushPublished`; 05 ▸ Cuts K1), so a cut zeroes the backlog and executes every pending flip while nothing is visible. Both sides agree: backlog 0, shown buffer = latest commit, from the first tick after the cut. No issue.
> - **`goto X seamless`.** The old scene's backlog (twins included) survives the change and keeps draining B per tick under the new scene's first ticks; the new scene's first-tick writes queue behind it. Deterministic, but it means the backlog and `hMapSelect` are *program-level* state, not scene state, and there is physically one shown-buffer bit (LCDC bit 3), not one per map. Amendment 1 below.
> - **Queue full.** The blocked drain is deterministic as long as it is "one drain per retry": the number of retries depends only on queue contents. Two cautions. (a) "Full" is a physical-bytes condition (8-byte headers, padding, a ring's wrap), so the interpreter must model the queue's physical encoding, not only charged bytes. (b) A blocked drain can execute a flip on a lag frame, which shows the new background under the previous tick's objects for that frame; the trace agrees, the picture is mixed. Amendment 2.
> - **HUD groups across a budget stop.** With the visible lane first, a visible group can be split only by the visible lane's own excess over B, which is already the error/opt-in case. The lane split removes the one way today's FIFO could stall a HUD or a streamer column behind twins. No new failure.
> - **Kills and spawns.** They do not touch the queue; `pending` is read-only. No interaction.
> - **STAT and raster.** The split and the bands never drain (06 ▸ "Spare HBlank windows … edition 1 does not"), K3 is unchanged, and a lag frame's `StatLagRestore` path must simply stop falling through to the drain. No issue.
> 
> ## Does the two-lane order break commit-group atomicity? Observable?
> 
> Yes, it is observable, in exactly one way: a tick that writes a visible map (HUD rows of a shared `double` map, a window, tile data) *and* commits a `double` redraw shows the visible part on its own tick and the flip when the double lane reaches it. Under today's FIFO the two would wait together (05 ▸ Background queues the next entries "behind the catch-up"), so FIFO is atomic across lanes but stalls every visible write, HUD counters and streamer columns included, for the whole backlog. The lane split is the right trade, and `pending` is the author's tool (`wait until !well.pending; text score`). But 04 §7's "a tick publishes its whole frame at once" is now false for two things, the flip and anything in the other lane, and must say so. For the blocks game the panel is on the background beside the well (05 ▸ blocks), i.e. in the double lane, so it stays atomic with the well; the HUD-sharing case is the one that desyncs. Amendment 3.
> 
> Within a lane, order and atomicity are unchanged: twins still precede the next redraw's entries into the same physical map, which matters where they overlap (run 3: A's twins cover columns 0–19, B writes 12–31; `b3_double.inc:5–6`).
> 
> ## Does compared `tear`/backlog leak timing in a way 04 §11 forbids?
> 
> §11 forbids comparing what the interpreter cannot compute. The proposal makes these computable by freezing B, E, the per-record charges and the entry shaping as semantic constants, so it satisfies §11's letter and intent. What it does do, and should say plainly: **B and E stop being budgets and become semantics.** A game that reads `pending` behaves differently under a different B (a per-game override, a GBC or NES profile), and a re-measurement of B is a semantics change, edition-level. The portability audit and 06 ▸ The target seam should list B/E as behavior-affecting profile constants. Acceptable, because the alternative is a flip tick nobody can predict.
> 
> Two definitional gaps that would become real divergence sources if left open (amendment 4):
> - `tear` must be defined per *drain stop*, not per torn *frame*: under tick-locking a torn picture persists through lag frames, so a per-frame count is still timing-dependent. The spike counts per stop (`hwlayer.inc:641` `TearScan`, called once per drain from the handler).
> - 05 ▸ Background says a stop "that leaves an entry … addressed to the visible map pending is a tear"; the spike counts only when some visible entry of the stopped group drained *and* some is pending (`hwlayer.inc:637–639`, the comment above `TearScan`). These differ for a wholly pending group. Pick one; the tenth-round O(1) count must implement that one.
> 
> ## Is the interpreter's drain really the ROM's drain? The shared-contract requirement
> 
> The flip tick is sensitive to one E. So the following must be one function both executors call, the way `ldh-tables` is for arithmetic: how `settile`, `text`, `blit`, `anim` and the streamer chunk into entries (one entry per row? per cell? the 128-byte cap at `hwlayer.inc:951`), the page-split rule (`hwlayer.inc:975`; S3(a)(b) choice 7), the per-lane group header (one header per lane per tick, or only when the lane has entries?), and the twins' count and position. Today an approximation serves the budget checker; under the proposal an off-by-one entry is a tick-shifted flip and an oracle divergence. This is a requirement, not a flaw, and it has a benefit: the oracle then verifies the budget checker for free. Amendment 5.
> 
> ## The group-header charge (SUSPECTED, arithmetic from S3(a)'s own calibration)
> 
> S3(a)'s calibration (finding, line 46) puts a group record at 25 M plus a 7 M loop head = 32 M real; charged E = 5 × 4.5 = 22.5 M, an under-charge of 9.5 M per header, and a flip is similar. Entries are charged near-exactly (20-byte: 112 real vs 112.5). The 5% margin at B = 170 is about 40 M. Under the proposal a `double` backlog starves the per-tick headers behind it for up to the stated 7–8 ticks, so a later drain can meet 7–8 headers plus entries in one go: 8 × 9.5 = 76 M over, past the margin, and the trailing entry's bytes land in line 0's mode 3 and are silently dropped (04 §7 [V]: writes after mode 3 starts are ignored), which no counter and no trace field sees. Fix: charge non-entry records ⌈32 ÷ 4.5⌉ = 8, or append no header for a lane with no entries. Cheap, and it should be pinned before the charges become semantics. Amendment 6.
> 
> ## Is the evidence what it claims?
> 
> - The checked-in tree still has the old model and budget (`spikes/s3/s3b.py:89` `if c == 13`, `spikes/s3/include/b_common.inc:4` `DRAIN_B EQU 176`), so the 600/600 run is not reproducible from the tree as it stands; the edits must land with the finding.
> - **The result does not discriminate.** The simulation (`4BHt8V-drainsim.py`) gives flip-shown ticks `{10 ← 10, 16 ← 13}` at **both** B = 170 and B = 176, and the original 57-frame finding already was this prediction: 19 cycles × lags 1, 2, 3 at c = 13–15 (S3(a)(b) finding, line 81) is a flip at c = 16. So `b3_double` 600/600 at 170 restates a fit the old data already contained, and would also hold at 176. What the run shows is that the byte-charge model fits one traffic pattern; it does not show sensitivity to B.
> - **What it does not exercise:** tick-locked drain (the spike's main loop halts, so frames = ticks and the ROM's per-frame drain is indistinguishable from a per-tick one; S3(c)(d) line 46 reports `wLagFrames = 1`), two lanes (run 3's redraw ticks append only double records and twins; the HUD is drawn once at init, `b3_double.inc:24–28`), `pending`, a full queue (linear queue, QSIZE 2048), compared `tear`.
> - **`b3h_double_hud` 600/600 at 170 is new information** and the better half of the evidence: at 176 it had 60 undiagnosed mismatches that "match no tick" (S3(c)(d) lines 96–100). Their vanishing at 170 fits a drain overrun past line 0 (7 M margin at 176 with the STAT work), but that is my inference; the recommendation should name the cause before counting the cure as support.
> - Two probes would make the evidence discriminating and are cheap on the existing spike: (i) change B in the ROM only, keep the model at 170, and show the model's prediction fails (model sensitivity); (ii) a forced-lag run (burn 1.5 frames per tick in the harness) under a tick-locked handler, showing the flip tick unchanged and `wTear` equal to the model's count.
> 
> ## A better option missed? (SUSPECTED; the rejection's reasoning was withheld from me)
> 
> The rejected "`double` implies a RAM shadow and the catch-up copies only dirty cells" is, as worded, the *eager* variant and indeed moves the same bytes as twins. The *lazy* variant is different: keep one dirty bitmap per physical map (10 × 18 cells = 23 bytes each), mark both on `set`, and at each `commit` write the hidden map's dirty cells, which folds the catch-up into the next redraw instead of trailing the flip. For repeated redraws of the same region (the blocks well, the case `double` exists for) traffic halves, and for run 3's partial overlap it is no worse. It also removes twins, and their buffering of a whole redraw's data until the flip (04 §7 "2× the queue bytes"; 06's 256 B queue default is already stale against the spike's 2048), from `std.hw` entirely: the walk can be the `std.blocks.Playfield` kernel's own LoadHigh code, which both executors run from one source. It does not replace items 1, 2 or 4 of the proposal, which are needed whatever the catch-up strategy; it is a candidate for the catch-up alone, and the recommendation should say why it was not taken, if it was weighed.
> 
> ## Amendments (none changes the proposal's substance)
> 
> 1. The shown buffer is one program-level bit (`hMapSelect`), and the backlog is program-level state that survives `goto`; the trace's `display` field carries them as such, recorded after the tick's drain.
> 2. The blocked drain is one-shot: main code sets a request, the handler drains once and clears it, main code re-requests if still blocked. Say that a flip reached in a blocked drain shows on a lag frame, and have the checker size the queue from the drain model's worst backlog so a constant-size program never blocks. The interpreter models the queue's physical encoding.
> 3. 04 §7 "publishes its whole frame at once" becomes "everything but a `double` map's flip, which shows when the double lane reaches it; visible writes of the same tick do not wait for it". Rewrite m8 ("changes no state") and the "keeps draining on lag frames" sentence in place.
> 4. Define `tear` per drain stop and pick one of the two partial-group definitions; the O(1) count implements it.
> 5. Entry shaping, page splits, per-lane headers and twin placement are one shared function, like `ldh-tables`, with S0's oracle run as its test.
> 6. Charge group headers and flips 8, or append none for an empty lane, before B and E are frozen as semantics; add a mutation to S3 that piles 8 headers ahead of an entry and reads the raster position of its last byte.
> 
> ## Confirmed vs suspected
> 
> Confirmed by file:line or the simulation: the per-frame drain in the spike; the 57-frame pattern equals a c = 16 flip; the model's B-insensitivity on run 3; the 7-tick worst case; the tree's stale model and budget; the tear-definition mismatch between 05 and the spike. SUSPECTED: the header under-charge's practical reach (arithmetic, not measured); the cause of `b3h_double_hud`'s second class; whether the lazy catch-up was weighed.

## Application (2026-11-07, after the break)

Applied under rulings ▸ Eleventh round 4, pending Ben's read, with all six of the breaker's amendments. The edits are marked Revision 3 in 04 §7 and §11, in 05 ▸ Background, in 06 ▸ Interrupts (steps 2 and 3), Memory layout, The target seam, Budgets and Trace, and in 10 ▸ R17 and S3(b).

**Figures.** Unless a note says otherwise, every run is `python3 s3.py b WORKDIR` with the sandbox off. WORKDIR is a scratch directory with its own `.gbcli/`, and `ONLY`, `FLIP_A` and `FLIP_B` are environment variables of the scratch copy's `s3b.py`.

- **The checkout, with the two spike edits landed.** `s3b.py` applies redraw B at c == 16. `include/b_common.inc` defaults to `DRAIN_B EQU 170`, and `d_split.inc` keeps 176, its fill-to-exactly-B test, by defining it first. `python3 spikes/s3/s3.py b WORKDIR` gives:
  - `b3_double` and `b3h_double_hud`: **600/600** each.
  - Runs 1, 2, 4 and 5 are unchanged: 600, 582 + 18 white, 600, and 581 with `wTearUnallowed` 19.
  - The mutations still fail. No flush: 342. No twins: 591. LCDC from the shadow: 95 (was 114, because the model changed). Split constant: 95.
- **Probe (i): B changed in the ROM only.** These ROMs are `b3_double` with `DRAIN_B` 120 or 150 and `QSIZE` 3072. At 2048 the spike's linear queue overflowed at tick 14.
  - Against the 170 model (A at c = 10, B at c = 16): **133 and 57 frames fail**.
  - Against the model's own prediction at each B (A at 12 and B at 21 for B = 120; A at 11 and B at 18 for B = 150): **600/600** each, re-checked with `S3_REUSE=1`.
  - So the model responds to B and matches the ROM at three values of B.
- **Probe (ii): forced lag.** In `b3_double`, every odd tick burns about 26,000 M (a `dec bc` loop of 3,700), which gives 397 ticks in 600 frames. With today's per-frame drain, the best single flip tick for B, c = 14, still fails 12 frames; c = 15 fails 36 and c = 16 fails 48, so no single tick fits. With a **tick-locked handler**, where a frame with nothing published jumps past the drain (`TICK_LOCK` in the scratch `hwlayer.inc`): **600/600 at the model's c = 16**. The tear count was not exercised: run 3 has no visible writes, so `wTear` = 0 on both sides by construction.
- **The 60 HUD frames.** Run 3 under the HUD, rastered with `gbcli run --raster` over 600 frames at each B, using the scratch script `4BHt8V-raster.py`:
  - The drain starts at 346 M at both B = 176 and B = 170.
  - The budget-stop marker lands at **1,192 M in 76 frames at B = 176**, and at 1,175 M in 19 frames at B = 170.
  - The stop path runs about 27 M after the last copied byte (loop head 7, check and taken branch 9, `add sp` 4, marker 3, by instruction count). That puts the last byte near **1,165 M at B = 176, past line 0's mode 3 at 1,160**, and near 1,148 M at B = 170.
  - The cause, stated as **inferred, not traced**: the 176-byte drain overran the deadline, and VRAM ignored its last bytes. That fits "regions that match no tick" and their disappearance at 170.
- **The charge (amendment 6).** The real costs come from the S3(c)(d) record figures plus 7 M for the loop head that dispatches each record:
  - `gbcli measure GroupRec..DblCheck --iterations 12 --frames 4000` gives a minimum of 25 M.
  - `gbcli measure FlipRec..TwinCheck --iterations 12 --frames 4000` gives 39 M (min = max).
  - `gbcli measure DrainNext..GroupRec` gives a minimum of 7 M.
  - Each ran on `b3_double` at B = 170. A group header therefore costs 32 M and a flip 46 M, against 22.5 M charged as E.
  - **Decision: charge them, H = 8 and F = 11** (32 and 46 divided by 4.5, rounded up). A no-empty-header rule alone would leave every flip and every non-empty header under-charged, so it is not enough on its own. It is adopted as well, because it is free and stops two lanes from paying two headers a tick.
  - At B = 170 with H = 8 and F = 11, run 3's flip ticks are unchanged (model). The spike ROM rebuilt with those charges (`p_hf`) matches 600/600 with B at c = 16.
  - The breaker's mutation (8 headers piled ahead of an entry, rastered) was not built. It is an S3 follow-up.

**Not done, and why.** The tick lock and the two lanes exist only in probe ROMs and in the design text. The lanes and `pending` are unbuilt, and the tear count under the tick lock is unexercised (zero by construction above). All three belong to S0 or S7, when `std.hw` and its Rust model are written. The probe ROMs live in the session scratchpad (`4BHt8V/s3/rom/p_*`) and were not landed.

> **Correction (2026-11-08, leaf GDCyO9):** the tick lock, the two lanes and `pending` are now built in spikes/s3 behind opt-in defines and measured: the tick lock passes under forced lag (600/600), lanes order and `pending` match the model, but the lane switch costs 59 M, not 15–25, so two lanes overrun at B = 170 (B = 156 passes). See the [S3(a)(b) finding](2026-11-07-spike-s3ab-vblank.md) ▸ R17 and open question 6 in [11-open-questions.md](design/11-open-questions.md).

## The lazy dirty-cell catch-up (the breaker's alternative)

**Weighed, but only in part, before the break.** The recommendation weighed an eager dirty-cell catch-up that drops the cells the next redraw rewrites (option 2: run 3 lag 2 ticks, model). It did not weigh the breaker's form. In that form each physical map has a dirty bitmap (23 B for the 10 × 18 well), `set` marks both bitmaps, and each `commit` first writes the hidden map's dirty cells from the `ram` shadow, folding the catch-up into the next redraw. Twins then leave `std.hw`, and the walk becomes `std.blocks.Playfield` code in LoadHigh, which both executors run from one source.

**For the catch-up alone it is probably better**, for the case `double` exists for:
- A well redrawn in the same region sends each cell to each map once, not twice, which is about half the `double` lane's traffic (estimate).
- No redraw's data is buffered twice in the queue.
- Run 3's partial overlap is no worse: by the same arithmetic as option 2, the lag is 2 ticks instead of 3.

Its costs:
- `double` needs a `ram` shadow for any second redraw. The well has one already (180 B); a title screen or a `goto X seamless` map does not.
- The walk runs in the tick's logic budget.
- It replaces a mechanism S3 proved by mutation (`m_b3_notwins`, 591 frames) with one nothing has run.

It changes none of this recommendation's other items. **It was not adopted.** It belongs in the backlog with this un-park trigger: blocks un-parks, or a game's measured flip lag is visible. **For Ben:** when the blocks game is built, its line clears could use half the redraw traffic if `double` maps keep a RAM copy. Worth it then, not before.
