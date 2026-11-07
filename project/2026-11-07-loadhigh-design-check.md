# Check: LoadHigh design, Revision 1 (2026-11-07)

An independent check of Revision 1 before the spikes are detailed from it. The design checked is the index [2026-11-07-loadhigh-design.md](2026-11-07-loadhigh-design.md) and [design/01…11](design/) at commit **`593a8dc`**. Commit `54ba437` landed during the check. It adds `interegular` to the grammar checker and touches only 02:42, 11, index:93, rulings:56 and `scripts/`, so every citation below holds at both commits. Checker: Opus, `--as opus-check`, on job leaf `U33DLI`.

**Read:** the [review](2026-11-07-loadhigh-design-review.md), the [rulings](2026-11-07-rulings-design-review.md) (both rounds), the [decision](2026-11-07-decision-loadhigh.md), the whole design set, [backlog.md](backlog.md), [bakeoff/specs.md](bakeoff/specs.md) games 1–5, and in gbcli the README, `crates/protocol/src/{request,toolchain,keys,raster}.rs` and `crates/sameboy/src/support.rs`. **Not read:** the designer's job notes. **Not redone:** the parse check (the brief says it is machine-checked, 9 of 9 blocks).

**Markers.** **[V]** verified: I opened the source and it says what I state (file:line, a Pan Docs page, or a gbcli source file). **[I]** inferred: my arithmetic or reasoning, shown. **SUSPECTED:** plausible, not confirmed; the entry says what would confirm it. Line numbers are `part:line` for `project/design/0N-*.md`.

**Sources of hardware fact**, all fetched 2026-11-07 from gbdev.io/pandocs through a fetch tool that summarizes the page and quotes it. The quotes below are what it returned:
- *Rendering:* 456 dots per line, 70,224 per frame; mode 2 is 80 dots, mode 3 is 172–289, mode 0 is 87–204, mode 1 is 4,560; the CPU can access VRAM in modes 2, 0 and 1; during mode 3 VRAM is inaccessible and writes are "ignored".
- *LCDC:* bit 3 is the BG map, bit 6 the window map, bit 4 the BG-and-window tile mode (objects always use `$8000`); stopping the LCD "may be performed during VBlank ONLY"; "the screen will stay blank during the first frame"; bit 1 "can be toggled mid-frame"; changing bit 5 mid-frame "triggers several more complex behaviours".
- *Interrupts:* dispatch takes 5 M-cycles and clears IME; `ei` is delayed one instruction; VBlank has the highest priority.
- *Interrupt Sources:* VBlank "occurs at the beginning of the VBlank period (LY=144)"; STAT sources are "logically ORed" and trigger on "a rising edge".
- *Window:* the row counter advances only on lines where the window is drawn and resumes the same row after being hidden; "Mid-frame writes are better done during HBlank"; to hide the window mid-frame, set WX high "instead of clearing the enable bit in LCDC".
- *Scrolling:* the low 3 bits of SCX "are only read at the beginning of the scanline"; the rest are re-read per tile fetch.
- *Timer:* TAC clock select 00 is 4,096 Hz (every 256 M-cycles); on overflow TIMA reloads from TMA and requests an interrupt.
- *OAM DMA:* 160 M-cycles; on DMG "the CPU can access only HRAM"; source `$XX00`.
- *Tile Data:* `$8000–$97FF` holds 384 tiles, 768 on CGB; each addressing mode reaches 256; objects always use `$8000`.
- *Tile Maps:* two 32×32 maps at `$9800` and `$9C00`; "Any of these maps can be used to display the Background or the Window".
- *Memory Map:* WRAM `$C000–$DFFF` (2 × 4 KiB); HRAM `$FF80–$FFFE` (127 bytes by range).
- *MBC5:* "up to 64 Mbits (8 MiB)", banks to `$1FF`, bit 8 of the bank number at `$3000–$3FFF`.

## In brief

**0 blockers, 10 majors, 10 minors, 11 nits.** Verdict: **not ready as written; ready after the named fixes.** No finding reopens the model: waits, Céu lowering, the three callables, `inout`, kernels in LoadHigh and the gbcli seam all stand. Most of what Revision 1 claims to have adopted is really in the text, and its hardware arithmetic is right where I redid it. The problems are at the seams between the new mechanisms. A frame's background, objects and registers are published separately (C1). Pong, the program S0–S2 are built on, breaks the type rules (C2). The edition-1 grid kernel needs parameter types the language lacks (C3). The line-8 HUD split writes too late through the handler as designed (C4). The oracle compares counters the interpreter can't compute (C5). The `cut` timeline isn't defined to the tick (C6). B is in the wrong unit (C7). `double` goes stale after one flip (C8). And several spike criteria can pass without settling their risk, or fail by construction (C9, C10). Three need Ben: C3, C4 and m9.

## 1. Findings, most severe first

Severity: **blocker**: the design can't be built or can't keep a stated promise as written. **major**: it will mislead a spike or cost rework if not fixed before the spikes are detailed. **minor**: fix in passing. **nit**: cosmetic.

### C1 — major — A VBlank shows a frame assembled from state published with no protocol

**Claim.** Commit groups with a committed boundary and the OAM DMA gate make the picture atomic (index:62; R17 at 10:29).

