# LoadHigh: open questions for Ben

Part of the [LoadHigh design](../2026-11-07-loadhigh-design.md). The draft's thirteen questions, the review's seven decisions, the nine questions revision 1 raised and the three the [design check](../2026-11-07-loadhigh-design-check.md) raised were all ruled on 2026-11-07: [2026-11-07-rulings-design-review.md](../2026-11-07-rulings-design-review.md), its first section, ▸ Second round and ▸ Third round. In short, from the third round: kernels take the author's actors through field-only protocols; the top-HUD split fires at LYC = 8N − 1 and writes in that line's HBlank, hiding the window with WX; the window may share a `double` map. Each is applied in the parts it touches (01, 02, 03, 04, 05, 06, 08, 09, 10) by Revision 2.

## Open

New questions go here with options and a recommendation; ruled ones move to the rulings doc.

Questions 1 (actor references writable without `&`: yes, option a) and 2 (E beside B: yes) were ruled on 2026-11-07: [rulings doc ▸ Fourth round](../2026-11-07-rulings-design-review.md). What remains is for the main thread, not Ben.

### 4. Two `suspend others` issuers in one tick (found 2026-11-08 lowering T16's union) — ruled 2026-11-09

> **Ruled:** option (a), as recommended: the first issuer in walk order wins; a later issuer that tick is frozen from that statement, and its suspension begins when the first ends ([rulings](../2026-11-07-rulings-design-review.md) ▸ Fourteenth round 3). Applied in [04-semantics.md](04-semantics.md) §5 and [06-compilation.md](06-compilation.md) ▸ Lowering waits (Revision 9). Kept here as the record; nothing remains open under this heading.

Two owners can each reach `suspend others` in the same tick, since phase 3 tests `wSuspend` only at its top (patterns.md ▸ §9 *No row: two `others` issuers at once*). 04 §5's "nested suspensions union" read literally freezes both issuers, a deadlock; S2's interp.py instead lets the later overwrite the earlier, which loses a suspension. Options: (a) **first in walk order wins**: a later issuer that tick is itself frozen from that statement, and its suspension begins when the first ends; (b) the union, accepting the deadlock as the author's bug, with a diagnostic where the checker can see two issuers; (c) last wins. **Recommendation: (a)**, deterministic in walk order and no deadlock; both executors already share the walk order.

### 5. A `kill` of the issuing actor inside its suspend body (found 2026-11-08) — ruled 2026-11-09

> **Ruled:** as recommended, a slot's death ends its suspensions ([rulings](../2026-11-07-rulings-design-review.md) ▸ Fourteenth round 4). Applied in [04-semantics.md](04-semantics.md) §5 and [06-compilation.md](06-compilation.md) ▸ Lowering waits (Revision 9). Kept here as the record; nothing remains open under this heading.

The kill ends the trail before the body's end clears the bit, so the scene stays frozen for good, in the lowering and in S2's interp.py. 04 doesn't say whether a kill ends a suspension. **Recommendation: a slot's death ends every suspension it issued** (the runtime clears that site's bit when it frees the slot), as a `goto` already leaves nothing set.

### 6. B and F when the `double` lane drains beside the visible lane (found 2026-11-08, leaf GDCyO9) — ruled 2026-11-09

> **Ruled:** option (b), as recommended, with the switch at **14** bytes rather than "about 13": B stays 170; a tick in which both lanes drain is charged a fixed lane switch L = 14 (59 M ÷ 4.5 = 13.1, rounded up), so that tick's items have 156, the budget S3 measured passing 600/600 (13 would leave 157, unmeasured); F becomes 12 ([rulings](../2026-11-07-rulings-design-review.md) ▸ Fourteenth round 2). Applied in [04-semantics.md](04-semantics.md) §7, [05-runtime-kernels.md](05-runtime-kernels.md) ▸ Background and [06-compilation.md](06-compilation.md) ▸ The target seam and ▸ Budgets (Revision 9). Kept here as the record; nothing remains open under this heading.

S3 built the two-lane drain (spikes/s3, `LANES`): ordering and `pending` match the model, but at B = 170 two lanes overrun line 0's mode 3 (stop markers up to 1,223 M against the 1,160 deadline; `b6_lanes` 99/600). The lane switch measures **59 M** (the double-flip rec estimated 15–25), and drain start 358 M, so part 10's formula gives B = ⌊0.95 × (1,160 − 358 − 59) / 4.5⌋ = **156**; at 156 every run passes 600/600, under lag too. A flip measures 53 M against F = 11 × 4.5 = 49.5 charged. Options: (a) **B = 156 whenever a scene has a `double` map**; (b) **keep B = 170 and charge the switch as a fixed ~13 bytes in any tick where both lanes drain**, so a game without a `double` map, or a tick with one lane, loses nothing; F becomes 12 either way. **Recommendation: (b)**, since the cost is paid only where it is incurred, and the checker already sums per tick. Both B and F are semantic constants (04 §7), so this is Ben's. Evidence: [S3(a)(b) finding](../2026-11-07-spike-s3ab-vblank.md) ▸ R17: the tick lock, the lanes and `pending`.

### 7. Do a killed actor's own trails run for the rest of its tick? (found 2026-11-09, applying Fourteenth round 9) — ruled 2026-11-09

> **Ruled:** as recommended ([rulings](../2026-11-07-rulings-design-review.md) ▸ Fifteenth round 1). Applied (leaf `qLcTZY`) in [04-semantics.md](04-semantics.md) §3 ▸ Kill during iteration and [06-compilation.md](06-compilation.md) ▸ Lowering waits (Revision 10), and in `spikes/patterns.md` Errata 4 (CW_SLOT, CW_POOL, F1, CW_KILL), where S2 checks it by ROM. Kept here as the record; nothing remains open under this heading.

Kills apply in phase 5 (04 §3 ▸ Lifecycle), and the ruling restates only `for` ("skips a slot killed earlier in the same tick"). patterns.md §9's walk treats a kill-pending slot as live until phase 5, so an actor killed early in the walk still runs its own trails and handlers later that tick. Options: (a) **as now**: a killed actor finishes its tick, and only `for` skips it; (b) the walk also skips a kill-pending slot, so a kill takes effect at once for scheduling too (the walk tests the slot's kill-pending bit 6, as `for` must). **Recommendation: (b)**, so one rule covers "killed this tick" for `for` and the walk alike, and a killed enemy doesn't fire a shot after its death. It costs one bit test per slot visit.

