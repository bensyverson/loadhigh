# Conviction review: go or no-go on implementing LoadHigh

2026-11-09, ninth session, job leaf `nhozmW` (decision for Ben). **Ruled: go** (rulings ▸ Twentieth round, 2026-11-09). **Recommendation: go**, with the conditions below, of which three are new proposals for Ben to rule. This review reads the [spike results table](2026-11-08-spike-results.md), as [design part 10](design/10-risks-spikes.md) ▸ What the conviction review reads asks, together with the rulings up to the Eighteenth round ([rulings](2026-11-07-rulings-design-review.md)). Ruling 5 of the [LoadHigh decision](2026-11-07-decision-loadhigh.md) holds implementation until this review. Nothing here is re-measured. Every figure comes from the results table, which names the command that reproduces it.

> **Revised the same day, before Ben ruled, after an independent check of this draft (fa9a6ab).** R7's residual was understated: the edition-1 platformer is over R7's 60% gate, and R7's fallback is unconfirmed. R6 was listed as PASS although its criterion changed after its run. Three ruling citations were wrong. "Parked work stays parked" contradicted the backlog's recorded un-park triggers. The oracle condition was stated as if ruled. Open questions 12–13 reach beyond suspension. Each is corrected below.

## The verdict, risk by risk

The table's status column was written on 2026-11-08, and several rows were superseded by the update blocks at its end. This is the current status of each risk, with the block or ruling that changed it. Part 10's rule applies throughout: a spike whose criterion changed after its run is a FAIL as registered, even when the reworded criterion passes.