**Evidence.**
- [V] The boundary is published "when a tick's logic ends" (05:20; 04:93). Phase 3 is named "Logic" (04:22). But writes also happen in phase 4, where `on hit` handlers are entered (04:30), and in phase 5, where `finally` bodies run (04:31). Phase 6 runs the OAM build (05:18). Either phase 4–6 writes fall into the next tick's group, or "logic" means the whole tick. The text doesn't say which.
- [V] `hOamReady` is set at the end of phase 6 (05:18). The VBlank handler tests it and the boundary independently (06:78 steps 1–2). [I] A VBlank between the two publications shows tick T+1's background with tick T's objects. That mixed frame happens in exactly the lag case the gate exists for.
- [I] `wCommitEnd` is a 16-bit pointer the ISR reads. The SM83 writes a pointer to memory as two 8-bit stores. A VBlank between them reads a torn boundary and can drain past the tail. No `di` and no one-byte form is specified.
- [V] Step 4 samples input "into the tick's buffer" on every VBlank, lag frames included (06:78). SUSPECTED: unless that buffer is double-buffered (unstated), a lag frame overwrites the sample mid-tick. That breaks "every handler and script sees the same `pressed` sample" (04:18). Confirm by specifying the buffer.
- [V] Register state has no commit path. The handler's "fixed order" (06:78) never restores LCDC for the top HUD at frame start (window on, OBJ off). It never resets LYC or the STAT schedule pointer. It never applies SCX/SCY or BGP/OBP from shadows. Fades "step BGP/OBP0/OBP1" from logic (04:99; 05:50), so a write mid-frame changes the colors partway down the screen for one frame. Pan Docs ▸ Window: "Writes to WX, WY, and LCDC are least glitchy during VBlank."
- [V] S3(b) redraws background only (10:50), so it passes with all of these open.

**Fix.** Publish one byte after phase 6 that gates DMA, the drain boundary and the register shadows together. Write the boundary with IME off. Latch input at tick start. Add the per-frame register restore to 06's fixed order. Add sprites and a scroll and palette change to S3(b).

### C2 — major — Pong, the flagship and the S0–S2 program, fails three type rules and never spawns the CPU paddle

**Claim.** "That is game 1 as specified" (01:116); F18 and F16 adopted (index:79, :77).

**Evidence.**
- [V] `Paddle` has no `pool` (the block at 01:27–113 declares none). So it is a single kind with "exactly one slot" (03:37; 02:31). Play spawns two (01:77–78). The second is a statement-form spawn, which "may silently fail" (01:131). So the CPU paddle never exists. With nothing to return the ball, no point can reach 4 rally hits, so P5 can't be met. 06:45 still counts "2 paddles".
- [V] The CPU paddle reads `Ball.pos.y` (01:43). The single-kind rule requires "either a dominating `spawn K` in the same owner or a guard on `K.alive`" (03:37). Paddle is not the owner that spawns Ball, and it has no guard. 01:116 says the read is fine.
- [V] `b.vy = if rand(0, 1) == 0 { -1 } else { 1 }` (01:86) calls `rand`, "a proc-level effect" (03:58), inside an expression. Procs are called "as a statement" (03:52). See m2.
- [V] The size claim holds: 87 lines and 733 tokens, rerun with `python3 -I scripts/tokcount.py` on the extracted block.

**Fix.** Declare `pool paddles: Paddle[2]`. Guard the read with `Ball.alive`, or have the scene hand the paddles the ball's y. Settle m2. Then hand-check Pong against parts 3 and 4 and record that it passes.

### C3 — major — Kernels that act on the author's actors need parameter types part 3 doesn't have

**Claim.** "Every kernel signature rewritten" (index:63).

**Evidence.**
- [V] Edition 1's grid kernel has `push(&self.cell, dir, pushable: [Kind], solid: [tiles]) -> bool`, `at(Kind, cell)` and `slide(self, dir, frames)` (05:81). Part 3 has no type whose values are kinds and no "any actor" type (03:24–39). Actors are passed "by reference" (03:59), but a parameter's declared type must name a kind, and `std.grid` can't name the author's `Crate`. Generics and interfaces are absent by design (01:265–266).
- [V] The paper kernels and services do the same. `interact_target(self) -> Kind?` and `talk(npc)` (05:85). `flicker(pools)` and `offscreen(self)` (05:86). `menu targets arr` over "an array of records with a `name: text` field and an `hp` field, or a pool" (04:110). And the shadow OAM build, which 05:9 assigns to LoadHigh `std`, must walk every actor of every kind.
- [V] One paragraph gives `menu` two result types: it "returns the chosen *index* (an `arr.Index`, or a `Kind?` for a pool)", and "The result type is the built-in union `Choice { Pick(index: u8), Back }`" (04:110).
- SUSPECTED: Sokoban's crates may be actors or tiles. `pushable: [Kind]` makes them actors (sprites). Yet 04:98 cites "Sokoban's cells" as a map that logic writes, and 05:96 gives Sokoban a `ram` map. Writing `push`'s body would confirm which.
- [I] S7 hand-lowers `std.grid.push` (10:61), so it would measure a signature that doesn't type-check.

**Fix.** This is a type-system decision for Ben. Either add a built-in actor parameter type (any kind, built-in fields only) plus compile-time kind-list parameters. Or rewrite `grid` over author-owned records and arrays, as `platformer` already is. Either way, make the OAM build and `menu targets` compiler built-ins.

### C4 — major — The line-8 HUD split writes LCDC too late through the handler as designed

**Claim.** The split "preempts [the audio tick] and lands on time" (06:78). Edition 1's HUD is "the window plus a line-8 LYC split" (rulings:55).

**Evidence.**
- [V Pan Docs ▸ Rendering, Interrupts] Line 8's mode 2 lasts 80 dots, which is 20 M-cycles. The LCDC write must land before mode 3 starts, or the window ends mid-line. Dispatch alone costs 5 M-cycles.
- [V] The STAT handler is "one handler, table-driven" (06:80). Its vector's fast path writes `rSCX` (06:80), the wrong register for a HUD entry, so the LCDC value has to come from the table.
- [I] On 06:80's own instruction costs, the write lands this long after the interrupt request: dispatch 5 + `push af` 4 + `jp` 4 + `push hl` 4 + load pointer 6 + `ld a,[hl+]` 2 + `ldh [rLCDC],a` 3 = 28 M-cycles. Add 0–5 for the instruction in flight, for 28–33 against a 20 M-cycle window.
- [I] 06:78's on-time argument checks only the VBlank handler's IME-off span (≈ 1,100 against "1,140 + 7 × 114 ≈ 1,940"). But 1,140 + 7 × 114 is the start of line 7. Line 8 starts at 2,052. The arithmetic and the text name different lines.
- [V Pan Docs ▸ Window, LCDC] "Mid-frame writes are better done during HBlank". To hide the window mid-frame, set WX high "instead of clearing the enable bit in LCDC". Changing LCDC bit 5 mid-frame "triggers several more complex behaviours".
- [V] S3(d)'s FAIL branches move audio to the timer or move `ei` (10:52). Neither addresses handler latency at the split line, so a FAIL would change the wrong thing.