### 8. When does `suspend others` start freezing: at the statement or the next tick? (found 2026-11-09) — ruled 2026-11-09

> **Ruled:** as recommended ([rulings](../2026-11-07-rulings-design-review.md) ▸ Fifteenth round 2). Applied (leaf `qLcTZY`) in [04-semantics.md](04-semantics.md) §5 and [06-compilation.md](06-compilation.md) ▸ Lowering waits (Revision 10), and in `spikes/patterns.md` Errata 4 (§9 ▸ Suspension, CW_SUSP at the statement). When a suspension's end takes effect within its tick is a new question (patterns.md ▸ §9 *No row: when a suspension's end takes effect*).

04 §7's cut table says others are frozen "from here", while patterns.md applies a suspension from the next tick's phase 3; Fourteenth round 3's "a later issuer that tick is frozen from that statement" only makes sense under the at-the-statement reading for issuers and leaves non-issuing trails later in the walk unclear. Options: (a) **at the statement**: trails later in this tick's walk are frozen at once; (b) **from the next tick**: every trail finishes this tick, except a later issuer, which ruling 3 freezes. **Recommendation: (a)**, the reading 04 already states and the one ruling 3 assumes; the walk tests `wSuspend` per owner rather than once at its top.

### 9. A `cut` and a `suspend others` in the same tick (found 2026-11-09) — ruled 2026-11-09

> **Ruled:** as recommended ([rulings](../2026-11-07-rulings-design-review.md) ▸ Fifteenth round 3). Applied (leaf `qLcTZY`) in [04-semantics.md](04-semantics.md) §5 and [06-compilation.md](06-compilation.md) ▸ Lowering waits (Revision 10), and in `spikes/patterns.md` Errata 4 (T16's park test, T17's bit). Kept here as the record; nothing remains open under this heading.

A `cut` suspends "as by `suspend others`" (04 §7), but ruling 3 speaks only of two `suspend others` issuers. **Recommendation:** treat a `cut` as an issuer under ruling 3's walk-order rule, so a later `cut` that tick waits for the first suspension to end and then runs, and a later `suspend others` waits for the cut.

### 10. When does a suspension's end take effect within its tick? (found 2026-11-09, leaf qLcTZY) — ruled 2026-11-09

> **Ruled:** as recommended ([rulings](../2026-11-07-rulings-design-review.md) ▸ Nineteenth round 1). Applied (leaf `24xAuE`) in [04-semantics.md](04-semantics.md) §5 and [06-compilation.md](06-compilation.md) ▸ Lowering waits (Revision 11), and in `spikes/patterns.md` Errata 5 (§9 ▸ Suspension: the second walk carries every trail under CW_SUSP guards; the CW_SUSP owner test), where S2 checks it by ROM. Kept here as the record; nothing remains open under this heading.

Fifteenth round 2 rules that `suspend others` freezes at the statement. It does not say when the freeze ends. A body ends in the issuer's turn, and the trails after the issuer in that tick's walk could either run that tick or wait for the next. Options: (a) **at the statement too**: they run that tick. In the lowering, the second walk then carries every trail, each frozen one under a guard on its bits (8 M run, 9 skipped, per guard and tick while suspended), so its ROM grows to the first walk's; (b) **from the next tick**: the second walk as it is (patterns.md Errata 3). **Recommendation: (a)**, so freezing is symmetric and a parked issuer "begins when the first ends" within that tick (Fourteenth round 3). A cut is unaffected: 04 §7 lifts it at the start of a tick's phase 3. The detail is in patterns.md ▸ §9 *No row: when a suspension's end takes effect*. S2's interpreter still applies both the start and the end from the next tick, so it needs this ruling and ruling 2 before it can check suspension by ROM.

### 11. Does an `emit` enter a frozen owner's handler? (found 2026-11-09, leaf qLcTZY) — ruled 2026-11-09