| status | risks |
|---|---|
| **PASS** | R3, R4, R9, R11; R12 and R21 (`ops.py`, leaf Gk4PRh); R13 against the re-frozen table (leaf qLcTZY; open question 13 is a further R13 order question, below); R18 (restore under load, leaf GDCyO9); R20's oracle half (the `at` question ruled, Fourteenth 7); R23 (S4(2)'s rjE and oDy FAILs have adopted fixes, Twelfth 1–7); R24 (both halves) |
| **FAIL, fallback adopted and confirmed by a re-run** | R1 (the compiled walk; Eleventh 4, Thirteenth 1); R2 (S0's Qf7 reworded, Fourteenth 5; `s0-mash` refused as D-KEYS-OPPOSING); R15 (Tenth 2; the figures reproduced by `r15.py`); R17 (tick-locked drain and two lanes with L = 14; Eleventh 4, Thirteenth 1, Fourteenth 2; tick lock and run 4 under a HUD pass) |
| **FAIL, fallback adopted, not yet confirmed** | R5 (cycle budgets as warnings, `measure` authoritative; Twelfth 15, 25); **R7** (the ordered optimization passes (a)–(e), scene-change ticks exempt, Twelfth 14; overruns warn, Twelfth 25; its acceptance test, the scroller fitting with streaming, has not been run); R16 (sections named for their source, `$0000–$00FF` guarded, Eleventh 3; no re-run, and S7 reports no error classes); R19 (Thirteenth 1, Twelfth 17, on the fade half of O51) |
| **FAIL as registered, passing as reworded** | R6 (INVENTED recounted under Sixteenth 1 after the re-run; edition 3's surgical additions frozen under Sixteenth 2 without a run) |
| **accepted in writing** | R8 (S8 deferred until the front end exists, Fourteenth 8); R14 (paper, Eighteenth 1); R20's Rust-model half (Eighteenth 2); R22 (Fourteenth 8) |
| **descoped to the backlog** | R10 (art as text) |

**No risk is FAIL without an adopted fallback, and none lacks a spike result or a written acceptance.** That is part 10's bar (▸ What the conviction review reads), read with the Eighteenth round's two acceptances, which part 10 does not yet record, and with R10 descoped.

## What go carries into implementation

These are where the evidence is thinnest, so implementation should reach them first and measure them again. The first is the largest.

1. **R7: the edition-1 platformer is over R7's 60% gate, and the fallback that should close the gap is unmeasured.** R7's gate is the worst tick at ≤ 60% of 17,556 M-cycles on the two edition-1 scenes, and it is on the toolchain (part 10 ▸ R7). With every measured lever (levers 1 and 2, the OAM tail clear) and the opposing-direction mask, the platformer's busiest tick is 61.8% (platl12o), and 77.2% and 67.2% without all of them (plat coin8, platl12). Sokoban is 42.1%. The paper scroller is at 87.0%, against its 85% design target, before streaming is built (results table ▸ Fourteenth round; S7 finding). R7's fallback is the ordered list of Twelfth 14: (a) optimization passes over LIR, (b) lever 2, (c) the OAM tail clear, (d) a cheaper text and `settile` path, (e) `asm` with a `model`. Its acceptance test, the scroller fitting with streaming, has not been run, and (a) and (d) have not been measured. Since Twelfth 25, an overrun is a warning, so a game over the line still builds and runs, with a lag frame where it overruns. The gate is a toolchain goal the implementation must meet, not a property of the language.
2. **The cycle bound is loose, and the walk has an edge.** The static cycle bound runs 64–74% over the whole measured tick (R5), which is why cycle budgets are warnings and `ldh measure` is the authority. The compiled walk is 1,030 M at 64 trails net of bodies, but 1,605 if every pool handler waits, over the 1,500 limit (R1).
3. **The suspension rows of the re-frozen table are counted, not run.** Fifteenth round 2–3's rows (the freeze at the statement, a cut's bit, the park test) have [I] costs and no ROM check, because S2's interpreter still applies a suspension from the next tick, against Fifteenth 2. When a suspension *ends* is open question 10.
4. **Open questions 10–13 ([11-open-questions.md](design/11-open-questions.md)) were unruled when this was drafted.** (**Ruled the same day, rulings ▸ Nineteenth round;** applying them to the design, the table and S2's interpreter is leaf `24xAuE`.) 10 and 11 are about suspension. 12 asks whether `emit` and hits enter a slot killed this tick, and 13 how `wait press` and `wait until` count when an `emit` enters them, which its own text calls "the order surprise R13 is about". The interpreter meets 12 and 13 long before it implements suspension.
5. **R6 rests on edition 2's run, recounted.** Edition 3's additions only add, so they should not hurt, but the first agent-written games against the real `ldh check` are the next evidence.
6. **R8 is unmeasured.** Whether `check` and `test` are fast enough for an agent's tight loop is known only once the Rust front end exists (S8).
   > **Corrected 2026-11-15 (leaf `S3D3wv`):** S8 has run: `check` 16.5 ms and a 600-tick `test` 26.8 ms on the RPG transcription, PASS ([finding](2026-11-15-s8-toolchain-speed.md)); only R8's `build` half is still accepted in writing, and the table above's R8 entry reads so.
7. **The hardware layer has no Rust model yet** (R20's accepted half). S2 compared `display` against a Python drain replay, 0 / 0 / 0 on the platformer. The Rust model must reproduce those runs before it counts.
8. **The fallbacks must be built, not just recorded:** R1's compiled walk, R7's optimization passes, R15's 256-scaled `SIN` table, R16's section naming and low-memory guard, R2's D-KEYS-OPPOSING, R17's two lanes, and R5's warnings.
9. **Record-keeping left open** (results table ▸ Still open, item 7): leaf `vvCDhw` marks O51 passed against its finding's split verdict; S1's finding does not record the compiled walk's re-run of But or the 2,933 correction; part 10 lacks Result notes for most spikes and a Revision note for the Eighteenth round. And a possible gbcli ask: its `version` op carries no build commit.

## Conditions on go

Two follow from rulings already made. Three are **new proposals**, marked, for Ben to rule with the go.

- **R7 is measured early.** The first backend milestone is the two edition-1 scenes compiled and measured against the 60% gate, then the scroller with streaming (R7's acceptance test), applying Twelfth 14's passes in order until they fit or (e) is reached. This follows from Twelfth 14 and part 10 ▸ R7.
- **Rule open questions 10–13 before the interpreter implements what each governs:** suspension's start and end (10, 11), `emit` and hits into a slot killed this tick (12), and untimed waits entered by an `emit` (13).
- ***New:* the spikes serve as reference oracles for the first implementation.** The spikes plan says spike code is throwaway, and nothing outside `spikes/` builds on it. This proposal keeps that: nothing builds on the spike code. But their traces and comparisons become tests the Rust crates must reproduce before a spike is retired. The grammar checker serves for the corpus. S2's interpreter serves for S2's programs and traces (Pong, the platformer, the numeric cases, the R13 cases), not for suspension or for anything open questions 10–13 change until it is updated. The frozen pattern table (SHA-256 `9e2444c0…`) serves for the backend. Python stays tooling, never something a game author needs.
- ***New:* build order follows the thinnest evidence.** The front end and `check` come first, with R8 measured as soon as it runs. Then the interpreter and the oracle harness against S2's traces (R2, R20). Then the backend's compiled walk from the frozen table, with `measure` and R7's milestone above (R1, R5, R7).
- ***New, only if Ben wants it:* hold the parked work until edition 1 runs end to end.** That would change their recorded triggers. As recorded, a go ruling un-parks variable-width fonts (backlog: "the conviction review rules go, or gbcli's font kind lands"). The web editor un-parks once the go is ruled and edition 1's interpreter exists. The documentation layer (leaf `9fpFn0`) is an open spec task Ben placed after this review, not parked. **Recommend keeping the recorded triggers,** and scheduling those three after R7's milestone in the implementation plan, since none of them bears on the evidence above.

## What no-go would mean

No-go would say the design cannot be trusted as specified. The evidence doesn't say that, though R7 says the toolchain has real optimization work ahead. Four FAILs (R1, R2, R15, R17) found a defect in the design or the measurement and were answered by a ruling that a re-run confirmed. Four more (R5, R7, R16, R19) have rulings that only the implementation can confirm: a compiler's passes, its section naming, its warnings, its cut pacing. R13's PASS turned out to say nothing about the frozen table, and the re-freeze answered it. A no-go would leave the project in design with no question that more spikes are positioned to answer. R7's passes, R8, the hardware-layer model and R16's mapping can only be measured with the implementation.

## Questions for Ben

1. **Go or no-go on implementing edition 1?** *Recommend go*, under the conditions above, with R7 as the first thing the backend measures.
2. **The three new proposals:** spikes as reference oracles, scoped as above; the build order; and the parked work keeping its recorded triggers. *Recommend yes to all three.*

A go ruling becomes the Twentieth round and closes `nhozmW`. The implementation plan is the next leaf.