**Fix.** Fire at LYC = 8N − 1 and land the write in that line's HBlank, hiding the window with WX. Use a busy-wait on STAT, or a chained mode-0 interrupt; chaining by rewriting STAT meets the DMG STAT-write quirk [V Pan Docs ▸ STAT]. Add "split-handler latency" as an S3(d) FAIL branch. Confirm with Ben, because the ruling names line 8.

### C5 — major — The oracle compares counters the interpreter can't compute

**Evidence.**
- [V] The compared state includes "the counters `lag`, `tear` and `lcd_off`" (04:118), "compared as counts" (06:114). But 04:99 calls `lcd_off` frames ones "which the oracle ignores and gbcli measures".
- [V] The interpreter has no timing model. It is "scheduler, memory model, debug checks, framebuffer, test runner" (07:13), and lag frames are not ticks (04:7). It can't know how many frames the ROM lagged, or how long a cut kept the LCD off.
- [I] `tear` depends on lag. The ROM counts `wTear` when the drain stops early (05:20). A lag frame gives the drain an extra VBlank, so an opted-in backlog tears fewer times on the ROM than group sizes predict.
- [V] `expect lag == 0` and `expect tear == 0` "run on both targets" (07:89–90). On the interpreter, `lag == 0` holds by construction.
- [I] S0 and S2 require zero divergences (10:42; 10:46). One ROM lag frame, say on a scene's heavy first tick, then becomes either a false divergence or a silent exclusion.

**Fix.** Compare only what both sides define: a tear outside `allow tear`, as a yes or no per group. Report the ROM's `lag` and `lcd_off` as measurements, not as oracle fields. Mark `expect lag` ROM-only.

### C6 — major — The `cut` timeline isn't defined to the tick, and its `goto` form has no fade-in

**Claim.** F7 adopted (index:68). A cut costs "2N ticks" and "0 ticks for a bare `cut { }`" (04:99). S3(e) passes at "exactly 32 ticks … the bare cut is 0 ticks; `lcd_off` frames ≤ 2 per cut; … within 7% tempo" (10:53).

**Evidence.**
- [V] After the fade-out, the body "runs at the start of the *next* tick's phase 3", and after the fade-in the script "continues in the tick after" (04:99). [I] Read literally, a bare cut spans the statement's tick, the body's tick and a continuation tick. That is 1–2 ticks, not 0. `cut fade 16` comes to 2N + 1 or 2N + 2, not 2N. "0" holds only if the body shares the statement's tick, which the text rules out.
- [V] `ticks` doesn't advance while the LCD is off (04:9), and the body runs with the LCD off. On the ROM, the VBlank that turns the LCD off returns at step 3, before input sampling and the tick-ready flag (06:78). So on the ROM the body's "tick" isn't a tick, while in the interpreter it is "the next tick's phase 3". The same question applies to every scene's first tick, which runs "inside its implicit cut" (04:100; 04:130). The trace has one record per tick (06:114): does the body get one?
- [I] Audio tempo. TAC at 4,096 Hz with TMA = 192 gives 4,096 ÷ 64 = 64 Hz [V Pan Docs ▸ Timer]. The DMG frame rate is 4,194,304 ÷ 70,224 = 59.73 Hz, and 64 ÷ 59.73 = 1.0715, so the music runs 7.15% fast. 04:99 says "≤ 7%", and S3(e)'s "within 7%" fails by construction on a precise measurement. TMA = 188 gives 4,096 ÷ 68 = 60.24 Hz, 0.85% fast.
- [V] 04:99 estimates the off period as "2–4 frames for a 360-tile redraw". R19 (10:31) and S3(e) pass at "≤ 2". S3(e) also doesn't say whether its 360 tiles are map entries (≈ 0.1 frame of copying) or tile data (≈ 1.6 frames) [I: 04:99's own figures].
- [V] `cut fade N { goto X }` is "how an author gets a fade" (04:100), the top-down's room change (05:85) and A5's "32 frames ± 2" (specs:153, :165). But `goto` aborts the old scene's trails in phase 5 of the tick that issues it (04:31), which is the body's tick. So the cut's fade-in never runs. The new scene starts with a bare implicit cut, and the fade-out left BGP and OBP at white (04:99).

**Fix.** Write a tick table for N = 0 and N = 16: the statement, each fade step, the body, the continuation, which ticks advance `ticks`, and which get trace records. Do the same for a scene's first tick. Set TMA = 188. Give one LCD-off figure. Add the rule "a `goto` in a cut body hands the fade-in to the new scene and replaces its implicit cut".

### C7 — major — B is counted in bytes, but the drain costs time per entry, and the writes an overrun drops are invisible