> **Ruled:** as recommended ([rulings](../2026-11-07-rulings-design-review.md) ▸ Nineteenth round 2). Applied (leaf `24xAuE`) in [04-semantics.md](04-semantics.md) §3 and §5 and [06-compilation.md](06-compilation.md) ▸ Lowering waits (Revision 11), and in `spikes/patterns.md` Errata 5 (K8's freeze test; T16's park test retired), where S2 checks it by ROM. Kept here as the record; nothing remains open under this heading.

04 §5 freezes "every other script, handler, timer and `when`", but `emit` enters a waiting handler on its idle test alone (04 §3; patterns.md K8). The issuer's body can emit into a frozen owner. Options: (a) **no**: a frozen owner's handlers ignore an emit, as they ignore their own triggers. K8 then tests the freeze bits before each entry where a suspension can be active (about 8 M), and T16's park test (Errata 4) has nothing left to catch; (b) **yes**: the handler runs, and a suspend or cut site in it parks (Errata 4's park test). **Recommendation: (a)**, since frozen means fully frozen (Twelfth round 18).

### 12. Does an `emit`, or a hit, enter a handler of a slot killed this tick? (found 2026-11-09, leaf qLcTZY) — ruled 2026-11-09

> **Ruled:** as recommended ([rulings](../2026-11-07-rulings-design-review.md) ▸ Nineteenth round 3). Applied (leaf `24xAuE`) in [04-semantics.md](04-semantics.md) §3 ▸ Kill during iteration and ▸ Collision pairs and [06-compilation.md](06-compilation.md) ▸ Lowering waits (Revision 11), and in `spikes/patterns.md` Errata 5 (K8's slot test; §10's phase 4), where S2 checks it by ROM. Kept here as the record; nothing remains open under this heading.

Fifteenth round 1 stops a killed slot's walk for the rest of the tick. Its rationale is that a killed enemy fires nothing after its death. But `emit` and phase 4 still enter a kill-pending slot's handlers, in S2's interpreter and in the table (K8 and phase 4 test liveness, and a kill-pending slot is live until phase 5). Options: (a) **no**: K8's and phase 4's slot tests take F1's test (`dec a` / `cp $3F`, the same cost), so a killed slot is entered by nothing; (b) **yes**, as now: only the walk and `for` skip it. **Recommendation: (a)**, which is one "killed this tick" rule for every way a slot can run. *Evidence (independent code review, 2026-11-09):* S2's interpreter confirms both entries. An `emit` from a slot later in the walk enters a handler of a slot that killed itself earlier in the tick, and phase 4 fires `on hit` on an actor killed in phase 3, both handlers of the pair running (probes in the review's report; not committed). A sub-question for (a): whether the *partner's* `on hit` fires against a killed actor, which 04 ▸ Collision pairs does not say. **Recommendation:** no, since the pair is computed over live slots and a killed slot is not live for running.

### 13. Does "a wait counts from the tick after it is entered" cover `wait until` and `wait press`? (found 2026-11-09, leaf qLcTZY) — ruled 2026-11-09

> **Ruled:** as recommended ([rulings](../2026-11-07-rulings-design-review.md) ▸ Nineteenth round 4). Applied (leaf `24xAuE`) in [04-semantics.md](04-semantics.md) §3 and [06-compilation.md](06-compilation.md) ▸ Lowering waits (Revision 11), and in `spikes/patterns.md` Errata 5 (K8 raise's yield branch for `wait press`; §8's T record; T9), where S2 checks it by ROM. Kept here as the record; nothing remains open under this heading.

Fourteenth round 9 names `wait N` and `yield`. A handler that an emit enters ahead of the walk and that reaches `wait until c` or `wait press b` is re-tested at its own turn in the same tick, in both executors. So `on press a { emit ping }` into a later `on ping { wait press a }` resumes in the same tick, on the press that caused it, while the same handler entered behind the walk waits for the next press. Options: (a) **both count from the next tick**: an untimed wait entered ahead of the walk is not tested at its turn in that tick. The lowering needs a mark or a T record raised by 2, about the K8 raise's cost; (b) **neither**: an untimed wait is a test, and a condition already true costs 0 ticks (04 §3); (c) **`wait press` only**, since an edge belongs to its tick, while `wait until` keeps (b). **Recommendation: (c)**. 04 §3 tests `wait until c` at the waiting trail's turn, so a condition made true earlier in the tick is seen there whatever entered the wait, and testing it at an ahead record's turn is that same rule. A `wait press` that sees the very press which entered it is the order surprise R13 is about.

### 3. gbcli ask: a protocol version on `doctor` (for the main thread, not a ruling) — settled 2026-11-08

> **Settled:** gbcli answered with a `version` op (`VersionMade { gbcli, protocol, sameboy, patch_set }`, `PROTOCOL_VERSION` 1; leaf `sUOJQb`), not a field on `DoctorMade`, and its `assets` op (leaf `7gGMeZ`) has landed too; `ldh doctor` uses the op ([07-toolchain-cli.md](07-toolchain-cli.md) ▸ gbcli). Kept here as the record; nothing remains open under this heading.

