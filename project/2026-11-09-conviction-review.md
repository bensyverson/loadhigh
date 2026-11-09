# Conviction review: go or no-go on implementing LoadHigh

2026-11-09, ninth session, job leaf `nhozmW` (decision for Ben). **Recommendation: go**, with the conditions below. This review reads the [spike results table](2026-11-08-spike-results.md), as [design part 10](design/10-risks-spikes.md) ▸ What the conviction review reads asks, together with the rulings up to the Eighteenth round ([rulings](2026-11-07-rulings-design-review.md)). Ruling 5 of the [LoadHigh decision](2026-11-07-decision-loadhigh.md) holds implementation until this review. Nothing here is re-measured. Every figure comes from the results table, which names the command that reproduces it.

## The verdict, risk by risk

The table's status column was written on 2026-11-08, and several rows were superseded by the update blocks at its end. This is the current status of each risk, with the block that changed it.

| status | risks |
|---|---|
| **PASS** | R3, R4, R6 (recount, Sixteenth 1), R9, R11, R12 and R21 (`ops.py`, leaf Gk4PRh), R13 (against the re-frozen table, leaf qLcTZY), R18 (restore under load, leaf GDCyO9), R20 (oracle half; the `at` question ruled, Fourteenth 2), R23, R24 (both halves) |
| **FAIL, fallback adopted** | R1 (the compiled walk), R2 (S0's Qf7; `s0-mash` refused as D-KEYS-OPPOSING), R5 (cycle budgets as warnings, `measure` authoritative), R7 (the same), R15 (Tenth 2), R16 (sections named for their source, `$0000–$00FF` guarded), R17 (tick-locked drain, two lanes with L = 14), R19 (Thirteenth 1, Twelfth 17) |
| **accepted in writing** | R8 (S8 deferred until the front end exists), R14 (paper, Eighteenth 1), R20's Rust-model half (Eighteenth 2), R22 (Fourteenth 3) |
| **backlog** | R10 (art as text) |

**No risk is FAIL without an adopted fallback, and none lacks evidence or a written acceptance.** That is part 10's bar for go.

## What go carries into implementation

These are not reasons for no-go. They are the places where the evidence is thinnest, so implementation should reach them first and measure them again.

1. **The cycle margins are real but not wide.** The busiest measured frames, with S7's kernels and the opposing-direction mask, are scrolll12o at 87.0%, plat coin8 77.2% and platl12 67.2% (results table ▸ Fourteenth round). The compiled walk is 1,030 M at 64 trails net of bodies, but 1,605 if every pool handler waits, over the 1,500 limit (R1). And the static cycle bound runs 64–74% over the whole measured tick (R5). That is why cycle budgets are warnings and `ldh measure` is the authority. A game near the edge learns it from `measure`, not `check`.
2. **The suspension rows of the re-frozen table are counted, not run.** Fifteenth round 2–3's rows (the freeze at the statement, a cut's bit, the park test) have [I] costs and no ROM check, because the interpreter still applies a suspension from the next tick, and when a suspension *ends* is open question 10. Open questions 10–13 ([11-open-questions.md](design/11-open-questions.md)) should be ruled before the Rust interpreter implements suspension.
3. **R6 passes on edition 2's run, recounted.** Edition 3's surgical additions were frozen without a run of their own (Sixteenth 2). They only add, so they should not hurt, but the first agent-written games against the real `ldh check` are the next evidence.
4. **R8 is unmeasured.** Whether `check` and `test` are fast enough for an agent's tight loop is known only once the Rust front end exists (S8).
5. **The hardware layer has no Rust model yet** (R20's accepted half). S2 compared `display` against a Python drain replay. The Rust model must reproduce those 0 / 0 / 0 runs before it counts.
6. **The fallbacks must be built, not just recorded:** R16's section naming and low-memory guard, R2's D-KEYS-OPPOSING, R17's two lanes, and R5/R7's warnings.

## Conditions on go

- **The spikes are the test oracle for the first implementation.** Each Python prototype (the interpreter `spikes/s2/interp.py`, the grammar checker `scripts/ldh_grammar_check.py`, the frozen pattern table `spikes/patterns.md` at SHA-256 `9e2444c0…`) is the reference the Rust crates must agree with, through the same traces and the same oracle comparisons, before it is retired. The Python stays tooling, never something a game author needs.
- **Rule open questions 10–13 before suspension is implemented** (item 2 above).
- **Build order follows the thinnest evidence:** the front end and `check` first (R8 measured as soon as it runs), then the interpreter and the oracle harness against S2's traces (R2, R20), then the backend's compiled walk from the frozen table, with `measure` (R1, R5, R7).
- **Parked work stays parked:** variable-width fonts (Seventeenth round; backlog), the documentation layer (leaf `9fpFn0`), and the web editor wait until edition 1 runs end to end.

## What no-go would mean

No-go would say the design cannot be trusted as specified, and the evidence doesn't say that. Every FAIL found a defect in the design or the measurement and was answered by a ruling that a later spike or re-run confirmed (the compiled walk, the tick-locked drain, the opposing-direction rule, R13's raise). A no-go would leave the project in design with no question that more spikes are positioned to answer. The remaining unknowns (items 1, 4 and 5) can only be measured with the implementation.

## Question for Ben

**Go or no-go on implementing edition 1?** *Recommend go*, under the conditions above. A go ruling becomes the Nineteenth round and closes `nhozmW`. The implementation plan is the next leaf.