**Evidence.**
- [V] Queue entries are `(address: u16, length: u8, bytes…)`. The drain stops "only when the next entry would not fit the frame's remaining budget B" (05:20). B is in bytes, derived from "~5.5 M-cycles per byte for the best stack-popping copy" (04:93). D-WRITES-EXCEED-BUDGET sums bytes (04:97). S3(a) measures "bytes committed … with the pattern table's copy" and names no entry shape (10:49).
- [I] Time left for the drain: VBlank's 1,140 M-cycles + line 0's mode 2 (20) − the DMA call (≈ 175) − entry and register saves (≈ 40) ≈ 945. A full B costs 150 × 5.5 = 825. So if B is spent in two-byte entries, any per-entry overhead above (945 − 825) ÷ 75 ≈ 1.6 M-cycles overruns. A real entry costs several times that: load the address and the length, compare against the boundary and the budget, loop.
- [V Pan Docs ▸ Rendering] VRAM writes in mode 3 are ignored. The tail of an overrun is lost for good. The ROM's byte counter records no tear, and the interpreter predicts none, so the oracle passes (see C5).
- [I] Edition 1 itself is safe: ≤ 24 bytes in about a dozen entries is roughly 400 M-cycles. The danger is in the language-wide constant ("B is one measured constant", rulings:54) and in every game after edition 1.
- [I] S3(a)'s threshold is "B ≥ 96 … (edition 1's worst tick ≤ 24 plus a column ≤ 32, with 2× margin)" (10:49). 2 × (24 + 32) = 112, not 96.

**Fix.** Budget the drain in M-cycles as `e × entries + b × bytes`. Measure `e` and `b` in S3(a) with edition 1's shapes (two-byte map rows and short text). Use the same formula in the checker, the interpreter and the drain's stop test. Change 96 to 112, or restate the margin.

### C8 — major — The `double` back buffer goes stale after its first flip

**Claim.** `map … double` is one of "the two atomic paths" (index:62).

**Evidence.**
- [V] Writes to a `double` map go to the hidden map, and the group that completes a redraw ends with a flip (04:96; 05:20). Nothing in parts 4–6 brings the newly hidden map up to date after a flip (searched for a resync, catch-up or copy rule; none). The review asked for "the region and its sync cost declared" (review:51).
- [I] After flip k, the hidden map holds the picture from before redraw k. Redraw k + 1 writes only its own changes there. So flip k + 1 shows a picture missing redraw k's changes. The blocks game flips on every lock and every clear (05:88).
- [V] S3(b)(3) does one redraw and one flip (10:50), which can't expose this.
- [V] A `double` group over B drains over two VBlanks by design ("over two frames and flip at once", 05:88). But the drain counts `wTear` whenever it stops early (05:20), so an invisible write to the hidden map counts as a tear, which feeds C5.
- [V] What the hidden map holds at scene start is unstated. The implicit cut draws "the new scene's map" (04:100).

**Fix.** After each flip, replay the last redraw into the newly hidden map, charged to B, or copy the changed cells from the `ram` shadow and make `double` imply `ram`. Draw both maps at scene start. Count `wTear` only for entries to the visible map. Make S3(b)(3) two redraws in a row.

### C9 — major — S4 checks parsing only, so "expressible on paper" is never tested against the types

**Evidence.**
- [V] S4's PASS covers parsing, productions, "surface decisions overturned ≤ 3", acceptance behaviors written as `test` blocks, and "no kernel signature needed a D-EXCLUSIVITY workaround" (10:55). No type or effect checker exists before implementation; S6 calls `ldh check` "most of a front end" (10:59).
- [V] The index rests the six paper games on S4: "so a flaw in the core is caught before anything is built on it" (index:37).
- [I] The design's own hand-written examples already break the type rules without anyone noticing (C2, C3, m2). A transcriber's self-assessment is weak evidence of the same thing across nine games.
- [V] R13's evidence is "no event-order bug in the transcriptions' tests" (10:25). S4 doesn't run those tests, so R13 passes vacuously.

**Fix.** Add a pre-registered type-and-effect pass to S4: a second agent applies parts 3 and 4 by hand (Wizard-of-Oz, as in S6), with a threshold on rule changes. Move R13 to a spike that executes code.

### C10 — major — Several other spike criteria pass or fail without settling their risk

- [V] **S0 omits the statement.** R20's evidence is a divergence "named by tick, field and statement" (10:32). S0's PASS asks only for the "tick with the field and both values" (10:42). And its seed, "one constant changed", is the easiest divergence to localize. *Fix:* require the statement on both sides. Also seed a lowering-class divergence, such as two handlers swapped in the ROM.
- [V] **S0's doctor check fails by construction.** S0 requires that "`gbcli doctor` … work as the design assumes", and the design assumes doctor reports a protocol version (07:97). gbcli's `DoctorMade` carries only `checks` (gbcli `crates/protocol/src/toolchain.rs:241–243`). *Fix:* file the gbcli ask now.
- [V] **S0's dependency on S3 is unstated.** Its program has a `text`, so it needs S3's VBlank handler and queue, but its stated dependency names only S1 and S2 (10:40). *Fix:* name S3.
- [V] **S3(b)(2) fails by construction.** It passes only if no frame is "a third image" (10:50), yet a cut shows white frames by design (04:95; Pan Docs ▸ LCDC: "the screen will stay blank during the first frame"). *Fix:* exempt the LCD-off frames and the first frame after re-enable, and assert that they are blank.
- [V] **S3(c) relies on a gbcli capability that doesn't exist.** It passes if "every write lands in mode 0 or the following mode 2 (gbcli's trace)" (10:51). gbcli's SameBoy core can't time PPU modes: `PpuModeEvents` is unsupported because "SameBoy has no PPU mode callback, and STAT's mode bits lag" (gbcli `crates/sameboy/src/support.rs:73–76`). `run --raster` reports only `ticks_into_line`, at 912 per line (`raster.rs:14–16`). The profiler also misses interrupt dispatch (`ExecHookCoversInterrupts`, `support.rs:67`). *Fix:* restate the check as a position bound. With 10 objects and the window, mode 3 can run to dot 80 + 289 = 369, so the write must land at ≥ 738 ticks into its line or before 160 ticks into the next. Add the 5 dispatch M-cycles to the measured cost by hand.
- [V] **S8 can't run as written.** It times `check`, `test` and `build` "with the S2 interpreter and the S4 parser" on the RPG (10:63). But S2's interpreter runs a hand-built AST of two programs (10:46), S4's parser is the Python Lark script, and there is no checker and no compiler. *Fix:* defer S8 until the front end exists, or say what prototype throughput it measures.
- [V] **S1's 64-trail scene has no trigger mix.** The "synthetic scene of 64 trails" (10:44) names no mix, and 64 trails all waiting on timers is cheap. *Fix:* use the shmup's mix of `every frame`, `on hit` and `wait until` trails.
- [V] **The register and the spikes disagree in three places.**
  - R2's evidence is "Pong and the battle excerpt" (10:14), but S2 runs "the same two programs" as S1, which are Pong and the platformer (10:44; 10:46).
  - R7 holds the paper scroller to "≤ 60%" (10:19), but S7 says "≤ 85% … not a gate" (10:61).
  - S6 has "a human" render the diagnostics (10:59), but the ruling says "an agent on a third model" (rulings:55; 11:3). And S6's "fixed by `ldh fix` in every case" needs a Wizard-of-Oz `fix` as well.

  *Fix:* make each register row and its spike say the same thing.