`DoctorMade` carries only `checks` [V gbcli `crates/protocol/src/toolchain.rs:275–277`, as of 2026-11-07; was 241–243 at the check], so `ldh doctor` cannot check the protocol version the design assumed (check C10). The ask is a `protocol_version` field on `DoctorMade`, or a `version` op. Until it lands, `ldh doctor` reads `gbcli --version` on the CLI ([07-toolchain-cli.md](07-toolchain-cli.md) ▸ gbcli). Filed by the main thread on 2026-11-07 as gbcli leaf `sUOJQb`; the `assets` op is gbcli leaf `7gGMeZ`.

### 14. Does an `emit`'s trail finish its turn when the handler it enters suspends? (found 2026-11-09, leaf 24xAuE) — ruled 2026-11-09

> **Ruled:** as recommended ([rulings](../2026-11-07-rulings-design-review.md) ▸ Twenty-second round 1). (Applied 2026-11-09, leaves QZEpr1 and HwXQiq: 04 §5 cites it; patterns.md §9, Errata 6, cites it; Errata 5 already lowered it.)

An `emit` enters a handler synchronously, and that handler can reach `suspend others`. Options: (a) **the emitting trail finishes its turn**; a trail freezes at its turn, never in the middle of one, and the trails after it in the walk are frozen; (b) the emitting trail stops at the emit. **Recommendation: (a)**, which is how Errata 5 lowers it and how 04 §5 now reads ("A trail is frozen at its turn, never in the middle of one").

### 15. Does a `suspend others` reached in an `on hit` freeze the later `on hit` entries of that tick? (found 2026-11-09, leaf 24xAuE) — ruled 2026-11-09

> **Ruled:** as recommended ([rulings](../2026-11-07-rulings-design-review.md) ▸ Twenty-second round 2). (Applied 2026-11-09, leaves QZEpr1 and HwXQiq: 04 §5 and 06 ▸ Lowering waits, Revision 12; patterns.md §10, Errata 6; S2's interpreter; S7's platformer ROM.)

Phase 4 runs `on hit` handlers pair by pair, and nothing tests the suspension between its entries, in the interpreter or in patterns.md §10. **Recommendation: yes**, by Nineteenth round 2's rule: each phase-4 entry tests the freeze bits as K8's entries do (8 M), and the interpreter tests `frozen` before each `on hit`.

### 16. Does `Kind.alive` read false for an actor killed this tick? (found 2026-11-09, leaf 24xAuE) — ruled 2026-11-09

> **Ruled:** as recommended ([rulings](../2026-11-07-rulings-design-review.md) ▸ Twenty-second round 3). (Applied 2026-11-09, leaves QZEpr1 and HwXQiq: 04 §3 and 06 ▸ Lowering waits, Revision 12; patterns.md ▸ K6, Errata 6; S2's interpreter.)

K6 reads true until phase 5, while `for`, `any`, `emit` and phase 4 now skip a slot killed this tick. **Recommendation: false**: K6 takes F1's slot test at the same cost, so one "killed this tick" rule covers queries too. Also open, without a ruling needed: a code in 08 for Nineteenth round 5's `wait N` over 65,534, and S2's interpreter does not yet end a killed issuer's suspension in phase 5 (Fourteenth round 4), which no program reaches.

### 17. Exclusivity: the whole actor, or only what the parameter can reach? (found 2026-11-09, leaf YMuyXe) — ruled 2026-11-09

> **Ruled:** as recommended, (b) (Twenty-fourth round 1). Applying it is leaf `4iXlod`, question 19 leaf `MtMvWz` ([rulings](../2026-11-07-rulings-design-review.md) ▸ Twenty-fourth round).

03 ▸ Parameters rejects `animate(self, self.body)` when `animate` writes `self`, so an actor argument the callee writes overlaps every path through that actor, and S6's program 03 expects that. The S4 corpus has `show_rival(self, who, 60, 255)` (`spikes/s4/raster.ldh:99`), where `show_rival(a: Actor, who: u8, …)` writes `a.visible` and `a.pos` and `who` is the actor's own `u8` field: by the rule as written it is D-EXCLUSIVITY, yet the corpus is meant to check clean, and through `a: Actor` the callee cannot reach `who` at all. Options: (a) whole actor, always (the corpus line is wrong); (b) **a protocol-typed parameter overlaps only the protocol's fields and the root `Actor`'s**, a concrete kind the whole actor; (c) field-granular for every parameter, from the callee's written fields (part 2's effect facts), which would accept S6's 03, since `animate` writes only `frame`. **Recommendation: (b)**: sound by the type alone, keeps S6's 03, accepts the corpus. ldh-check implements (b), marked provisional.

### 18. Catalog templates that hold one of 08's wordings (found 2026-11-09, leaf YMuyXe) — ruled 2026-11-09

> **Ruled:** as recommended (Twenty-fourth round 1). Applying it is leaf `4iXlod`, question 19 leaf `MtMvWz` ([rulings](../2026-11-07-rulings-design-review.md) ▸ Twenty-fourth round).

