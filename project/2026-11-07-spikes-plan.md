# Plan: the pre-registered spikes (2026-11-07)

Details job leaf `fiFK44` ("Run the pre-registered spikes") from [design part 10](design/10-risks-spikes.md), after Revision 2 and its [second check](2026-11-07-loadhigh-design-check2.md), whose fixes are applied. Per ruling 5 ([decision](2026-11-07-decision-loadhigh.md)), no production implementation of LoadHigh starts until every risk in part 10's register (R1–R24) has evidence; the spikes produce that evidence, and the conviction review (`nhozmW`) reads it with Ben.

> Imported into `job` on 2026-11-07 under `fiFK44` (leaves `Soax1u` … `Zv0u4V`). From then on the tracker is the plan; edit leaves with `job edit`, not this block.

## What binds every leaf

- **The criteria are pre-registered.** Each spike's PASS/FAIL is part 10's text at the commit this plan was imported at. A spike that changes its criteria after running is a failed spike. A criterion that turns out to be unmeasurable is reported as such, with the reason, not rewritten.
- **Spike code is throwaway**, under `spikes/<spike>/` (for example `spikes/s3/`). It is not the toolchain's start, and nothing outside `spikes/` builds on it.
- **Each spike writes one dated finding doc** in `project/` (`YYYY-MM-DD-spike-sN-<topic>.md`) that names the command reproducing every figure and states PASS or FAIL per criterion, with what a FAIL changes in the design (part 10 says, per spike). Calibrate measurements against a known answer first ([evidence.md](agents/evidence.md)).
- **A FAIL is a result, not a defect.** The spike reports it with the part-10 fallback; the design change it implies is a decision for Ben, filed as a `decision` leaf, not made inside the spike.
- **The hardware side is gbcli** (`../gbcli`, its protocol over the server; `gbcli doctor` first). A gbcli capability the spike needs and lacks is reported, and the main thread files it in gbcli's tree; it is not worked around silently. Filed already: `sUOJQb` (a protocol version over the wire) and `7gGMeZ` (the `assets` op). **gbcli is in active development** (on GBC support as of 2026-11-07), so every finding records the gbcli it ran against: `gbcli --version`, the binary's build time and gbcli's HEAD commit; a figure that later moves can then be traced to gbcli rather than to the design.
- **Subagents don't run git** (local ruling in `AGENTS.md`); the integrator reviews the diff and commits.

## Order and why

Part 10 ▸ Spikes states the running order: **S3 and S4 first, in parallel**; then **S1 and S2**; then **S0**, which needs S1's pattern table, S2's interpreter and trace conventions, and S3's handlers; **S5, S6, S7 and S11** as their inputs exist. The `blockedBy` edges below are the real dependencies:

- S3 writes the hardware layer's VBlank and STAT handlers that S0 and S7 run on; S3(c)(d) and (e) reuse (a)(b)'s handler.
- S1's `spikes/patterns.md` is the frozen pattern table S0 and S7 lower from.
- S2's interpreter prototype and trace format are what S0 compares.
- S5 reconciles against S1's and S7's measured ROMs.
- S6's primer describes the surface S4 leaves standing, and its two unseen specs are written by the main thread after the primer is frozen (ruled), so S6 is three leaves.
- S11 depends on nothing here and can run alongside S3 and S4.

**Not leaves:** S8 (toolchain speed) is deferred until the front end exists, and R8 stands as an unmeasured risk accepted in writing, like R22; S9 (link) and S10 (`.pix` art) are in the [backlog](backlog.md). The results table for the conviction review is a leaf of its own, so `fiFK44`'s criterion has a leaf that checks it.

## Tasks