### Minor findings

**m1 — The arithmetic table still has rows that overflow, and some are missing.**
- [V] "`u8`/`i8` with `fx`: `fx`; the integer converts exactly" (04:59). But `fx` holds ±127.996 (03:11), so `u8` values 128–255 don't convert.
- [V] "integer up to 16 bits with `px`: `px`; the integer converts exactly" (04:61). But `px` is signed 16.8 (03:12), so `u16` ≥ 32,768 doesn't. This is the review's F3.4 class, fixed only for `u16`+`fx` and `u32`.
- [V] Compound assignment "computes in the type of `x`" (03:20). That rule is in part 3 but not in 04 §6, which claims to be "the single definition of every arithmetic result type" that part 3 "restates nothing" of (04:49). Part 3 does restate three rules (03:18), consistently.
- [V] Rounding rows exist for `fx × fx` and `px × fx` only (04:70–71). There are none for `px × px`, `px ÷ px` or the vector forms (`pos + d * 16` at 03:29, and `pos += vel` in every kernel). S2 checks "every row" (10:46), so the missing rows go untested.
- *Fix:* make `u8` with `fx` and `u16` with `px` D-MIXED-WIDTH. Move compound assignment into §6. Add the missing rows.

**m2 — Procs are called inside expressions, which part 3 forbids.**
- [V] Procs are called "`p(x)` as a statement" (03:52), and D-FN-IMPURE's fix depends on "used only in statement position" (03:55).
- [V] Yet the design writes `let hit = platformer.step(…)` (05:70), gives `grid.push` a `-> bool` result (05:81), and puts `rand(0, 1) == 0` in an if-expression (01:86), with `rand` "a proc-level effect" (03:58).
- [I] If procs may appear inside expressions, the order of their effects must be defined, for example two `rand` calls in one expression. 04 §6 doesn't define it.
- *Fix:* make a proc call legal as a statement or as the whole right-hand side of a `let` or assignment, like `await`. Then either `rand` follows the same rule, or it is the one exception and expressions evaluate left to right.

**m3 — Two kinds of parameter aliasing fall outside the exclusivity rule.**
- [V] Read-only parameters are passed "without copying" (03:59), but exclusivity covers only `inout` arguments. `animate(self, body)` (05:72) passes `self` writable by reference and `self.body` read-only. If `animate` writes `self.body`, it sees its own write through `body`. A global that the callee writes behaves the same way.
- [V] Nothing restricts `inout` to `fn` and `proc`. A task call spans waits, so `await t(&w.hp)` holds an address into a killable actor across ticks, around D-REF-ACROSS-WAIT (03:35). 01:264 says the borrow "ends with the call".
- *Fix:* extend exclusivity to check read-only arguments against every place the callee writes. Allow `inout` on `fn` and `proc` only.

**m4 — Two orderings the oracle depends on are unstated.**
- [V] It is unstated whether `goto` ends the issuing trail at once. `let b = spawn Ball(…) else { goto Title }` (01:79) needs the `else` to diverge, as Rust's let-else does (02:24). And in Pong, the loop body after `goto Result` (01:93) either runs the next serve's writes in that tick or doesn't. Revision 1 removed "aborts at once" (04:31).
- [V] It is unstated when a spawn's success is decided. `let … else` needs the answer at the statement. But "kills apply first, then spawns" in phase 5 (04:31) suggests a slot freed this tick can be reused. A full pool with a kill pending gets different answers under the two readings.
- *Fix:* `goto` diverges. A spawn reserves its slot at the statement, and a slot freed this tick is reusable next tick.

**m5 — `loop` in a `fn` or `proc` is unbounded.**
- [V] The bound rule covers `while` only (04:39; 03:56). `loop` is a statement (01:198), and the grammar gives it no `max` (`scripts/ldh.lark:134–135`). A `loop { … break }` in a proc can hang the tick.
- *Fix:* forbid `loop` in `fn` and `proc`, or give it `max N`.

**m6 — The actor-reference rules miss a runtime kill and have no codes.**
- [V] A `Kind` local may live across a wait "only if no `kill` of that kind exists anywhere in the program" (03:35). But the runtime despawns map-spawned actors that fall behind the camera (05:30), with no `kill` statement involved.
- [V] The single-kind rule (03:37) has no diagnostic code in the catalog, so the grep test (08:12) can't see it.
- [V] `K.alive` isn't listed among the built-in fields (01:174; 02:13).
- *Fix:* count kinds spawned from a map legend as killable. Add codes for the single-kind rules, and list `alive`.

**m7 — The VBlank handler turns the LCD off at the very end of its window.**
- [V] Step 3, the LCD-off for a cut, comes after DMA and a drain of up to B (06:78). [I] On 06:78's own figure of 1,105 M-cycles, that is at about 1,050–1,100 of VBlank's 1,140.
- [V Pan Docs ▸ LCDC] Stopping the LCD "may be performed during VBlank ONLY".
- [V] Step 3 also returns before step 7, so the frame in which the LCD goes off skips its audio tick.
- *Fix:* test `wCutPending` first and skip the drain, since the body writes VRAM directly. Run the audio tick before returning.