Three codes have a second wording in 08 that the catalog's one template cannot print. D-NARROWING says `… to {to} field {field}`, but the place may be a `var` or a local (S6's 06 renders `to u8 var hp`); D-EXCLUSIVITY's Revision 5 wording (`self is written by animate, and self.body is passed beside it`) has no template, so ldh-check fills the first and replaces the message; D-UNKNOWN-NAME always prints `; nearest: …`, with nothing to say when no name is near (ldh-check prints `none`). **Recommendation:** give D-NARROWING a `{what}` hole (`field`, `var`, `local`), let a catalog row carry a second template for an "also" wording, and make D-UNKNOWN-NAME's nearest clause optional.

### 19. Names the S4 corpus invents at its gaps (found 2026-11-09, leaf YMuyXe) — ruled 2026-11-09

> **Ruled:** the invented names are clues to what `std` should hold, or to a gap in the help and documentation; each is decided on its merits, not added wholesale (Twenty-fourth round 2). Until then they stay provisional built-ins. Applying it is leaf `4iXlod`, question 19 leaf `MtMvWz` ([rulings](../2026-11-07-rulings-design-review.md) ▸ Twenty-fourth round).

The corpus is to check clean, but at marked gaps it uses names no part declares: `use_raster` (G51), `scx_on_line` and `stat.mode3_writes` (G49), `set_bgp` (G4), `rotate` and `angle_between` (G43). **Recommendation:** rule each gap (a `std` declaration, or a corpus edit to the ruled form); until then ldh-check accepts these six as built-ins, marked provisional in `crates/ldh-check/src/builtins.rs`, so D-UNKNOWN-NAME stays on for every other name.

### 20. The type of `sign` (found 2026-11-09, leaf YMuyXe) — ruled 2026-11-09

> **Ruled:** as recommended, `i8` (Twenty-fourth round 1). Applying it is leaf `4iXlod`, question 19 leaf `MtMvWz` ([rulings](../2026-11-07-rulings-design-review.md) ▸ Twenty-fourth round).

05 lists `sign` and 01 uses it (`vx += sign(vx)`), but no part gives its result type. `spikes/s4/scroller.ldh:185` writes `sign(dx) * 0.5` with an `i16` `dx`: if `sign` keeps its operand's type that is D-MIXED-WIDTH (04 ▸ 6: an `i16` with `fx`). **Recommendation: `sign` returns `i8`** (its values are −1, 0 and 1), which mixes exactly with `fx` and `px`. ldh-check does this, provisional.

### 21. No code for a plain type mismatch (found 2026-11-09, leaf YMuyXe) — ruled 2026-11-09

> **Ruled:** as recommended, with a fix offered wherever the conversion is evident (Twenty-fourth round 3). Applying it is leaf `4iXlod`, question 19 leaf `MtMvWz` ([rulings](../2026-11-07-rulings-design-review.md) ▸ Twenty-fourth round).

03 ▸ Asset handles names D-TYPE-MISMATCH (a tile kind of another tileset), and 08 has no such row; nor does 08 have any code for `true` into a `u8`, a `Stats` into a `Cell`, or a wrong argument type. ldh-check therefore reports none of these. **Recommendation:** add D-TYPE-MISMATCH to 08, `expected {want} in {place}, found {got} ({expr})`, remedy `convert it (as), or change the declaration`.

### 22. Which single names a `let` pattern resolves before binding (found 2026-11-09, leaf YMuyXe) — ruled 2026-11-09