```yaml
tasks:
  - title: "S3(a)(b): the VBlank handler, the write budget B and E, and display atomicity"
    ref: s3ab
    desc: |
      Why: R3 (the per-frame VRAM write budget covers edition 1's writes) and R17 (one publication per tick gives a picture never torn or mixed between ticks) both rest on the VBlank handler of design part 6 ▸ Interrupts and part 4 §7, which no one has run. S0 and S7 run on this handler; S3(c)(d)(e) extend it. Runs first, in parallel with S4.

      What: the hardware layer's VBlank handler written in RGBDS as part 6 ▸ Interrupts specifies (the `hFrameReady` byte gating OAM DMA, `hMapSelect` owning LCDC bit 3, the main loop's flush of a published frame while the LCD is off, the drain up to `hDrainEnd`, the register shadows restored in the handler's order, input latched by the tick in phase 1, not by the handler), plus the test programs below, run on gbcli; and a finding doc with B, E and the atomicity results.

      Method and criteria, pre-registered in part 10 ▸ S3(a) and (b), restated:
      (a) Measure the drain after OAM DMA, the register restore and bookkeeping, stopping at the drain limit, with gbcli `measure` and `run --raster` (`ticks_into_line`, 912 per line), on two entry shapes: 2-byte map rows and 16-byte text runs. Solve the per-byte cost b and per-entry cost e in M-cycles; E = ceil(e / b); B = floor(T_drain / b), T_drain from the drain's start to the last M-cycle at which a VRAM write still lands before line 0's mode 3, less 5%.
      (b) Four runs with a gbcli `shot` every frame, each with two objects moving a pixel a tick, SCX advancing one a tick and a palette step every 8 ticks: (1) a 16-byte group each tick; (2) a 360-byte map redraw in `cut { }` with a `settile` queued in the cut's statement tick; (3) two 360-byte redraws in a row into a `double` map, each over three groups with a flip, in a scene with a top HUD; (4) `cut fade 16 { goto X }` into a scene with a HUD, with a `text` queued in the `goto`'s tick. A fifth run forces a group over B outside an `allow tear` opt-in.

      FAIL changes (part 10): the HBlank drain, coalescing adjacent entries at append, or audio on the timer interrupt (a); the publication mechanism, the cut's flush, LCDC ownership, the `double` catch-up, or `double` withdrawn for `cut` (b). These are Ben's calls; report them, don't apply them.

      Seams: spikes/s3/ (new); gbcli as a client only. Out of scope: the STAT handler and HUD split (next leaf), cut timing figures (S3(e) leaf), any compiler. Risk: gbcli's SameBoy core cannot report PPU modes or interrupt-dispatch cycles (crates/sameboy/src/support.rs), so "lands before mode 3" is a raster-position bound, stated with its arithmetic.
    criteria:
      - "S3(a): E <= 8 and B >= 112 + 7E with the measured E, measured on both entry shapes, with the arithmetic and commands in the finding doc"
      - "S3(a): a drain filled exactly to B lands its last byte before line 0's mode 3 in all of 600 frames"
      - "S3(b): in runs 1-4 every frame equals one tick's complete picture (background, objects, scroll, palette from the same tick), except LCD-off frames and the first frame after re-enable, which are blank white"
      - "S3(b): run 3's second redraw shows all of the first redraw's changes"
      - "S3(b): in runs 2 and 4 the queued write appears before the body's redraw, never over it"
      - "S3(b): the forced over-B run shows tear_unallowed >= 1 in the ROM trace and a frame matching neither tick"
      - "the finding doc states PASS or FAIL per criterion and what each FAIL changes"

  - title: "S3(c)(d): the STAT handler's per-line cost and the line-7 HUD split under load"
    ref: s3cd
    blockedBy: [s3ab]
    desc: |
      Why: R18 (interrupt interplay). Edition 1 needs a one-row top HUD, and part 6 ▸ Interrupts estimates the table-driven STAT handler at 50 M-cycles per line. If the split jitters or the per-line cost is wrong, HUD splits and raster bands change before anything is built on them.

      What: the STAT handler as part 6 specifies, on the VBlank handler from the S3(a)(b) leaf (spikes/s3/), and a finding doc.

      Method and criteria, pre-registered in part 10 ▸ S3(c) and (d), restated:
      (c) The STAT handler writing SCX on 96 lines with 10 objects on each line and the window on, 600 frames. Mode 3 can end as late as dot 369 with 10 objects, so a write is in mode 0 or the next mode 2 when it lands at `ticks_into_line` >= 738 on its own line or < 160 on the next. Measured cost plus 5 M-cycles for dispatch, added by hand (the profiler misses dispatch).
      (d) A one-row top HUD: the split entry at LYC = 7 (ruled: LYC = 8N - 1), busy-waiting to HBlank, writing WX = 167 and `rLCDC | OBJ` (read before the wait) in line 7's HBlank; a correct split lands its writes at `ticks_into_line` between 530 on line 7 and 160 on line 8; the queue full to B every frame; the densest hUGEDriver pattern in gbcli's templates playing; a bank switch every main-loop iteration; 600 frames.

      FAIL changes (part 10): per-line bands become LYC-only in edition 1 (c); the split path itself (a chained mode-0 interrupt, or a line earlier), audio on the timer interrupt, or `ei` before the drain (d). Ben's calls; report them.

      Seams: spikes/s3/. Out of scope: cut timing (next leaf).
    criteria:
      - "S3(c): every SCX write lands inside the position bound on all 96 lines of 600 frames"
      - "S3(c): measured per-line cost plus 5 M-cycles dispatch is <= 55 M-cycles"
      - "S3(d): the HUD's bottom edge is on the same line in all 600 screenshots, and both split writes land at ticks_into_line >= 530 on line 7, or < 160 on line 8, in every frame"
      - "S3(d): no corrupted frame and no audio dropout in --audio-log"
      - "the finding doc states PASS or FAIL per criterion and what each FAIL changes"

  - title: "S3(e): cut timing, LCD-off frames and audio through a cut"
    ref: s3e
    blockedBy: [s3ab]
    desc: |
      Why: R19 (cut pacing). Part 4 §7's tick table says `cut fade N` costs 2N ticks and a bare `cut` 1 tick, a map-only cut shows 2 white frames, and audio paced on the timer at TMA = 188 survives the LCD-off period. Spec A5 depends on it.

      What: the cut path on the S3 handler (spikes/s3/), traced on both sides: the ROM's `wTicks`, `LcdOffLog` and screenshots, and an interpreter-side trace of the same tick table (a minimal stand-in is fine; S2 builds the real interpreter prototype). A finding doc.

      Method, pre-registered in part 10 ▸ S3(e): `cut fade 16 { 360 map bytes }` and `cut { 360 map bytes }` with resident tile data; plus the same two with 5,760 bytes of tile data added to the body, reported but not gated.

      FAIL changes (part 10): A5 is re-scoped, or cuts count their LCD-off frames as ticks on both sides. Ben's call; report it.
    criteria:
      - "the fade cut resumes exactly 32 ticks after its statement in both the interpreter trace and the ROM's wTicks, and the bare cut after 1 tick"
      - "the white frames are 2 per map-only cut, counted from per-frame screenshots, with LcdOffLog reported and its counting rule stated before the run"
      - "music continues through each cut in --audio-log within 2% of tempo"
      - "the tile-data variants are reported with their figures, ungated"

  - title: "S4(1): transcribe the nine-game corpus and round-3 excerpts, and parse them"
    ref: s4t
    desc: |
      Why: R4 (the grammar covers the corpus and stays conflict-free), R14 (8x16 objects on paper), R23 (`inout` and exclusivity suffice), R24 (contextual keywords). The design's own examples broke the type rules unnoticed once (check C2), so S4 is in two parts: this transcription, then an independent type-and-effect pass on another model (next leaf). Runs first, in parallel with S3.

      What: the nine games of project/bakeoff/specs.md and the three round-3 excerpts transcribed into LoadHigh under spikes/s4/, every acceptance behavior written as a `test` block (except T6 link and A6 GBC, listed as deferred), and a transcription log of every place the grammar or library lacked a form. All twelve run through `uv run --no-cache scripts/ldh_grammar_check.py --conflicts` (extend the script to take files if it doesn't; it lives in scripts/ and keeps its tests). The review's RPG and blocks sketches are the first cases (part 10 ▸ S4 lists them: `while i < 2 max 8`, `Fight(target: foes.Index)`, `hurt(&foes[t].stats, d)`, `menu targets foes`, `map well … ram double` with a two-row HUD, DAS as a `press` handler, `Crate: Gridded, Pushable`).

      Already decided: the surface in design parts 1–3 and the grammar in scripts/ldh.lark, under the rulings in project/2026-11-07-rulings-design-review.md. A grammar edit the corpus needs is allowed and logged; a surface decision overturned (a row of 01 ▸ Surface decisions or a rule of 02 ▸ Lexical rules) is counted, and more than 3 fails the spike.

      Out of scope: the type-and-effect pass (next leaf; the transcriber does not grade its own typing). Report R14's OAM and VRAM budget for the shmup under the 8x16 rule on paper.
    criteria:
      - "all twelve transcriptions parse under ldh.lark and the strict build passes (zero conflicts)"
      - "every construct the transcriptions needed has a production; the transcription log is in the finding doc"
      - "surface decisions overturned <= 3, each named"
      - "every acceptance behavior of games 1-9 is a test block, except T6 and A6, listed as deferred"
      - "no construct required asm outside the raster probe"
      - "R14: the shmup's OAM and VRAM budgets under the 8x16 rule are reported"

  - title: "S4(2): an independent type-and-effect pass over the transcriptions"
    ref: s4c
    blockedBy: [s4t]
    desc: |
      Why: no tool checks LoadHigh's types and effects yet, and that is where the design's defects have lived (check C2, C3, m2). A second agent, on a different model from the transcriber, applies design parts 3 and 4 by hand, Wizard-of-Oz, so R23 and R13 get evidence before a checker exists.

      What: a per-file log of violations, each with the rule (part:section), and of every place a rule had to be invented or changed to type a game. The pre-registered checklist (part 10 ▸ S4): every callable's keyword against its body; every proc call's position; every `inout` and actor argument against exclusivity, including protocol iteration; every single-kind read against its guard; every reference held across a wait; every arithmetic statement's result type and needed `as`; every `while` in a `fn`/`proc` bounded; every protocol conformance complete; every `menu targets` shape. Also list each event (`emit`) use, for R13.

      Already decided: parts 3 and 4 as written are the rules; the checker does not repair transcriptions, it logs. Dispatch on a different model from S4(1)'s transcriber.
    criteria:
      - "the checklist was applied to every transcription, with a violation log by rule"
      - "type-or-effect rules changed or added <= 3 across the corpus, each named"
      - "zero kernel signatures fail to type, and none needed a D-EXCLUSIVITY workaround that costs a copy (R23)"
      - "the corpus's event (emit) uses are listed for R13"

  - title: "S1: Céu-style lowering on hardware, and the frozen pattern table"
    ref: s1
    blockedBy: [s3ab]
    desc: |
      Why: R1, the compilation model itself (static trails and frames, `jp hl` resume with DE as the frame base) must fit DMG WRAM and cycles. Its pattern table is what S0 and S7 lower from, so it is frozen here.

      What: first `spikes/patterns.md` (one asm pattern per LIR op and operand class with its cycle count, and the AoS slot layout), committed before any lowering, its hash recorded in the finding. Then LIR and RGBDS output written only from that table for Pong, the platformer's level scene (hero with 3 handlers, 2 walkers, 3 scene trails: 11 trails), and a synthetic 64-trail scene in the shmup's mix (24 pool slots with an `every frame` and an `on hit` trail each, the ship's 4 trails of which two are `wait until`, the rest scene trails on `wait N`). Built with gbcli on S3's handlers, run 600 ticks with keys, measured with gbcli `measure`. Part 6 ▸ Trails is the design.

      FAIL changes (part 10): trail record layout, a per-owner trigger bitmask, a cap on branches per actor, or `par` limited to scenes. Ben's call.

      Seams: spikes/s1/, spikes/patterns.md. S2 runs alongside; agree the trace's field names with it through the main thread, not by editing its files. Risk: the pattern table freezes only once (the integrator commits it); a pattern changed afterwards invalidates S0 and S7's numbers.
    criteria:
      - "spikes/patterns.md exists and its hash is recorded before any lowering"
      - "Pong and the platformer scene run correctly per their tests on gbcli"
      - "scheduler overhead <= 400 M-cycles per tick at 11 trails and <= 1,500 at 64"
      - "a Pong actor slot <= 48 bytes; the platformer scene <= 1,024 bytes of WRAM in the scene union"
      - "every RGBDS error class met maps to a source line (R16)"

  - title: "S2: the bit-exact oracle prototype and the numeric torture test"
    ref: s2
    desc: |
      Why: R2 (interpreter and ROM agree bit for bit at tick boundaries), R13 (event order), R15 (px and fx suffice). The oracle is what every later correctness claim rests on, and S0 compares its traces.

      What: a minimal `ldh-interp` prototype over a typed AST (hand-built is fine) under spikes/s2/, for Pong and the platformer's level scene, plus a numeric torture test of every row of part 4 §6's two tables, including `u8 - u8 -> i16` (`hp - d` with hp 5, d 7 is -2; `max(0, ...) as u8` is 0), `u8 * u8 -> u16` (56 * 255), negative fx products, `as` on a negative fraction, inexact literals, mixed px/fx, `/` and `%` on negatives, the `sin`/`aim` tables, `rand` streams, part 4 §3's DAS-shaped handler order, and the event-order case (an `emit` enters a second handler that waits, which resumes in its own declaration slot on a later tick). Both sides traced at 3,600 ticks with three key scripts; the ROM side is S1's lowering of the same programs, or SM83 routines written for the numeric cases. Every spec constant checked for representability (R15).

      Already decided: the interpreter copies whatever the SM83 routine does, not the reverse (part 10 ▸ S2). The compared state excludes the ROM's `lag`, `tear` and `lcd_off` (part 4 §11).

      Seams: spikes/s2/; it reads S1's ROMs, and S1 is not blocked on it, so the 3,600-tick comparison of the two programs waits for S1's builds while the numeric cases need not. FAIL changes (part 10): part 4 §6's definitions, the phase-3 order, or the compared-state definition. Ben's call.
    criteria:
      - "zero divergences on the compared state over 3,600 ticks of Pong and the platformer scene, three key scripts each"
      - "every numeric case of part 4 §6 identical on both sides"
      - "the DAS-order and event-order cases identical (R13)"
      - "every spec constant is representable and aim vectors are within 1/256 (R15)"
      - "the trace format and tick-boundary protocol are written down for S0"

  - title: "S0: end to end, once, small, with a calibrated comparison"
    ref: s0
    blockedBy: [s1, s2, s3ab]
    desc: |
      Why: R20 (oracle localization) and R16, and the evidence that lets implementation start on the pipeline rather than on a piece. Needs S1's frozen pattern table, S2's interpreter and trace conventions, and S3's VBlank and STAT handlers (its program has a `text`, so it needs the queue).

      What (part 10 ▸ S0): one 20-line program (a paddle, a ball with `on hit`, a scene with `wait until` and a `text`) hand-lowered from the frozen pattern table, built by `gbcli build` over the protocol, run 600 ticks with three key scripts (`run --until "u32[wTicks] == N"`, then reads at every tick boundary), traced by S2's interpreter prototype, and compared by a comparison script under spikes/s0/. Then calibrate against two known answers: (i) one constant changed on the ROM side only; (ii) two handlers swapped in the ROM's trail table only.

      Already decided: the protocol-version check on `doctor` is a filed gbcli ask (`sUOJQb`) and not a criterion here. FAIL changes (part 10): the trace format or tick-boundary protocol, the compared-state definition or the `at` field, or R21's gbcli asks.
    criteria:
      - "zero divergences on the unmodified pair over 3 x 600 ticks"
      - "each seeded divergence is reported at its first tick with the field, both values and the statement each side was executing (the ROM's via the .sym)"
      - "gbcli doctor returns its checks and power_cycle behaves as the design assumes (R21)"
      - "every RGBDS error class met while writing the asm maps to a source line (R16)"

  - title: "S7: kernel performance, whole tick"
    ref: s7
    blockedBy: [s1, s3ab]
    desc: |
      Why: R7, kernels written in LoadHigh must compile to code fast enough that the whole tick fits a frame with margin; otherwise their hot procs become `asm` with `model`s.

      What (part 10 ▸ S7): hand-lower from S1's frozen pattern table `std.platformer.step` and `std.grid.push` (part 5 ▸ grid's protocol form, lowered twice: `Pushable.cell` at a shared offset and through a per-kind offset table, so the fallback's cost is a figure; ruled). Run the platformer's level scene (hero, 2 walkers, 8 coin tiles, the door), Sokoban's level 3, and the paper scroller scene (hero, 6 walkers, a lift, streaming) on gbcli for 600 ticks each, counting the whole tick: scheduler walk, kernel calls, collision pairs, shadow OAM build, queue append and the VBlank handler. The frame is 17,556 M-cycles.

      FAIL changes (part 10): hot procs become asm with models, or pool capacities in the examples shrink. Ben's call.
    criteria:
      - "worst tick <= 60% of the frame on the platformer scene and Sokoban level 3, with no lag frames"
      - "the paper scroller's worst tick is reported against 85%, as a design input, not a gate"
      - "the shared-offset and per-kind-table lowerings of grid.push are both measured"
      - "collision-pair cost at 24-bit px is reported per pair"

  - title: "S5: static budgets reconciled with measured ROMs"
    ref: s5
    blockedBy: [s1, s7]
    desc: |
      Why: R5, `ldh budget`'s credibility. The static WRAM, ROM, OAM and cycle figures computed from declarations (design part 6 ▸ Budgets) must match what gbcli measures.

      What (part 10 ▸ S5): the static model (a spreadsheet or script under spikes/s5/ is fine) run against S1's and S7's measured ROMs, every delta explained.

      FAIL changes (part 10): the per-op cost table, or dropping the static cycle estimate from edition 1 (measure only). Ben's call.
    criteria:
      - "WRAM and ROM within 5%, OAM exact, on two games"
      - "cycle estimate within 25% per block, each delta explained"

  - title: "S11: asset counts across the gbcli seam"
    ref: s11
    desc: |
      Why: R11 (gbcli's tile counts and dedup agree with what `ldh` assumes for metasprite emission) and R12 (the handoff shape with gbcli). Independent of the other spikes; can run alongside S3 and S4.

      What (part 10 ▸ S11): PNG through rgbgfx (gbcli `build`) to tiles, on the std font, a sheet with flips and a 212-tile map; an `ldh`-side prototype under spikes/s11/ reads `build`'s output files (gbcli's `assets` op, `7gGMeZ`, is not there yet). Part 9 is the design.

      FAIL changes (part 10): the dedup rules `ldh` assumes (flip dedup on DMG sprites), or the handoff shape with gbcli. Ben's call.
    criteria:
      - "gbcli's tile counts equal ldh's on all three inputs"
      - "the dedup map yields a correct metasprite table for the flipped sheet, verified by a screenshot"
      - "the 257th tile produces gbcli's diagnostic naming the tile"
      - "the op shape LoadHigh needs is compared with gbcli's 7gGMeZ description, and any gap reported (R12)"

  - title: "S6(1): write and freeze the primer and the diagnostic messages"
    ref: s6p
    blockedBy: [s4c]
    desc: |
      Why: R6 and R9 (fresh agents learn LoadHigh from a short primer and fix diagnosed errors in one turn). The primer must describe the surface S4 leaves standing, so it waits for S4's type-and-effect pass.

      What: a primer of at most 1,500 tokens (counted with scripts/tokcount.py) and the catalog's messages in part 8's format, under spikes/s6/, then frozen: the integrator commits them and records the hash. Ten programs, each with one injected catalog error, for the fix half.

      Out of scope: the two unseen game specs, which the main thread writes after the primer is frozen (ruled, rulings ▸ Second round), and the runs.
    criteria:
      - "the primer is <= 1,500 tokens by scripts/tokcount.py and frozen with its hash recorded"
      - "the catalog messages and the ten injected-error programs exist"

  - title: "S6(2): write the two unseen game specs (main thread)"
    ref: s6s
    blockedBy: [s6p]
    desc: |
      Why: S6 needs two edition-1-shaped specs no agent has seen: a breakout and a Frogger-like. By ruling, the main thread writes them after the primer is frozen, so the primer cannot be fitted to them.

      What: two specs in the shape of project/bakeoff/specs.md, under spikes/s6/, not shown to any agent before the S6 runs. Main thread only; not delegated.
    criteria:
      - "two specs exist, written after the primer's freeze commit"

  - title: "S6(3): learnability and one-turn fixes"
    ref: s6
    blockedBy: [s6s]
    desc: |
      Why: R6, R9, R24, the agent-first premise.

      What (part 10 ▸ S6): two fresh agents on different models (one smaller) each write both unseen specs from the primer only; INVENTED and CANNOT counted. Then each gets the ten injected-error programs; turns to fix counted. Diagnostics are rendered Wizard-of-Oz by an agent on a third model (ruled), which applies the catalog, returns messages in its format and applies `fixable` edits where `ldh fix` is called for; the finding says so in its first line.

      FAIL changes (part 10): the primer, the messages, specific surface forms the inventions point at; a persistent keyword problem collapses `proc` into `task` with a warning (R9). Ben's call.
    criteria:
      - "INVENTED <= 3 per game and CANNOT = 0"
      - ">= 8 of 10 single errors fixed in one turn, per agent"
      - "fn/proc/task keyword errors <= 1 per game after the first check (R9)"
      - "else-on-a-new-line and and/or spellings counted separately and fixed by ldh fix in every case (R24)"

  - title: "The spike results table for the conviction review"
    ref: results
    blockedBy: [s0, s1, s2, s3ab, s3cd, s3e, s4t, s4c, s5, s6, s7, s11]
    desc: |
      Why: the conviction review (`nhozmW`) reads one table, per design part 10 ▸ What the conviction review reads, and `fiFK44`'s criterion "every spike reports against its pre-registered criteria" needs a leaf that checks it.

      What: a dated doc in project/ with a row for each of R1–R24: the spike's measured figures, the command that reproduces them, PASS or FAIL, and the design change if any. R8 and R22 are accepted in writing; R10 is backlog. A FAIL with an adopted fallback is acceptable evidence; a risk with no result is not.
    criteria:
      - "every risk R1-R24 has a row with figures, command and PASS/FAIL, or a written acceptance"
      - "every spike's finding doc states PASS or FAIL per pre-registered criterion"
```