**m8 — `allow tear` has no rule for a full queue.**
- [V] Inside `allow tear`, "a group over B is committed in order over several VBlanks while logic runs at full rate" (04:97). Queue capacity is a compile-time constant (05:20).
- [I] A sustained over-B rate grows the backlog by (group − B) bytes a tick until the queue fills. From then on, logic can't run at full rate, and the design doesn't say what happens instead.
- *Fix:* when the queue is full the tick stalls, counted as a lag frame. Or bound the opt-in so the backlog can't outgrow the queue.

**m9 — `seamless` reaches less than the ruling hoped, because of a conservative rule.**
- [I] A scene start redraws the background. A 20 × 18 screen is 360 map bytes, over B ≈ 150. So `goto X seamless` works only into a scene that shares the old map or draws into a `double` one (04:100).
- [V] D-DOUBLE-WITH-WINDOW (04:96) bars `double` from any scene with a HUD or message window. So Ben's motivating case, an invisible room change (rulings:53), is impossible in any game with a window.
- [V] The ban isn't physical. 04:96 says "the window map would need the same region", but Pan Docs ▸ Tile Maps says "Any of these maps can be used to display the Background or the Window", and a one-screen background uses only 18 of a map's 32 rows.
- *Fix:* tell Ben about the limit. Or allow the window in a `double` scene, using rows the background never shows.

**m10 — A `when c` guard's meaning isn't stated.**
- [V] Handlers may be "guarded by `when c`" (01:200), but 04:27 defines only the `when c` handler, which fires on the edge from false to true. Pong's `every frame when moving` (01:67) needs a level test.
- *Fix:* add one sentence saying a guard is a level test.

### Nits

| # | where | what | fix |
|---|---|---|---|
| n1 | 06:45 | "S1 measures at 12 and 64"; the register, S1 and the index say 11 (10:13, 10:44, index:72). The shmup's (8 + 12 + 4) × 2 + 4 = 52 [I], not "about 54" | 11; 52 |
| n2 | rulings:55 vs 02:13 | the ruling accepts "55 reserved words"; 02:13 lists 66 (counted) | reconcile |
| n3 | 04:114 vs 08 | D-LINK-TWICE "stay[s] in the catalog"; it isn't in part 8 (grep of every `[DWL]-` code in the design set against part 8) | add it |
| n4 | 08:57 vs 06:51 | the example slot "6 × 384" can't fit the 256-byte page every slot must stay in | a smaller slot |
| n5 | 09:68 | the [R] VRAM row is now [V] (Pan Docs ▸ Tile Data); "256 addressable at once per layer" should say the BG and window share one 256-tile mode (LCDC bit 4) and objects use `$8000` | reword, mark [V] |
| n6 | 05:81, :85, :87 | prose signatures use reserved words as names (`map`, `std.menu`); the parse check sees fenced blocks only | rename |
| n7 | 10:40 | "Order is the dependency order", but S0 is listed first and depends on S1 and S2 | reorder or reword |
| n8 | 05:16 vs 05:9 | the section "The hardware layer, by service" holds services 05:9 assigns to `std` (OAM build, streaming, spawn points, save procs) | retitle |
| n9 | 01:89, :82 | `b.pos.x < -8 \|\| b.pos.x > 160` scores one tick after "fully past" (x ≤ −8, x ≥ 160); serving at y 68 centers the ball at 72, not the field's 75.5 (specs:29, :40) | `<= -8`, `>= 160`, y 71 |
| n10 | 01:116 | "the `else { goto Title }` … is required by the type"; without it `b` is `Ball?` (02:22), which is legal and narrowable | "keeps `b` non-optional" |
| n11 | 07:89–90 | `screen` is "`--on rom` only", but "Every statement above runs on both targets" | list it as ROM-only |

## 2. What I checked and found sound

### Area 1: Revision 1, row by row

"Holds" means the cited text does what the row says. "Overclaims" names the finding.