> **Ruled, then revised the same day:** members and variants are written Swift-style, `.down` in a typed context or `Dir.down`, and a bare name in a pattern always binds (Twenty-fifth round 1, replacing Twenty-fourth round 4's "binding an enum member's name is an error"). `let down = …` is legal again. Applying it is leaf `4iXlod`, question 19 leaf `MtMvWz` ([rulings](../2026-11-07-rulings-design-review.md) ▸ Twenty-fourth round).

03 ▸ Unions: "a single name in a pattern resolves to a variant in scope before it is taken as a new binder", and 03 ▸ Enums writes members qualified "except as `match` patterns". The corpus binds `let down = try_move(&p, 0, 1)` (`round3-blocks.ldh:75`), `let up = …` and `let fled = …` (`rpg.ldh`), where `down`, `up` (Dir) and `fled` (Outcome) are enum members. **Recommendation:** a single name resolves to a union variant in every pattern, and to an enum member only in a `match` arm; elsewhere it binds. ldh-check does this.

### 23. D-SINGLE-KIND-UNGUARDED in tests and top-level callables (found 2026-11-09, leaf YMuyXe) — ruled 2026-11-09

> **Ruled:** as recommended (Twenty-fourth round 1). Applying it is leaf `4iXlod`, question 19 leaf `MtMvWz` ([rulings](../2026-11-07-rulings-design-review.md) ▸ Twenty-fourth round).

The rule asks for "a dominating `spawn K` in the same owner or a guard on `K.alive`". A `test` is not an owner (Pong's P3 reads `Ball.pos.x` after `tick 2`), and a top-level `proc` runs in its callers' owners. **Recommendation:** a test is exempt (the key script makes the spawn); a top-level callable must guard or spawn within its own body, which shmup's `fire_aimed` does with `if !Ship.alive { return }`, an early exit that ldh-check counts as a guard for the rest of the block, as it counts `K.alive && …` for the right operand. ldh-check does both, provisional.

### 24. Whether a `repeat n` or `for` body's wait counts for loop-must-wait (found 2026-11-09, leaf 0rq6Gq) — ruled 2026-11-09

> **Ruled:** as recommended: the body's waits count, `repeat` and `for` read as running at least once (Twenty-fifth round 6). ldh-check does this (`crates/ldh-check/src/effects/cfg.rs`).

04 ▸ 4. Waiting: a `loop`/`while` in a script or task is D-LOOP-WITHOUT-WAIT when a path reaches its head without a primitive wait, and `repeat n` and `for` are exempt as loops themselves. Unstated: whether a wait inside a `repeat n` or `for` nested in such a loop puts a wait on the path. Read strictly it does not, since `n` may be 0 and a pool may be empty, and then S4's scroller is refused: actor Lift's `loop { repeat 2 { … repeat steps { pos += vel; yield } … } }` (`spikes/s4/scroller.ldh:182`) skips every wait when `dx` and `dy` are both 0, and would then spin forever within one tick. **Recommendation:** count the body's waits, reading `repeat` and `for` as running at least once, so the check stays a static rule that reports what is certainly wrong, and leave a zero-count spin to the interpreter's tick watchdog; the alternative, the strict reading, would need the corpus to guard the count (`if steps > 0`) or write `max N`. ldh-check does the recommendation, provisional (`crates/ldh-check/src/effects/cfg.rs`).

### 25. Whether D-WRITES-EXCEED-BUDGET charges the group header H (found 2026-11-09, leaf 0rq6Gq) — ruled 2026-11-09

> **Ruled:** as recommended: the check charges H and prints it (Twenty-fifth round 7). Applied in 08's row (Revision 13), the `ldh-diag` catalog, S6's program 08 text (`spikes/s6/FREEZE.md` ▸ Edition 3) and `crates/ldh-check/src/effects/budget.rs`; the paragraph below, which says it was not yet implemented, predates the ruling.

04 ▸ 7 charges each lane's group header, H = 8, against B in a tick in which the lane has an entry, so a full-screen `blit` drains as 360 + 18 × 5 + 8 = 458. 08's D-WRITES-EXCEED-BUDGET row, and S6's frozen program 08, print and sum `360 + 18 × 5 = 450`, without H. Both are over B = 170 there, but a tick near the line (a `blit` of 120 + 6 × 5 = 150 beside a `settile` and a header) passes the check and overruns the drain. **Recommendation:** charge H in the check and print it, `360 bytes in 18 entries, 360 + 18 × 5 + 8 = 458 in one tick`, an 08 revision (its template and S6's fixture text change with it). Until that is ruled ldh-check keeps 08's sum and wording, since the catalog's template is 08's and the fixture freezes it, so this recommendation is not yet implemented: marked provisional in `crates/ldh-check/src/effects/budget.rs`.

### 26. Which waits give a trail a timer (found 2026-11-09, leaf 0rq6Gq) — ruled 2026-11-09

> **Ruled:** as recommended: `cut` and the awaited `say`, `dialog`, `menu` and `fade` are timed (Twenty-fifth round 8). ldh-check does this (`crates/ldh-check/src/effects/local.rs`).

06 ▸ Trails makes the `waits` fact three-valued (none, untimed, timed), transitive "through `await`, `cut` and `every N`", and gives a 4-byte record with a timer when any wait is `wait N` or `every N`. Unstated: whether `cut` (whose fade is counted in ticks, 04 ▸ 7) and the awaited built-ins `say`, `dialog`, `menu` and `fade` (which type or fade at a speed in ticks) count ticks in the trail's own timer or in state of their own. **Recommendation:** treat them as timed until the lowering decides where their counters live, since a timer too many costs 2 bytes of WRAM and a timer too few is a compiler crash (the lowering asserts the fact). ldh-check does this, provisional (`crates/ldh-check/src/effects/local.rs`).

### 27. What unary minus means on an unsigned value (found 2026-11-09, leaf HQ9DIF) — ruled 2026-11-09

> **Ruled:** option (a) for `u8` and `u16` alike, not the recommended (b): `-a` on an unsigned value is the new D-NEGATE-UNSIGNED, fixable to `-(a as i16)` for a `u8` and to `-(a as i32)` for a `u16` (corrected below), so the type never changes silently ([rulings](../2026-11-07-rulings-design-review.md) ▸ Twenty-sixth round 4).

Neither 03 nor 04 §6 defines `-a` where `a` is `u8` or `u16`, and 08 has no code for it; `ldh-check` types it Unknown, so it is a missed check, not a false error. **Options:** (a) an error, a new D-NEGATE-UNSIGNED with the remedy `subtract from 0 into a signed type: 0 - (a as i16)`; (b) widen to the next signed type, as `hp - d` does (04 §6 ▸ subtraction widens); (c) wrap, like `0 -% a`. **Recommendation:** (b), since it matches subtraction's rule, which agents already learn from D-NARROWING. A negated `u16` would need `i32`, which 03 doesn't have, so `-a` on a `u16` is (a).

> **Correction (2026-11-09):** 03's table does have `i32` (and `u32`), and 04 §6 already widens to it (`u16 + i8` is `i32`). So the reason given for treating a `u16` differently was wrong: `-(a as i32)` is exact for every `u16`. The Twenty-sixth round's "no fix for `u16`" rested on this, and is put back to Ben. **Ruled the same day:** the `u16` fix is `-(a as i32)` (Twenty-sixth round 4, its correction).

> **Implemented (2026-11-09, leaf `LvSfcQ`):** "`ldh-check` types it Unknown" above no longer holds. It reports D-NEGATE-UNSIGNED there, with the fix `-(a as i16)` for a `u8` and `-(a as i32)` for a `u16`, and no fix for a `u32`, whose remedy is 08's "a u32 has no wider signed type: rethink the type". The negation stays Unknown, so nothing cascades from it (`crates/ldh-check/src/binary.rs`; tests in `crates/ldh-check/tests/negate_unsigned.rs`).

### 28. A task called inside an expression: which code, and is it fixable? (found 2026-11-09, leaf 0bDH0P) — ruled 2026-11-09

> **Ruled:** (a) as recommended, with no fix at such a site for now; no `await let` form is added ([rulings](../2026-11-07-rulings-design-review.md) ▸ Twenty-sixth round 5).

03 ▸ Callables gives D-TASK-WITHOUT-AWAIT to "a task called without `await`", and 08 marks the code `fixable` (the fix inserts `await`), with no "when". But `await` is a whole right-hand side, never a sub-expression (02 ▸ Notes on the grammar), so for `let x = t() + 1` no edit in place can add it: `1 + await t()` does not parse. Before leaf 0bDH0P the checker gave nothing there and dropped the task's waits (the review of 2f9b2d0, S2). Options: (a) D-TASK-WITHOUT-AWAIT, unfixable at such a site, with a note in the message, as D-FN-IMPURE does; (b) a new code, D-TASK-IN-EXPRESSION, beside D-PROC-IN-EXPRESSION, whose fix hoists `let v = await t()` to the line before, with the same withholding rules (under `&&`/`||`, in a loop or `wait until` condition, in an `else if`). **Recommendation: (a)** now, and 08's row becomes `fixable` when the call is a statement or a whole right-hand side, with the message's note `…; not fixable: await cannot stand inside an expression; bind it first: let v = await t()`; (b) only if agents are seen to stall on the note. ldh-check does (a), provisional (`crates/ldh-check/src/effects/callables.rs`); the `ldh-diag` catalog still marks the code `Always`, which its type allows (only a `Never` code is refused a fix), so changing the mark to `Sometimes` goes with the ruling. The task's waits are kept in its caller's facts either way (`crates/ldh-check/src/effects/facts.rs` ▸ the contract).

> **Since the ruling (2026-11-09, leaf `LvSfcQ`):** (a) is no longer provisional in ldh-check, and the `ldh-diag` catalog marks the code `Sometimes`. The message carries 08's note, pinned by `crates/ldh-check/tests/effects_sites.rs`. Under the Twenty-sixth round's ruling 8, a task called bare as the whole expression of a `match` arm also gets no fix, since `await` cannot stand as an arm's expression either; it gets the same note.

### 29. Can a handler stand in a race or par branch? (found 2026-11-09, leaf 0bDH0P) — ruled 2026-11-09

> **Ruled:** (a) as recommended: a handler is an owner member only, and 04's and 08's wording is corrected ([rulings](../2026-11-07-rulings-design-review.md) ▸ Twenty-sixth round 6).

04 ▸ 4. Waiting names "a branch whose body contains only handler declarations" as one that ends a race at once, and 08's D-RACE-BRANCH-NEVER-WAITS example is `race branch 2 contains only every frame`, with the remedy "move the handler outside the race". The grammar takes no handler in a block (`scripts/ldh.lark`: `block: "{" (stmt (TERM stmt)*)? TERM? "}"`, a handler only as an owner's `member`), and ldh-syntax refuses `race { on press a { … } } with { … }` (`on` is a reserved word). 06 ▸ Trails sizes a scene's trail table "from the nesting of `par`/`race`/handlers", which also reads as handlers nesting inside them. Options: (a) the grammar is right: a handler is an owner member only, and 04's and 08's wording is corrected (D-RACE-BRANCH-NEVER-WAITS keeps its other case, a branch that completes without waiting); (b) a block may hold handlers, scoped to the block's lifetime, which the grammar, the checker (each such handler a body with its own facts and trail) and the trail-table sizing then follow. **Recommendation: (a)** for edition 1: no spec program needs a scoped handler, and (b) adds a trail lifetime the scheduler walk (06) would have to model. ldh-check follows the grammar: it gives facts only to owner-level handlers (`crates/ldh-check/src/effects/body.rs`), and a test pins the refusal (`crates/ldh-check/tests/effects_fixes.rs`).

### 30. The frozen numeric vectors use the superseded 127 sine table (found 2026-11-09, leaf pwu13p; number provisional)

04 ▸ 6 rules the `SIN` table `round(256·sin)` (rulings ▸ Tenth round 2), and `ldh-tables` ships that table as `SIN`. But `fixtures/traces/numeric/vectors.jsonl` was frozen from `spikes/s2/num.py`, whose `rom/num` still builds the draft's `trunc(round(127·sin)·256/127)` (`spikes/s2/ldh_num.py` ▸ `SINFX`, which says so). The two tables differ in 128 of 256 entries, and under the design's table 4 of the 15 `sin` vectors and 5 of the 36 `aim` vectors would change (`python3 -I -B` over `ldh_num.SIN256FX`, a scratch check). The vectors were not edited: `crates/ldh-tables/tests/vectors.rs` builds the draft table in test code and runs the shared index, angle and product code over it (`SinTable::new`), so every vector still passes, but no ROM-agreed vector yet proves the design's table. Options: (a) rebuild `rom/num` with the 256 table, re-run `num.py` against the ROM, re-freeze, and drop the draft table from the test; (b) keep the draft-table test as it is and prove the 256 table only when the backend's `sin` meets the oracle in stage 4. **Recommendation: (a)**: it is a two-line change to `num.py`'s table emission and one gbcli run, and it puts the ruled table under a ROM-agreed fixture before the interpreter depends on it.