| row | verdict | note |
|---|---|---|
| F1 | overclaims (C1, C8; C7) | commit groups, the OAM gate, `cut`, `ram`/`edits` storage in WRAM, `tear` in the trace, errors by default, `allow tear` and `seamless` are all in the text (04:93–100; 05:18–22; 06:61, :114). Missing: `double`'s resync, the joint publication of a frame, and a time-based budget |
| F2 | overclaims (C3; m3) | `inout`/`&`, exclusivity, read-only parameters and typed indexes are all there (03:31, :59); the platformer kernel type-checks; grid and the paper kernels don't |
| F3 | mostly holds (m1) | one table in 04 §6; part 3 agrees with it; both cited bugs are caught (`u8 − u8 → i16`, `u8 × u8 → u16`) and are in S2 (10:46) |
| F4 | holds | machine-checked; not re-done. The prose signatures (n6) and the reserved-word count (n2) are outside the check |
| F5 | holds (m5) | `while c max N` in `fn`/`proc`; tasks take a wait on every path or `max N` (04:39; 03:56; 08:30) |
| F6 | holds | phase 3 stated completely, the `emit` continuation, the `when` edge starting false, DAS in S2 (04:24–27; 10:46) |
| F7 | overclaims (C6) | the mechanism is there; the tick, frame and tempo accounting contradicts itself, and the `goto` form has no fade-in |
| F8 | overclaims (C4; C1) | the IME discipline, `ei` before audio, the per-line cost charged to the tick, D-BAND-NOT-TABLE, the bank protocol, the window counter and `asm` items having callers are all there (06:76–88, :110); the split timing and the per-frame register restore are not |
| F9 | holds | the interpreter runs the typed AST (06:3); only the hardware layer is asm plus a model (05:8); `ldh-tables` is the shared code (07:12); R20 exists; the LIR evaluator is backlogged (backlog:65) |
| F10 | holds (n4) | `DE` as frame base with `jp hl` is valid; AoS is decided with its reason; the pattern table is committed before S1/S7 (06:47, :51); 16-bit positions are backlogged (backlog:69) |
| F11 | overclaims (C9, C10; C7, C6) | S1 at 11 and 64, the frozen table, S3(b)–(e) with a proven detector, the new S4 criterion, S6 with its dependency and two games each, S7 counting the whole tick, S9/S10 backlogged and S0 added are all present; the gaps are listed |
| F12 | holds | R17–R24 are in the register (10:29–36) |
| F13 | holds | link is out; the protocol, stall rules, two-unit test form and S9 are in the backlog entry (backlog:39) |
| F14 | mostly holds (C3, m6) | the edition-1 cut, spawn points armed/live/spent (05:30) and edits that outlive a scene (06:64) are there; `menu targets` contradicts itself and needs genericity |
| F15 | holds | ROM→RAM record copy is a copy; D-ROM-WRITE only (03:27; 08:51) |
| F16 | overclaims (C2, m6) | the sharper rules are there (03:35–37); Pong breaks them twice; runtime despawn is a hole |
| F17 | holds | `&&`/`\|\|`/`!` and the if-expression, with fixable old forms (01:128; 02:32; 08:63–64) |
| F18 | overclaims (C2) | rewritten to the spec on paper, 87 lines and 733 tokens [V], but it doesn't type-check and spawns one paddle |
| F19 | holds | the portable statements need gbcli's `write` (poke), `read` and `power_cycle`, which exist (gbcli `request.rs:59, :52, :79`); game-code calls are reported as skipped |
| F20 | holds (n11) | deferred verbs are gone (07:57); warnings don't change exit codes (07:41); `rev` is per file (07:63); `parse_keys`/`KeyEvent` exist (gbcli `keys.rs:83, :160`); there is a `doctor` op and no `version` op (`request.rs:73`) |
| F21 | holds (n3, m6) | one prefix per severity, the catalog as the only source, the grep test; my grep finds one stray code |
| F22 | holds | the second window segment matches Pan Docs ▸ Window's row counter [V] |
| F23 | holds | A6 out; `both` backlogged (backlog:41) |
| F24 | holds | the count is withdrawn honestly |
| N1–N6 | hold | N1 8 MiB [V MBC5]; N2 one OAM order (04:92); N3 `target()` (04:131); N4 `u8` inference (03:71); N5 one `goto` order, though see m4; N6 memory sizes [V Memory Map] |

### Area 2: hardware claims and arithmetic

Verified against Pan Docs (pages above), or redone [I]:

| claim | where | result |
|---|---|---|
| VBlank = 10 × 456 dots = 4,560 dots = 1,140 M-cycles | 04:93, 06:78 | holds [V Rendering] |
| frame = 70,224 ÷ 4 = 17,556 M-cycles | 06:80, 10:19 | holds [V] |
| mode 0 ≥ 87 dots ≈ 22 M-cycles; mode 3 172–289; VRAM writes ignored in mode 3 | 05:44, 04:98 | holds [V] |
| OAM DMA 160 M-cycles, routine in HRAM | 05:18 | holds [V OAM DMA] |
| LCDC bit 3 flips BG maps; LCD off only in VBlank; blank first frame; OBJ toggles mid-frame | 04:95–96, 05:20, 06:86 | holds [V LCDC]; the window-bit timing is C4 |
| VBlank on entering mode 1; no VBlank with the LCD off, so the timer paces audio | 04:99, 05:22 | holds [V Interrupt Sources] |
| dispatch 5 M-cycles, IME cleared, VBlank first | 06:78 | holds [V Interrupts] |
| window row counter advances only when drawn | 04:90, 05:42, 06:86 | holds [V Window] |
| SCX low bits read at line start, so mode 0 or the next mode 2 | 05:44 | holds [V Scrolling] |
| TAC 4,096 Hz, TMA 192 → 64 Hz | 04:99, 05:22 | arithmetic holds; "≤ 7%" doesn't (C6) [V Timer] |
| 384 tiles per bank, 768 on CGB | 09:68 | holds [V Tile Data]; wording n5 |
| two 32 × 32 maps, either usable by BG or window | 09:70, 04:96 | holds [V Tile Maps]; see m9 |
| WRAM 8 KiB, HRAM 127 B | 06:55, 03:80 | holds [V Memory Map] |
| MBC5 8 MiB | 06:70 | holds [V MBC5]. A 9-bit bank number makes `wCurBank` two bytes past bank 255; edition 1's "one or two banks" never gets there |
| B ≈ (1,140 − 160 − 120) ÷ 5.5 = 156 | 04:93 | arithmetic holds [I]; unit wrong (C7) |
| VBlank steps 1–5: 160 + 825 + 120 = 1,105 | 06:78 | holds [I]; a 35 M-cycle (3%) margin |
| STAT band path = 50 M-cycles; the vector's four instructions are 1 + 2 + 2 + 3 = 8 bytes, which fits | 06:80 | holds [I] |
| 96 lines × 50 = 4,800 = 27.3% of the frame | 06:80 | holds [I] |
| band fill 12 × 96 = 1,152 | 06:82 | holds [I] |
| split deadline 1,140 + 7 × 114 = 1,938 | 06:78 | arithmetic holds; that is line 7, not 8 (C4) |
| 360 × 16 × 5 = 28,800 M-cycles ≈ 1.64 frames; 360 map bytes ≈ 0.1 frame | 04:99 | holds [I] |
| WRAM shadows: 10 × 8 = 80, 10 × 18 = 180, 128 × 17 = 2,176 | 04:98 | hold [I] |
| field access `ld a,l; add k; ld l,a; ld a,[hl]` = 6 M-cycles | 06:51 | holds [I] |
| `jp hl` with `DE` as base, then `ld h,d; ld l,e` | 06:47 | valid [I] |
| bank switch: shadow first, then the MBC | 06:84 | sound [I]: an interrupt between the two writes restores the value main code is about to set |
| trail counts 5, 6, 11 | 06:45 | hold [I]; shmup n1 |
| Pong 87 lines, 733 tokens | 01:116 | holds [V] (`tokcount.py` rerun) |