### 31. The trace record: 06, trace.md and the frozen files disagree (found 2026-11-09, leaf 7GFMLH; number provisional)

`crates/ldh-ir`'s `TraceRecord` follows the frozen files, which every case round-trips byte for byte; 06 ▸ Trace format and `spikes/s2/trace.md` ▸ Record each differ from them:

- **`display`** is in 06's record always; the files carry it only for the platformer, whose program declares a write queue (`interp.py` emits it when `prog["display"]` is set), and trace.md's record does not list it. ldh-ir makes it optional.
- **`scene_fields`** (trace.md, the files) and **`maps`** (the files, for listed `ram`-map cells; trace.md ▸ Layout file) are not in 06's record.
- **`wrote`**, the tick's write log as `[path, statement]` pairs, is in the platformer files' every record; 06 says the write log "is part of the divergence report, not of each tick's record".
- **`at`** is `{owner: {trail: statement}}` in the files and trace.md; 06 writes `at:{owner, statement}`.
- **`measured`** is `{lag, tear_unallowed, lcd_off}` in 06; trace.md still lists `tear` there, which Revision 3 moved to `display`. Every file has `measured: null`, so ldh-ir follows 06.
- An actor field holding an actor reference: `interp.py` writes null (its `enc`), no frozen file has one, and neither document says how a reference is traced. ldh-ir types fields as integers only.

**Recommendation:** amend 06's record to the files' shape: `scene_fields`, an optional `maps` of traced cells, `at` keyed by owner then trail, `display` present whenever the program has a write queue, and `wrote` as an optional, never-compared part of the record that the interpreter fills, since it costs the interpreter nothing and the oracle's report reads it; correct trace.md's `measured`; and trace an actor reference as its slot and generation, `{"slot": s, "gen": g}` or null for `none`, when the first program with a reference field is traced (stage 3's programs leaf will meet it if any S2 program has one).

### 32. Which type `a +| b` saturates in when the operands' types differ (found 2026-11-09, leaf pwu13p; number provisional)

04 ▸ 6 says `+|` and `-|` saturate "at the type's bounds" without saying which type for a binary `a +| b` of two types; `+|=` is clear (the target's, by compound assignment). `spikes/s2/num.py` runs `+|` in the left operand's type; ldh-check types `a +| b` by the common type (`crates/ldh-check/src/ty.rs` ▸ `arith`). `ldh_tables::saturating` takes two values of one type and refuses a mixed pair, so the caller must choose. Options: (a) the common type, as every other binary operator; (b) the left operand's type, as the spike did. **Recommendation: (a)**, which is what the checker already reports as the result type; the interpreter then converts both operands to it and calls `saturating`.

### 33. What 05's line-breaking table leaves to the wrapper (found 2026-11-09, leaf pwu13p; number provisional)

05 ▸ Text and font ▸ Line breaking fully specifies the classes, and `ldh_tables::break_class` implements them; it does not fully specify how classes combine into break opportunities, which the interpreter, the compiler and the ROM's `std` wrapper must agree on to the character. Unstated: (i) whether a CJK character next to an `other` one (`日本Game`) is a break; (ii) an `opening` character followed by a space (`( word`): the space is a break, but taking it leaves the opening character at the line's end; (iii) a dash followed by a closing character (`—.`); (iv) where a word wider than the box breaks (08's L-WORD-WIDER-THAN-BOX says "at the box's edge", by glyph or by tile); (v) U+3000, the ideographic space, which is `other` by the table although it is a space. **Recommendation:** add a pair table to 05 (UAX #14's style: for each class pair, break, no break, or break only when the line is full), with (i) a break, (ii) no break after an opening character even at a space, (iii) no break, (iv) at the last glyph that fits, (v) U+3000 in `space`; `ldh-tables` then gains the pair function beside the classes.

### 34. `rng NAME seeded 0` never changes (found 2026-11-09, leaf pwu13p; number provisional)

The xorshift `rand` (04 ▸ 6, as drafted) maps state 0 to 0, so a stream seeded 0 returns `a` on every call. Nothing refuses the seed today. Options: (a) D-LITERAL-RANGE on `seeded 0` (the seed is a literal), (b) define seed 0 as some fixed nonzero state, (c) leave it. **Recommendation: (a)**: one check, and the remedy names any other seed.