gbcli, verified by reading its source, not by running it [V]: the `Op` enum (`request.rs:48–81`) has `build`, `run` (with `keys`, `until`, `raster`, `filmstrip`, `frame_budget`), `read`, `write` (with a `poke` kind), `shot`, `measure`, `checkpoint`/`restore`, `sym`, `power_cycle` and `doctor`. It has no `version`, `assets` or two-machine op, as 07:97 and R21 say. The SameBoy core supports `LcdOffLog` (`support.rs:50`), so `lcd_off` frames are measurable, and lacks `PpuModeEvents` and `ExecHookCoversInterrupts` (C10).

### Area 3: contradictions between parts

Found: C5 (`lcd_off` compared vs ignored), C6 (2N vs the timeline; "2–4" vs "≤ 2"; 7% vs 7.15%), C7 (96 vs 112), C3 (two `menu` result types), C10 (R2/S2, R7/S7, S6 vs the ruling), m1 (04 §6 vs 03:20), n1–n4, n11.

Checked and consistent:
- B is "about 150" as an estimate everywhere (04:93, 06:78), with 96 as the spike's bar.
- WRAM is 8 KiB everywhere.
- The trail counts match between 06:45, 10:13 and 10:44, apart from n1.
- There is one OAM order (04:92; 05:18).
- 03:18 and 04 §6 agree on `-`, `*` and flooring.
- S2's numeric cases (10:46) agree with 04 §6.
- The arithmetic in `hurt` (01:166) and in Pong follows 04 §6.
- The edition-1 table (index:41–48) agrees with parts 5–7: the coverage rows (05:95–97), the verb table (07:37–55), the HUD, `ram` and implicit-cut runtime, and "the STAT handler with one LYC entry".
- All fourteen deferred items have backlog entries.

### Area 4: examples against the types

Checked:
- **Pong** in full: C2, plus m2, m4, m10, n9 and n10.
- **The part 5 platformer block** type-checks. Its three `inout` arguments are distinct fields of `self`, and `HERO_BODY`'s literals are exact in `fx`. Two exceptions: `let hit = step(…)` hits m2, and `animate(self, body)` hits m3.
- **The grid signatures** fail (C3).
- **The part 1 declarations.** `hurt` checks out: `u8 − u8 → i16`, `max(0, …)` stays `i16`, and `as u8` is in range. `count_hits` is a bounded `while` in a `fn`, which is legal.
- **The "rest of the surface" block** is declared "a corpus, not a game", so I spot-checked it only. `w.hp -= dmg as! u8` (compound assignment in `x`'s type) and `score +|= dmg as u32` are both fine.

### Area 5: interactions between the new rules

- **`allow tear` vs commit groups:** m8.
- **`allow tear` vs `double`:** C8's `wTear` count.
- **`allow tear` vs `cut`:** no conflict; a cut body's writes are unbudgeted.
- **`seamless`:** m9.
- **`cut` vs the implicit scene-start cut vs `goto`:** C6.
- **`inout` exclusivity vs `self` plus a record:** m3.
- **Kernels taking actors:** C3.
- **`await`/`spawn` only as whole right-hand sides or statements:** sound. Every example already binds first. `if await …`, `match await …` and `return await …` must bind first too, which costs a line and clashes with nothing (`let … else` and `if let` still work).

### Area 6: the spikes

| spike | can PASS leave the risk open? | FAIL consequence stated? | note |
|---|---|---|---|
| S0 | yes: the statement is missing (C10) | yes | runnable before any compiler, as described: hand-lowered asm, the S2 prototype and a comparison script. But it also needs S3's handlers, and its doctor check fails by construction |
| S1 | partly: the 64-trail mix (C10) | yes | the 11-trail bound is realistic |
| S2 | yes, through C5's compared state | yes | its numeric corpus matches 04 §6; R2's programs differ (C10) |
| S3(a) | yes: measured in bytes, threshold 96 (C7) | yes | |
| S3(b) | yes: C1, C8; (2) fails by construction (C10) | yes | |
| S3(c) | measurable only by a conservative bound (C10) | yes | |
| S3(d) | sound test | misdirected (C4) | |
| S3(e) | its numbers conflict with each other (C6) | yes | |
| S4 | yes: parsing only (C9) | yes | |
| S5 | no | yes | |
| S6 | no | yes | the Wizard-of-Oz wording (C10) |
| S7 | no, but it measures `grid.push` (C3) | yes | the R7 bound differs (C10) |
| S8 | can't run (C10) | yes | |
| S11 | no | yes | |

## 3. Verdict

**Not ready as written; ready after the named fixes.** None of them reopens the language model. Most are a sentence or a paragraph of specification, or a sharper spike criterion. Fix them in the order the spikes run:

- **Before S3** (which can run first): C1, C4, C6, C7, C8, C10's S3 items, m7.
- **Before S1, S2 and S0:** C2, C5, m1, m2, m4, C10's S0, S1 and R2 items.
- **Before S4:** C3, C9, m3, m5, m6, and C6's `goto` rule.
- **Before S7:** C3.

**For Ben:**
- C3 is a type-system addition: an actor parameter type and kind lists, or grid over author-owned records.
- C4 changes the mechanism behind the ruled "line-8 LYC split" to a line-7 trigger with an HBlank write.
- m9 is a limit on the ruled `seamless`: a game with a window can't change rooms invisibly unless the window may share a `double` map.

Everything else is the designer's to fix. A second check of the changed paragraphs, not the whole set, is enough before S3 and S4 are detailed.
