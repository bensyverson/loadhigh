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

> **Since the ruling (2026-11-09, leaf `4iXlod`):** (b) is in 03 ▸ Parameters (Revision 17) and 08's D-EXCLUSIVITY row, and no longer marked provisional in `crates/ldh-check/src/exclusivity.rs`.

### 18. Catalog templates that hold one of 08's wordings (found 2026-11-09, leaf YMuyXe) — ruled 2026-11-09

> **Ruled:** as recommended (Twenty-fourth round 1). Applying it is leaf `4iXlod`, question 19 leaf `MtMvWz` ([rulings](../2026-11-07-rulings-design-review.md) ▸ Twenty-fourth round).

Three codes have a second wording in 08 that the catalog's one template cannot print. D-NARROWING says `… to {to} field {field}`, but the place may be a `var` or a local (S6's 06 renders `to u8 var hp`); D-EXCLUSIVITY's Revision 5 wording (`self is written by animate, and self.body is passed beside it`) has no template, so ldh-check fills the first and replaces the message; D-UNKNOWN-NAME always prints `; nearest: …`, with nothing to say when no name is near (ldh-check prints `none`). **Recommendation:** give D-NARROWING a `{what}` hole (`field`, `var`, `local`), let a catalog row carry a second template for an "also" wording, and make D-UNKNOWN-NAME's nearest clause optional.

> **Since the ruling (2026-11-09, leaf `4iXlod`):** applied in 08 (Revision 17) and `crates/ldh-diag`: D-NARROWING takes `{what}` (`field`, `var`, `local`, and `let` for a top-level constant); a row may carry a second message template with its own example arguments, sharing the remedy (`Code::also_template`, `Diagnostic::from_catalog_also`), held to 08's "also" wording by `catalog_matches_08.rs`; D-EXCLUSIVITY's written-actor wording and D-UNKNOWN-NAME without a nearest name (`hurt is not declared`) are the two such rows. ldh-check no longer replaces a message or prints `nearest: none`.

### 19. Names the S4 corpus invents at its gaps (found 2026-11-09, leaf YMuyXe) — ruled 2026-11-09

> **Ruled:** the invented names are clues to what `std` should hold, or to a gap in the help and documentation; each is decided on its merits, not added wholesale (Twenty-fourth round 2). Until then they stay provisional built-ins. Applying it is leaf `4iXlod`, question 19 leaf `MtMvWz` ([rulings](../2026-11-07-rulings-design-review.md) ▸ Twenty-fourth round).

The corpus is to check clean, but at marked gaps it uses names no part declares: `use_raster` (G51), `scx_on_line` and `stat.mode3_writes` (G49), `set_bgp` (G4), `rotate` and `angle_between` (G43). **Recommendation:** rule each gap (a `std` declaration, or a corpus edit to the ruled form); until then ldh-check accepts these six as built-ins, marked provisional in `crates/ldh-check/src/builtins.rs`, so D-UNKNOWN-NAME stays on for every other name.

### 20. The type of `sign` (found 2026-11-09, leaf YMuyXe) — ruled 2026-11-09

> **Ruled:** as recommended, `i8` (Twenty-fourth round 1). Applying it is leaf `4iXlod`, question 19 leaf `MtMvWz` ([rulings](../2026-11-07-rulings-design-review.md) ▸ Twenty-fourth round).

05 lists `sign` and 01 uses it (`vx += sign(vx)`), but no part gives its result type. `spikes/s4/scroller.ldh:185` writes `sign(dx) * 0.5` with an `i16` `dx`: if `sign` keeps its operand's type that is D-MIXED-WIDTH (04 ▸ 6: an `i16` with `fx`). **Recommendation: `sign` returns `i8`** (its values are −1, 0 and 1), which mixes exactly with `fx` and `px`. ldh-check does this, provisional.

> **Since the ruling (2026-11-09, leaf `4iXlod`):** in 04 §6 (Revision 16), and no longer marked provisional in `crates/ldh-check/src/builtins.rs`.

### 21. No code for a plain type mismatch (found 2026-11-09, leaf YMuyXe) — ruled 2026-11-09

> **Ruled:** as recommended, with a fix offered wherever the conversion is evident (Twenty-fourth round 3). Applying it is leaf `4iXlod`, question 19 leaf `MtMvWz` ([rulings](../2026-11-07-rulings-design-review.md) ▸ Twenty-fourth round).

03 ▸ Asset handles names D-TYPE-MISMATCH (a tile kind of another tileset), and 08 has no such row; nor does 08 have any code for `true` into a `u8`, a `Stats` into a `Cell`, or a wrong argument type. ldh-check therefore reports none of these. **Recommendation:** add D-TYPE-MISMATCH to 08, `expected {want} in {place}, found {got} ({expr})`, remedy `convert it (as), or change the declaration`.

> **Since the ruling (2026-11-09, leaf `4iXlod`):** in 08 (Revision 17) and the `ldh-diag` catalog, `fixable` when the conversion is exact. ldh-check (`src/mismatch.rs`, `src/args.rs`) reports it on `let`/`var` with a written type, `=` assignments, field defaults, call arguments to a declared callable, record constructions and spawn arguments, by label or else by position. It compares kinds of type only: numbers among themselves stay D-NARROWING's and D-MIXED-WIDTH's, an optional where a reference is wanted stays D-OPTIONAL-UNCHECKED's, and Unknown never mismatches. The fix writes `e as u8` for a `bool` into an integer, the one exact `as` (04 §6); every widening is already implicit in an assignment, so no widening site needs one. An integer into an enum, which `as` checks at run time, gets the remedy alone (08 ▸ Style guide 5). Tests: `crates/ldh-check/tests/twenty_fourth_round.rs`.

### 22. Which single names a `let` pattern resolves before binding (found 2026-11-09, leaf YMuyXe) — ruled 2026-11-09

> **Ruled, then revised the same day:** members and variants are written Swift-style, `.down` in a typed context or `Dir.down`, and a bare name in a pattern always binds (Twenty-fifth round 1, replacing Twenty-fourth round 4's "binding an enum member's name is an error"). `let down = …` is legal again. Applying it is leaf `4iXlod`, question 19 leaf `MtMvWz` ([rulings](../2026-11-07-rulings-design-review.md) ▸ Twenty-fourth round).

03 ▸ Unions: "a single name in a pattern resolves to a variant in scope before it is taken as a new binder", and 03 ▸ Enums writes members qualified "except as `match` patterns". The corpus binds `let down = try_move(&p, 0, 1)` (`round3-blocks.ldh:75`), `let up = …` and `let fled = …` (`rpg.ldh`), where `down`, `up` (Dir) and `fled` (Outcome) are enum members. **Recommendation:** a single name resolves to a union variant in every pattern, and to an enum member only in a `match` arm; elsewhere it binds. ldh-check does this.

> **Since the ruling (2026-11-09, leaf `4iXlod`):** the Swift style is applied: 02 (Revision 16), both syntax checkers, 03 ▸ Enums and Unions (Revision 17), and ldh-check (`src/implicit.rs`, `src/patterns.rs`), where `.member` is typed only against the expected type in hand (03 ▸ Inference, rule 2) and `let d = .down` is D-ANNOTATION-NEEDED, fixable to `let d: Dir = .down` when one type declares the member. The corpus's `let down`, `let up` and `let fled` stay as written. Three cases the ruling left open are questions 35–37.

### 23. D-SINGLE-KIND-UNGUARDED in tests and top-level callables (found 2026-11-09, leaf YMuyXe) — ruled 2026-11-09

> **Ruled:** as recommended (Twenty-fourth round 1). Applying it is leaf `4iXlod`, question 19 leaf `MtMvWz` ([rulings](../2026-11-07-rulings-design-review.md) ▸ Twenty-fourth round).

The rule asks for "a dominating `spawn K` in the same owner or a guard on `K.alive`". A `test` is not an owner (Pong's P3 reads `Ball.pos.x` after `tick 2`), and a top-level `proc` runs in its callers' owners. **Recommendation:** a test is exempt (the key script makes the spawn); a top-level callable must guard or spawn within its own body, which shmup's `fire_aimed` does with `if !Ship.alive { return }`, an early exit that ldh-check counts as a guard for the rest of the block, as it counts `K.alive && …` for the right operand. ldh-check does both, provisional.

> **Since the ruling (2026-11-09, leaf `4iXlod`):** in 03 ▸ Single kinds (Revision 17); ldh-check carried no provisional mark for it in code.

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

### 30. The frozen numeric vectors use the superseded 127 sine table (found 2026-11-09, leaf pwu13p) — ruled 2026-11-09 and applied (rulings ▸ Twenty-eighth round 7 and 9)

04 ▸ 6 rules the `SIN` table `round(256·sin)` (rulings ▸ Tenth round 2), and `ldh-tables` ships that table as `SIN`. But `fixtures/traces/numeric/vectors.jsonl` was frozen from `spikes/s2/num.py`, whose `rom/num` still builds the draft's `trunc(round(127·sin)·256/127)` (`spikes/s2/ldh_num.py` ▸ `SINFX`, which says so). The two tables differ in 128 of 256 entries, and under the design's table 4 of the 15 `sin` vectors and 5 of the 36 `aim` vectors would change (`python3 -I -B` over `ldh_num.SIN256FX`, a scratch check). The vectors were not edited: `crates/ldh-tables/tests/vectors.rs` builds the draft table in test code and runs the shared index, angle and product code over it (`SinTable::new`), so every vector still passes, but no ROM-agreed vector yet proves the design's table. Options: (a) rebuild `rom/num` with the 256 table, re-run `num.py` against the ROM, re-freeze, and drop the draft table from the test; (b) keep the draft-table test as it is and prove the 256 table only when the backend's `sin` meets the oracle in stage 4. **Recommendation: (a)**: it is a two-line change to `num.py`'s table emission and one gbcli run, and it puts the ruled table under a ROM-agreed fixture before the interpreter depends on it.

> **Ruled:** (a) ([rulings](../2026-11-07-rulings-design-review.md) ▸ Twenty-eighth round 7). **Applied (2026-11-09, leaf `jTjxSP`):** `rom/num` builds the 256 table, the numeric vectors were re-frozen against the ROM (4 `sin` and 5 `aim` vectors changed), and `crates/ldh-tables/tests/vectors.rs` proves `SIN` with the draft table gone (integrated as 5959fb6); `fixtures/README.md` and `spikes/s2/r15.py` no longer call the 127 table what the ROM builds.

### 31. The trace record: 06, trace.md and the frozen files disagree (found 2026-11-09, leaf 7GFMLH) — ruled 2026-11-09 and applied (rulings ▸ Twenty-eighth round 7 and 9)

`crates/ldh-ir`'s `TraceRecord` follows the frozen files, which every case round-trips byte for byte; 06 ▸ Trace format and `spikes/s2/trace.md` ▸ Record each differ from them:

- **`display`** is in 06's record always; the files carry it only for the platformer, whose program declares a write queue (`interp.py` emits it when `prog["display"]` is set), and trace.md's record does not list it. ldh-ir makes it optional.
- **`scene_fields`** (trace.md, the files) and **`maps`** (the files, for listed `ram`-map cells; trace.md ▸ Layout file) are not in 06's record.
- **`wrote`**, the tick's write log as `[path, statement]` pairs, is in the platformer files' every record; 06 says the write log "is part of the divergence report, not of each tick's record".
- **`at`** is `{owner: {trail: statement}}` in the files and trace.md; 06 writes `at:{owner, statement}`.
- **`measured`** is `{lag, tear_unallowed, lcd_off}` in 06; trace.md still lists `tear` there, which Revision 3 moved to `display`. Every file has `measured: null`, so ldh-ir follows 06.
- An actor field holding an actor reference: `interp.py` writes null (its `enc`), no frozen file has one, and neither document says how a reference is traced. ldh-ir types fields as integers only.

**Recommendation:** amend 06's record to the files' shape: `scene_fields`, an optional `maps` of traced cells, `at` keyed by owner then trail, `display` present whenever the program has a write queue, and `wrote` as an optional, never-compared part of the record that the interpreter fills, since it costs the interpreter nothing and the oracle's report reads it; correct trace.md's `measured`; and trace an actor reference as its slot and generation, `{"slot": s, "gen": g}` or null for `none`, when the first program with a reference field is traced (stage 3's programs leaf will meet it if any S2 program has one).

> **Ruled:** as recommended ([rulings](../2026-11-07-rulings-design-review.md) ▸ Twenty-eighth round 9). **Applied (2026-11-09, leaf `jTjxSP`):** 06's trace record is the frozen files' shape (06 Revision 14), and trace.md's `measured` is corrected.

### 32. Which type `a +| b` saturates in when the operands' types differ (found 2026-11-09, leaf pwu13p) — ruled 2026-11-09 and applied (rulings ▸ Twenty-eighth round 7 and 9)

04 ▸ 6 says `+|` and `-|` saturate "at the type's bounds" without saying which type for a binary `a +| b` of two types; `+|=` is clear (the target's, by compound assignment). `spikes/s2/num.py` runs `+|` in the left operand's type; ldh-check types `a +| b` by the common type (`crates/ldh-check/src/ty.rs` ▸ `arith`). `ldh_tables::saturating` takes two values of one type and refuses a mixed pair, so the caller must choose. Options: (a) the common type, as every other binary operator; (b) the left operand's type, as the spike did. **Recommendation: (a)**, which is what the checker already reports as the result type; the interpreter then converts both operands to it and calls `saturating`.

> **Confirmed (2026-11-09, [rulings](../2026-11-07-rulings-design-review.md) ▸ Twenty-ninth round 12):** the saturating operators never widen; `u8 -| u8` is `u8` and `u16 -| u16` is `u16`.

### 33. What 05's line-breaking table leaves to the wrapper (found 2026-11-09, leaf pwu13p) — ruled 2026-11-09 and applied (rulings ▸ Twenty-eighth round 7 and 9)

05 ▸ Text and font ▸ Line breaking fully specifies the classes, and `ldh_tables::break_class` implements them; it does not fully specify how classes combine into break opportunities, which the interpreter, the compiler and the ROM's `std` wrapper must agree on to the character. Unstated: (i) whether a CJK character next to an `other` one (`日本Game`) is a break; (ii) an `opening` character followed by a space (`( word`): the space is a break, but taking it leaves the opening character at the line's end; (iii) a dash followed by a closing character (`—.`); (iv) where a word wider than the box breaks (08's L-WORD-WIDER-THAN-BOX says "at the box's edge", by glyph or by tile); (v) U+3000, the ideographic space, which is `other` by the table although it is a space. **Recommendation:** add a pair table to 05 (UAX #14's style: for each class pair, break, no break, or break only when the line is full), with (i) a break, (ii) no break after an opening character even at a space, (iii) no break, (iv) at the last glyph that fits, (v) U+3000 in `space`; `ldh-tables` then gains the pair function beside the classes.

> **Ruled:** as recommended ([rulings](../2026-11-07-rulings-design-review.md) ▸ Twenty-eighth round 7). **Applied (2026-11-09, leaf `jTjxSP`):** the pair table, the space rule, the over-wide word and U+3000 in `space` are in 05 (Revision 13); `ldh-tables` has the pair function (`break_allowed`, `wrap.rs`) with every cell tested; 08's L-WORD-WIDER-THAN-BOX breaks after the last glyph that fits.

### 34. `rng NAME seeded 0` never changes (found 2026-11-09, leaf pwu13p) — ruled 2026-11-09 and applied (rulings ▸ Twenty-eighth round 7)

The xorshift `rand` (04 ▸ 6, as drafted) maps state 0 to 0, so a stream seeded 0 returns `a` on every call. Nothing refuses the seed today. Options: (a) D-LITERAL-RANGE on `seeded 0` (the seed is a literal), (b) define seed 0 as some fixed nonzero state, (c) leave it. **Recommendation: (a)**: one check, and the remedy names any other seed.

> **Ruled:** an error ([rulings](../2026-11-07-rulings-design-review.md) ▸ Twenty-eighth round 7). **Applied (2026-11-09, leaf `jTjxSP`):** its own code, D-RNG-SEED-ZERO, at the seed, not D-LITERAL-RANGE, whose wording and remedy name a type's maximum (04 Revision 20, 08 Revision 21); `ldh_tables::RandStream::new(0)` is `Err(ZeroSeed)`. The S4 corpus's two `rng bag seeded 0` (`blocks.ldh`, `round3-blocks.ldh`, and their copies in `fixtures/parse/s4/`) became `seeded 1`.

### 35. How `is` and `as` name a variant once a bare name never does (found 2026-11-09, leaf 4iXlod) — ruled 2026-11-09

Rulings ▸ Twenty-fifth round 1 says "a bare name is always a name … it never resolves to a member or variant", and names the places a member is written with a dot: assignments, comparisons, arguments, returns, `match` subjects and patterns. It does not name `x is Fire` (03 ▸ Unions), whose grammar took a bare `IDENT`, or `x as Fight`, a checked narrowing to a variant written where a type goes. Options for `is`: (a) **`x is .Fire` or `x is Action.Fire`, and a bare `x is Fire` does not parse**: one spelling of a variant everywhere; (b) keep `x is Fire`, since only a variant can follow `is`; (c) accept all three. For `as`: (a) `x as Action.Fight`, a path where a type goes, as today's grammar already parses; (b) `x as .Fight`, which would need a new type form. **Recommendation: (a) for both.** Both syntax checkers do (a) for `is`, provisional (`scripts/ldh.lark` ▸ `cmp_expr`; `crates/ldh-syntax/src/parser/exprs.rs`); `as` needs no grammar change, and ldh-check does not type a cast to a variant yet. 03 ▸ Unions is written to (a). The S4 corpus's two `a is Back` became `a is .Back`.

> **Ruled:** (a), with a fix: `x is Fire` is an error fixable to `x is .Fire` ([rulings](../2026-11-07-rulings-design-review.md) ▸ Twenty-eighth round 1). **Applied (2026-11-09, leaf `rYEXec`):** the code is D-BARE-MEMBER, in its second wording, `Fire after is names a variant, written .Fire`, given at the name by both syntax checkers, which read it as `.Fire` so the rest parses (02, 08 Revision 19); ldh-check then checks the variant against the operand's type (03 ▸ Unions). No mark is provisional any more.

### 36. Where a leading dot starts an implicit member (found 2026-11-09, leaf 4iXlod) — ruled 2026-11-09

With `.down` an expression, a `.` after an expression that may take one is ambiguous: `await dialog.show()` reads either as a field access on `dialog` written as a name (D-KEYWORD-AS-NAME, ruled in the Twenty-third round 2 and pinned by tests) or as the `dialog` wait form showing the implicit member `.show()`, and `b .c` either as a field access or as a name followed by a member. Options: (a) **whitespace decides, as in Swift: a `.` that touches, with no space, a name, a literal, `)` or `]` before it is a field access, and any other `.` starts an implicit member**; (b) the grammar decides alone, so `await dialog.show()` shows a dialog of `.show()`, and its D-KEYWORD-AS-NAME is lost; (c) forbid an implicit member right after a keyword. **Recommendation: (a)**: it keeps the Twenty-third round's named error, needs no lookahead, and matches how every program in the corpus already writes a field access. Both checkers do (a), provisional: the Lark postlexer retags such a `.` as `LDOT` (`scripts/ldh_grammar_check.py` ▸ `_touches_operand`), and ldh-syntax checks the same at the parse (`Parser::dot_touches_operand`); 02 ▸ Notes says so (Revision 16).

> **Ruled:** (a), with the review of 43d5326's two additions: a reserved word never ends an operand, so `return.up` returns `.up`, and `...` is a named error suggesting `..=` ([rulings](../2026-11-07-rulings-design-review.md) ▸ Twenty-eighth round 5). **Applied (2026-11-09, leaf `uqoIRB`):** both checkers share the definition (a contextual keyword is a name where a `.` touches it, so `await dialog.show()` keeps its D-KEYWORD-AS-NAME), and `...` is D-RANGE-SPELLING, fixable to `..=` (02, 08 Revision 19). No mark is provisional any more.

### 37. A bare name written for a member of the matched type (found 2026-11-09, leaf 4iXlod) — ruled 2026-11-09

Under the Twenty-fifth round a bare name in a pattern always binds. An author who writes edition 3's spelling, `match a { Fire => …, Heal(t) => … }`, then gets a binder named `Fire` that catches every value, so every later arm is dead and no diagnostic says why; `Heal(t)` is no binder at all and named nothing. The S6 primer taught that spelling until edition 4, so agents trained on it will write it. Options: (a) **a new error, D-BARE-MEMBER, fixable to `.Fire`, where a bare name in a pattern names a member or variant of the matched value's own type, and where a bare name in an expression names no declaration and is a member of the expected type** (`let x: Action = Run`); (b) a lint, which still compiles the dead arms; (c) nothing, the earlier ruling's stance. **Recommendation: (a)**: it is the matched value's own type, so it is not the action at a distance the Twenty-fifth round removed (a binder `let down = try_move()` is still legal while `Dir` is in scope), and the fix is mechanical. ldh-check does (a), provisional (`crates/ldh-check/src/patterns.rs`, `src/implicit.rs`), with the row in 08 (Revision 17) and the `ldh-diag` catalog; an arm so flagged still counts for its member, so the slip reports once. Where the subject's type is Unknown, nothing is reported.

> **Ruled:** (a) ([rulings](../2026-11-07-rulings-design-review.md) ▸ Twenty-eighth round 4), read with the note under it: "in a pattern" means a `match` arm or a sub-pattern of a variant pattern. **Applied (2026-11-09, leaf `uqoIRB`):** the review of 43d5326 found the code firing on a single name at the root of a `let`, `if let` or `for` pattern, which can only bind, with a fix that made a refutable `let` (question 39); it no longer does (03, 08 Revision 19). No mark is provisional any more.

### 38. A by-value argument and the global it came from (found 2026-11-09, leaf 4VRbdv) — ruled 2026-11-09, option (b), and applied (rulings ▸ Twenty-eighth round 8)

03 ▸ Parameters says values, records, arrays and rings are passed "read-only, without copying". If no copy is made, a callee that writes the global its by-value argument came from (`proc p(r: Stats) { stats.hp = 0; … r.hp … }` called as `p(stats)`) reads the new value through `r`, and exclusivity (D-EXCLUSIVITY) covers `inout` arguments only. `spikes/s2/interp.py` copies a by-value argument, so the frozen traces follow copy semantics, and the effect facts (`crates/ldh-check/src/effects/storage.rs` ▸ `param_root`) treat a by-value parameter as a local the body owns. Options: (a) the meaning is a copy, and "without copying" is the compiler's optimization where it can prove no such write (03 reworded); (b) the meaning is a reference, and the checker refuses a call that passes a place the callee writes (exclusivity extended to by-value arguments); (c) as (a), with the checker warning where the copy cannot be elided. **Recommendation: (b)**: it keeps the cheap lowering 03 promises on a CPU where copying a record costs cycles, the effect facts already know what each callee writes, and the refusal is the rule `inout` already has. Until ruled, the interpreter and the facts follow copy semantics, which agree with (b) on every program (b) accepts.

> **Ruled:** (b) ([rulings](../2026-11-07-rulings-design-review.md) ▸ Twenty-eighth round 8). **Applied (2026-11-09, leaf `jTjxSP`):** D-EXCLUSIVITY in its second wording, at the call, from the callee's closed effect facts (`crates/ldh-check/src/effects/by_value.rs`); a place is named by its variable or field, so the refusal is conservative within a record or across actors of a kind (03 Revision 21, 08 Revision 21). It fires on nothing in the S4 corpus or `fixtures/programs`. The effect facts still read a by-value parameter as a local (`storage.rs` ▸ `param_root`), which is sound now that nothing may write it during the call. 03's promise that an `inout` or actor argument may not overlap a global or field the callee reads or writes is not checked yet (`p(&stats)` where `p` writes `stats` is accepted).

### 39. A refutable pattern in a `let` with no `else` (found 2026-11-09, leaf uqoIRB) — ruled

02 and 03 give `let … else` for a pattern that may fail (`let b = spawn Ball() else { … }`, `let (a, b) = history.pop() else { return }`), but say nothing of a refutable pattern with no `else`: `let .right = turn(d)`, `let .Heal(t) = a`, `let 3 = n`. Both syntax checkers accept them, and ldh-check binds what they bind and reports nothing, so the statement's meaning when the value does not match is undefined. The review of 43d5326 met it as D-BARE-MEMBER's fix on a `let` binder (since withdrawn). Options: (a) **an error, a new code D-LET-REFUTABLE: `let .right = turn(d) may not match; a let pattern without else must match every value`, remedy `add else { … }, or use if let`**, not fixable, since what to do on a mismatch is the author's; (b) the interpreter traps on a mismatch, as `as` does, and the ROM is unchecked; (c) the grammar refuses a member, variant or literal pattern in a `let` without `else`. **Recommendation: (a)**: it is the rule Rust and Swift have, it is decided by the pattern's shape and the matched type alone (a single name, `_` or a tuple of those is irrefutable; a member pattern of a one-member enum would be too, and need not be special-cased), and (c) would split one pattern grammar in two. Nothing implements it yet.

> **Ruled:** (a), D-LET-REFUTABLE ([rulings](../2026-11-07-rulings-design-review.md) ▸ Twenty-ninth round 8). Applied (2026-11-09, leaf CzoTo8).

### 40. An implicit member in a table cell (found 2026-11-09, leaf uqoIRB) — ruled

A table row's cells (`ldh.lark` ▸ `cell`) are literals, signed numbers, paths and parenthesized cells; a leading `.` is not among them, so `SLIME: 12 .up` is a syntax error in both checkers, and a column of an enum type must be written qualified, `Dir.up`. No ruling lists a table row among the places an expected type comes from (rulings ▸ Twenty-fifth round 1 names assignments, comparisons, arguments, returns, `match` subjects and patterns), though the column's type is declared in the record the table names. Options: (a) **a cell may be `.member`, typed by its column's field in the table's record**, so `foes: Stats (hp, facing)` takes `SLIME: 12 .left`; (b) keep cells qualified, and add D-SYNTAX's remedy a hint to write `Dir.up`. **Recommendation: (a)**: a row is a construction with its labels written once in the header, so it is the same context as `Stats(hp: 12, facing: .left)`, which already takes the member, and the cost is one alternative in `cell` (`LDOT IDENT`) and one expected type per column in ldh-check. A `.` before a cell must then touch nothing (open question 36), so `SLIME: 12 .left` and `SLIME: 12.left` differ, as everywhere else.

> **Ruled:** (a): a cell may be `.member`, typed by its column's field ([rulings](../2026-11-07-rulings-design-review.md) ▸ Twenty-ninth round 1). Applied (2026-11-09, leaf CzoTo8).

### 41. `class`, and whether spelling slips get one code (found 2026-11-09, leaf Yu2nQ0) — ruled

Rulings ▸ Twenty-eighth round 10 made `struct` a recognized slip (D-RECORD-SPELLING). `class` has no LoadHigh meaning either; an agent from Swift, Kotlin or C# may write `class Hero { … }` for what LoadHigh calls an `actor` (an identity with fields and behavior) or a `record` (plain fields), and today it is D-SYNTAX at the next token. 08 gives each slip its own code (D-CONST-SPELLING, D-LOGIC-SPELLING, D-COND-SPELLING, D-RECORD-SPELLING, D-RANGE-SPELLING) and does not group them. Options: (a) **D-CLASS-SPELLING at `class` then a name at an item's start, not fixable, `class is not a declaration in LoadHigh`, remedy `write actor Hero 16x16 for a sprite with behavior, or record Hero for plain fields`**: the right word depends on what the author meant, so no fix; (b) one code for every foreign declaration word, D-DECL-SPELLING, with the fix only where one word fits (`const`, `struct`); (c) nothing until an agent is seen to write it. **Recommendation: (a)** when the example-games test or S6's successor shows an agent writing `class`; until then (c), since no S6 subject wrote it (`grep -rliw class spikes/s6` finds no file, 2026-11-09) and an unfixable code adds little over D-SYNTAX's position. (b) would rename a code agents have already met.

> **Ruled:** (c): `class` waits; `actor` and a class are not as close as `record` and `struct` ([rulings](../2026-11-07-rulings-design-review.md) ▸ Twenty-ninth round 2).

### 45. 05's platformer bodies name a parameter `pos`, a built-in name (found 2026-11-09, leaf l3pgqW) — ruled

02 ▸ Notes lists `pos` among the built-in names "the checker refuses to shadow (D-SHADOWS-BUILTIN)", with no exception. 05 ▸ std.platformer ▸ The bodies takes a parameter `pos: v2` in eight callables (`step`, `move_x`, `move_y`, `touch`, `box_left`, `box_right`, `box_top`, `box_bottom`), so the kernel as 05 writes it fails `ldh check` with eight D-SHADOWS-BUILTIN (`crates/ldh-std/std/platformer.ldh`, pinned by `crates/ldh-std/tests/check.rs`). Renamed, it checks clean. In a top-level `fn` or `proc` no owner is in scope, so `pos`, like `frame`, `flip`, `pal`, `visible` and `self`, names nothing there for the parameter to hide. Options: (a) rename the parameter in 05 (`at` is contextual, so say `p` or `where`); (b) **D-SHADOWS-BUILTIN applies to the owner's own built-ins (`self pos frame flip pal visible`) only inside an actor, and to the global ones (`camera held pressed released it line ticks`) everywhere**, so a top-level callable may take a `pos`; (c) keep both and exempt std sources. **Recommendation: (b)**: `pos: v2` is the parameter every movement helper wants, agents will write it in their own procs as 05 does, and the rule's purpose, not hiding a name the code could otherwise reach, holds. Leaf `QOglyj` (the rule misses parameters elsewhere) should follow the ruling.

> **Ruled:** (b), with no diagnostic (not a warning) outside an actor ([rulings](../2026-11-07-rulings-design-review.md) ▸ Twenty-ninth round 10). **Applied (2026-11-09, fifteenth session, on the main thread):** `builtins.rs` ▸ `GLOBAL_GUARDED` and `OWNER_GUARDED`, `check.rs` ▸ `guards`; a top-level `var`/`let` named like a global built-in is refused too; std.platformer now checks clean (`crates/ldh-std/tests/check.rs`). Fields named like a built-in stay leaf `QOglyj`'s.
### 46. The type of `rand(a, b)` (found 2026-11-09, leaf l3pgqW) — ruled

04 ▸ 6 takes `rand` "as drafted", and the draft defines its value (`a + next() mod (b − a + 1)`) but no part gives its argument or result type; ldh-check types it Unknown (`crates/ldh-check/src/builtins.rs` ▸ `call_type`). Pong writes `let r = rand(0, 1)` and then `r == 0`; `spikes/s2/interp.py` converts both bounds to `i16` and returns an `i16`, so the frozen Pong traces follow that, though only the stream's state is traced. Options: (a) **the common type of `a` and `b` by 04 ▸ 6, as `min`, `max` and `clamp` take (question 47), with two integer literals giving `i16`**; (b) always `i16`; (c) always the type of `a`. **Recommendation: (a)**: `rand(0, len)` with a `u8` `len` stays `u8`, and the literal case agrees with the traces.

> **Ruled:** a variant of (a): `rand` types as a literal does, taking the expected type when there is one (a bound out of range being D-LITERAL-RANGE), else the bounds' common type, with two bare literals giving `u8` ([rulings](../2026-11-07-rulings-design-review.md) ▸ Twenty-ninth round 11). **Partly applied (2026-11-09, leaf `epYPmg`):** 04 ▸ 6 states it (Revision 19), and the checker types `rand` with a typed bound by the bounds' common type (`builtins.rs` ▸ `call_type`). **Applied in full (2026-11-09, fifteenth session, on the main thread):** two literal bounds take the expected type through `implicit.rs` ▸ `expecting_inner`, else `u8`, each bound checked against it (`builtins.rs` ▸ `rand_type`; tests in `crates/ldh-check/tests/twenty_ninth_round_effects.rs`).

### 47. The types of `min`, `max`, `clamp` and `abs` (found 2026-11-09, leaf l3pgqW) — ruled

05 ▸ The bodies ▸ Typing notes says S4 found these "unstated (G-8)" and avoids them; question 20 ruled only `sign`. The S2 programs use them: Pong's `clamp(pos.y, 8, 120)` and `abs(vx) < 3`, the platformer's `min(vel.y + 0.25, 4)`. ldh-check gives `min`, `max` and `clamp` the common type of their arguments by 04 ▸ 6 and `abs` its operand's type, provisional (`builtins.rs` ▸ `call_type`); `interp.py` does the same (`minmax`, and `abs` negating in the operand's type). Options: (a) **state those rules in 04 ▸ 6, `clamp(v, lo, hi)` as `min(max(v, lo), hi)`, and `abs` of a signed type's minimum an interpreter-checked overflow, like `as`**; (b) `abs` returns the unsigned type of the same width, which cannot overflow but makes `abs(vx) < 3` mixed-signedness. **Recommendation: (a)**: it is what both executors and the checker already do, so the frozen traces stand.

> **Ruled:** (a) ([rulings](../2026-11-07-rulings-design-review.md) ▸ Twenty-ninth round 3). **Applied (2026-11-09, leaf `epYPmg`):** the rules are in 04 ▸ 6 (Revision 19); the checker already typed them so, and `crates/ldh-check/tests/twenty_ninth_round.rs` pins it.

### 48. When a scene's legend spawns go live, and whether a `ram` map survives a `goto` (found 2026-11-09, leaf l3pgqW) — ruled

04 ▸ 7 says a scene's map is the one it "shows and spawns from", and 05 ▸ Spawn points that in a one-screen map "every point spawns at scene start", but neither says in which tick those actors are first live (04 §3's lifecycle makes a statement's spawn live on the next tick), nor whether re-entering a scene restores a `ram` map's shadow from the map's data. `interp.py` ▸ `start_map` makes both choices, marked SPIKE CHOICE: legend spawns are live in the scene's first tick, and the shadow is rebuilt on every entry. The platformer's frozen traces depend on both: the hero and walkers are live in record 1 (walker 0 already 0.5 px along), and `plat-mash` re-enters Level after GameOver, where interp.py reloads the map's coins while `restart()` resets only the count. S7's ROM agrees, so the choice is already the compiled behavior. Options: (a) **adopt interp.py's choices in 04 ▸ 7: a scene's legend spawns are made by the scene start, before its first tick, and live in it; a `ram` map's shadow is loaded from its data at every scene start**; (b) legend spawns go live on the second tick, as a statement's do; (c) the shadow persists across scenes. **Recommendation: (a)**: it matches the traces and the ROM, and a level that keeps its collected coins across a restart is what `edits N` is for.

> **Ruled:** (a) ([rulings](../2026-11-07-rulings-design-review.md) ▸ Twenty-ninth round 9). Applied in 04 ▸ 7, Revision 18.

### 49. Where the platformer's F1–F8 live (found 2026-11-09, leaf l3pgqW) — ruled

**Ruled 2026-11-10 (rulings ▸ Thirty-fourth round 8: option (a)).** Not yet applied.

05 ▸ std.platformer says "Specs F1–F8 are the kernel's tests, written as `test` blocks in the kernel's module and run by `ldh test --std`". They cannot be: every one names the game's `Hero`, `walkers`, `level`, `coins` or `lives`, and starts `in Level`, so they exist only in a game that uses the kernel. They are now `test` blocks in `fixtures/programs/plat.ldh`, as in `spikes/s4/platformer.ldh`. Options: (a) **F1–F8 are the example platformer's tests (the game `ldh new --kernel platformer` makes, and the fixture); `ldh test --std` runs tests that each std module carries against a small fixture game embedded beside it in `ldh-std`**; (b) a std module may declare a fixture game for its own tests inline; (c) drop `--std`. **Recommendation: (a)**, and 05's sentence corrected to say so; what a std module's own test fixture looks like waits for the first such test.

### 50. The operand and result types of `&`, `|`, `^` and `~` (found 2026-11-09, leaf 0KaqlZ) — ruled

The grammar has the four bitwise operators (`scripts/ldh.lark` ▸ `bit_expr`, `unary`), but 04 ▸ 6, the single definition of every result type, does not mention them, and no part says which operands they take. ldh-check types `& | ^` by the common type of the same- and mixed-signedness rows (`crates/ldh-check/src/ty.rs` ▸ `arith`, `Arith::BitAnd`…), but its fixed-point arms ignore the operator, so `fx & fx` is typed `fx` today; it types `~` on integers only (`src/expr.rs`). Options: (a) **integers only: `& | ^` in the common type by the same- and mixed-signedness rows (`u8 & u8` is `u8`, `u8 | i8` is `i16`, `u32` with a signed type `i32` with W-MIXED-U32), never the widening `-` and `*` rows; `~x` keeps `x`'s type; on `fx`, `px` or `bool` an error**; (b) as (a), and also on `fx`/`px` raw bits (`fx & fx` is `fx`), for sub-pixel masks; (c) both operands of one type, no common type. **Recommendation: (a)**: a mask of a position's raw bits is clearer written `(x as i16) & 7` or with `floor`, `bool` has `&&` and `||`, and (a) is what the checker already does for integers, so only its fixed-point arms change (to D-TYPE-MISMATCH, question 21's code, with no fix). `ldh-tables` implements (a) provisionally (`BinOp::BitAnd`, `BitOr`, `BitXor` through `common` and `binop`, `bit_not`, `ArithError::NotInteger`; tests in `crates/ldh-tables/src/arith.rs` and `src/convert.rs`), and 04 ▸ 6 points here (Revision 17).

> **Ruled:** (a), integers only ([rulings](../2026-11-07-rulings-design-review.md) ▸ Twenty-ninth round 4). **Applied (2026-11-09, leaf `epYPmg`):** 04 ▸ 6 states the rule (Revision 19), and an `fx`, `px` or `bool` operand of `& | ^ ~` is D-TYPE-MISMATCH at that operand, `expected an integer in operand of &, found fx (a)`, with no fix (`crates/ldh-check/src/binary.rs`).

### 55. A manifest whose `target:` this `ldh` does not build (found 2026-11-09, leaf ZBvfeb) — ruled

`ldh check` on a game whose manifest says `target: nes` ends with the CLI error `unknown_target`, exit 4 (`crates/ldh-check/src/check_sources.rs` ▸ `TargetError::UnknownInManifest`; 07 ▸ CLI errors). Nothing in 07 or 08 covers the case; 07 covers only a `--target` flag. It is a mistake in the program, at a position, like any other name the checker does not know. Options: (a) **a diagnostic, say D-TARGET-UNKNOWN, at the manifest's value, exit 1 with the rest of the diagnostics**; (b) keep the CLI error. **Recommendation: (a)**: an agent fixes it by editing the file, which is what a diagnostic with a position is for, and the checker should read the `game` item rather than ignore it.

> **Ruled:** (a): a positioned diagnostic ([rulings](../2026-11-07-rulings-design-review.md) ▸ Twenty-ninth round 5). **Applied (2026-11-09, leaf `epYPmg`):** the checker reads the `game` item: a `target:` this `ldh` does not build is D-UNKNOWN-TARGET in a second wording, `game Demo: nes is not a target this ldh builds`, at the value, exit 1 with the rest (08 Revision 21, with a help code page), and the game is checked for the flag's target or `dmg`. Not the proposed D-TARGET-UNKNOWN: 08 already had D-UNKNOWN-TARGET for a target name a sprite override or `asm` tag misspells, the same mistake, and two codes so named would be confused. The CLI error `unknown_target` is withdrawn (07 Revision 21); a `--target` this `ldh` does not build stays `bad_request`.

### 56. The test statement `sram "file"` beside the flag `--sav` (found 2026-11-09, leaf ZBvfeb) — ruled

07 Revision 19 renamed `run --sram f` to gbcli's `--sav f` (CLI audit row 13). The `test` statement that loads a save is still spelled `sram "file"` (07 ▸ `ldh test`; 02's grammar). Options: (a) **`sav "file"`, one word for one thing across the flag, the statement and gbcli**; (b) keep `sram`, the hardware's name for the memory, and let the flag differ. **Recommendation: (a)**; it is a grammar change in 02 and both syntax checkers, with `sram` as a recognized slip if any taught text has shown it.

> **Ruled:** (a): `sav "file"` ([rulings](../2026-11-07-rulings-design-review.md) ▸ Twenty-ninth round 6). Applied (2026-11-09, leaf CzoTo8): 02 and 07 had taught `sram "file"`, so it is a recognized slip, D-SAV-SPELLING, fixable to `sav`.

### 63. No code for a wrong argument count (found 2026-11-09, leaf 2mxZBI) — ruled

The leaf typing `std` members needed `platformer.solid_at(1, 2, 3, 4)` to be an error, and no code covered a call or construction with too many arguments, or one that binds no argument to a parameter or record field without a default; ldh-check checked no argument count at all, for the program's own callables either. 03 ▸ Records says only "defaults for omitted fields". Options: (a) **a new code, D-ARG-COUNT**, `platformer.solid_at takes 3 arguments; this call passes 4`, with a second wording `platformer.step: nothing is passed for k: Body, declared without a default`, remedy `pass one argument per parameter; one declared with a default may be left out`, not fixable; (b) fold it into D-TYPE-MISMATCH (`expected Body in argument k of step, found nothing`), which bends that code's "found {got} ({expr})" past what it says. A label naming no parameter is the other half of the same slip; it is D-UNKNOWN-NAME under that code's member clause, `platformer.Body.nosuch is not declared`, which needs no ruling. **Recommendation: (a).**

> **Ruled:** (a), D-ARG-COUNT ([rulings](../2026-11-07-rulings-design-review.md) ▸ Thirtieth round 1). Applied in `42de835`.

> **Applied provisionally (2026-11-09, leaf `2mxZBI`), so the leaf's criterion could pass:** 08 Revision 22 and the `ldh-diag` catalog have D-ARG-COUNT; `crates/ldh-check/src/args.rs` ▸ `arg_count` reports it on every call of a declared `fn`, `proc` or `task` and every record construction, the program's own and a std module's (a spawn's arguments have their labels checked, against the kind's fields and the root `Actor`'s, but are not counted, since 03 ▸ Scopes and names resets an actor's fields to their defaults on every spawn). The S4 corpus and `fixtures/programs/` gave none. Ruling (b) instead means renaming the code in 08, the catalog and `crates/ldh-help/tests/golden/codes.txt`.

### 64. The paper scroller calls `platformer.ride`, which std.platformer does not declare (found 2026-11-09, leaf 2mxZBI) — ruled

Since std members are typed (leaf `2mxZBI`), `spikes/s4/scroller.ldh:134`, `if let l2 = l { platformer.ride(&h.pos, l2) }`, is D-UNKNOWN-NAME, `platformer.ride is not declared`: 05 ▸ std.platformer ▸ The bodies (embedded as `crates/ldh-std/std/platformer.ldh`) has no `ride`. S4 accepted it as a proc taking an `inout` field and a distinct `Lift` (S4 finding ▸ scroller, :130 and the table at :204), when std members were untyped. The scroller is a paper game (05 ▸ Coverage), so nothing built needs it yet. Options: (a) **add `ride` to 05's std.platformer when the scroller un-parks**, designed then with its lift protocol, and until then record the diagnostic as a known finding of the corpus; (b) write it into 05 and the embedded source now; (c) change the corpus to carry the lift itself (`h.pos += l2.delta`). **Recommendation: (a)**: the scroller is not built in edition 1, and S4's corpus is a frozen record of what S4 wrote. Until it is ruled, `crates/ldh-check/tests/fixtures.rs` ▸ `S4_FINDINGS` expects exactly this one diagnostic, so the corpus test fails if it changes or another appears.

> **Ruled:** (a) ([rulings](../2026-11-07-rulings-design-review.md) ▸ Thirtieth round 2). Waits on the scroller un-parking; a known finding in the corpus test until then.

### 65. One angle unit, and what replaces `rotate` and `angle_between` (found 2026-11-09, leaf k4N9jX) — withdrawn

> **Withdrawn 2026-11-09, the same session.** This question recommended byte angles and three new built-ins. The unit, `rotated(v: vel2, by: u8)` and `angle_of(v: vel2) -> u8` were already ruled (rulings ▸ Twenty-sixth round 2; `project/2026-11-09-invented-names-triage.md`), which the integrator had not read before filing it. [05-kernel-shmup.md](05-kernel-shmup.md) now uses the ruled built-ins and adds none. What is still owed is that ruling's application to 04 §6, 05 and the corpus (leaf `MtMvWz`).

### 66. Is a task's by-value argument copied at the call? (found 2026-11-09, leaf k4N9jX) — ruled

**Ruled 2026-11-10 (rulings ▸ Thirty-third round 3): as recommended, a task copies; a large by-value record or array to a task is a warning.** Applied 2026-11-10 (leaf `kmLkwh`): 03 Revision 28, 04 Revision 27, 06 Revision 16, 08 Revision 27 (W-TASK-COPIES-ARG); `crates/ldh-check/src/effects/by_value.rs` and `exclusivity.rs` skip a task's by-value arguments, and `task_copy.rs` warns.

Rulings ▸ Twenty-eighth round 8 made a by-value argument a reference for the length of the call, with the aliasing call refused. A task's call spans waits: `await shmup.spiral(ebullets, pos + (12, 28), …)` reads its origin after each wait, and `await shmup.spiral(ebullets, Boss.pos, …)` would hold a place in a slot that can be killed or replaced meanwhile, which is what D-INOUT-IN-TASK exists to prevent.

**Recommendation:** a task copies its by-value arguments into its frame at the call (06 ▸ Frames already nests a task's frame in its caller's); only a `fn` or `proc` borrows. Then ruling 38's refusal applies to procs and fns only, and a pattern keeps the origin it was given.

### 67. Un-park 16-bit positions per kind for the shmup? (found 2026-11-09, leaf k4N9jX) — ruled

**Ruled 2026-11-10 (rulings ▸ Thirty-fourth round 6: measure first).** Not yet applied.

The backlog's "16-bit positions per kind" (2026-11-07) waits on a measured need. S7 measured a collision pair at 58–63 M-cycles at 24 bits and put a 16-bit one at about 40 [I]. The example shmup at its fullest (32 enemy bullets, 8 shots, 8 foes) is estimated at 110% of a frame at 24 bits and 78% at 16 ([05-kernel-shmup.md](05-kernel-shmup.md) ▸ Cost; estimates, ±40%).

**Options:** (a) un-park it, as an opt-in per kind for actors that stay near the screen, designed before the example games are built; (b) leave it, and let the example shmup slow down at its fullest, which the tick model allows; (c) measure first, when the backend can run the kernel. **Recommendation:** (c), then (a) if the measurement agrees: the estimate is too loose to design a language feature on.

### 68. The canvas: a declaration, a handle and pixel built-ins (found 2026-11-09, leaf oEJ1fu) — ruled

**Ruled 2026-11-10 (rulings ▸ Thirty-fourth round 7: as proposed; clip silently, `fill` not `wipe`, an impossible canvas is a compile-time error).** Not yet applied.

Ben chose the drawing app and the canvas service under it (rulings ▸ Twenty-ninth round 13). Its surface is new language, so it is put for a ruling before any part states it: [05-kernel-draw.md](05-kernel-draw.md) holds the whole proposal and the kernel written against it.

**Recommendation:** (1) a top-level item `canvas NAME WxH [saved]`, sides multiples of 8, shown with the existing `blit`; (2) six built-ins, `plot`, `hline`, `vline`, `stamp`, `ink_at`, `extent`, plus `wipe`, with drawing clipped to the canvas and reads outside it a checked precondition; (3) the screen follows by a per-tick trickle of dirty tiles at the static share `speed max` text already uses, or all at once at the end of a `cut`; (4) no undo buffer: undo is `save` and `restore`; (5) the canvas plus the scene's other background tiles stay within 256, so a full-screen canvas is out (backlog).

**For Ben:** the declaration's spelling; whether `saved` on a canvas is the right way to keep a picture (it takes 3 KB of an 8 KB save for the example's 128×96); and whether clipping silently is right, or a draw outside the canvas should stop the interpreter as an out-of-range index does.

### 69. How is a computed table written? (found 2026-11-10, leaf VUhtxg) — ruled

**Ruled 2026-11-10 (rulings ▸ Thirty-third round 1): option (a), narrowed.** `[for i in 0..N: expr]` is evaluated at compile time in a top-level `let`; anywhere else the expression must be a constant that does not use `i`, so it is a fill. Applied 2026-11-10 (leaf `Jhsmmz`): 02 Revision 25, 03 Revision 29 (Arrays), 08 Revision 28 (D-ARRAY-RULE-NOT-FILL, D-LET-NOT-CONSTANT); `scripts/ldh.lark`, ldh-syntax and ldh-check; the compile-time evaluation waits on the interpreter and backend.

The whole proposal, with the racer kernel written against it, is [05-kernel-racer.md](05-kernel-racer.md); "▸" references in questions 69 to 71 are to that part.

S4's gap G50. A band's table has 72 to 144 entries and the racer's largest 5,256; an array literal lists every element, there is no fill form, and a local array `var` must have an initializer (a top-level one need not, and what it then starts as is unstated). Every program with a buffer or a lookup table meets this, not only the racer.

**Options:** (a) **an array rule, `[for i in 0..N: expr]`**, usable wherever an array literal is: evaluated at compile time in a top-level `let`, a charged loop elsewhere, and a fill when the expression is a constant; (b) a fill literal `[v; N]` plus `fn`s that may return arrays, the table built by a loop over a local, which needs two rules and a mutable local where (a) needs one form; (c) tables generated outside the language and pasted in as literals, which works today and puts 7,000 numbers in the kernel's source; (d) the tables emitted by the toolchain, as `SIN` is, which moves a kernel's data out of LoadHigh. **Recommendation:** (a).

**For Ben:** the spelling; and whether the rule is allowed outside a top-level `let`, where it is a run-time loop.

### 70. What do two raster bands in one scene mean? (found 2026-11-10, leaf VUhtxg) — ruled

**Ruled 2026-11-10 (rulings ▸ Thirty-third round 4): as recommended, relaxed:** several bands per target are allowed when their lines do not overlap; the same target on the same line twice is the error. The two-write timing is to be measured. Not yet applied.

The Twenty-sixth round made `raster NAME` a scene setting, and the [triage](../2026-11-09-invented-names-triage.md) it adopted left two settings on one target to "a new code". The racer needs `scroll.x` and `scroll.y` on the same 72 lines.

**Recommendation:** (1) a scene names at most one band for each target; a second for the same target is D-RASTER-TARGET-TWICE; (2) a line that no band names keeps the scene's own scroll; (3) the two bands compile to one schedule, a line that varies in both costing about 66 M-cycles against the 54 measured for one, an estimate to be measured before it is relied on; (4) D-BAND-NOT-TABLE is stated as ▸ What a band expression may hold: `line` inside an index or `sin`, indexes may nest, no multiply or divide on anything that depends on `line`. **Alternatives:** several bands on one target, the later overriding line by line (the picture then depends on the order of two settings); or one band item that names both targets per range, `lines 72..144: (x, y)`, which is new syntax for what two items already say.

**For Ben:** whether one band per target is the right limit; and whether the second write's margin, about 6 M-cycles by arithmetic, is acceptable to design on before it is measured.

### 71. Does a sprite frame cost an object for an empty cell? (found 2026-11-10, leaf VUhtxg) — ruled

**Ruled 2026-11-10 (rulings ▸ Thirty-fourth round 1: option (a)).** Not yet applied.

S4's gap G47. Scaling by depth is frames of one sprite, which needs nothing new, but a 32 × 16 sprite is four objects in every frame as the design stands, so five far cars put 20 objects on lines that show 10.

**Options:** (a) **the object list is per frame: one object for each 8 × 16 cell of the current frame with a pixel in it**, from the `null` cells gbcli already reports; a sprite's worst case is its largest frame; (b) leave it, and scale with three kinds per rival as S4 did, which costs three pools and a `visible` toggle for each car; (c) a kind may name several sprites of different sizes and switch between them, which is more language for the same picture. **Recommendation:** (a). It changes no picture, only which objects are spent, so it is safe for every existing program; both executors must count the same way, since dropped objects are compared.

**For Ben:** (a), (b) or (c).

### 74. How a program plays the sound channels (found 2026-11-10, leaf `5vUXyz`) — ruled

**Ruled 2026-11-10 (rulings ▸ Thirty-fifth round 1: option (a)).** Not yet applied.

> Direction 2026-11-10 (rulings ▸ Thirty-fourth round 9): effects are tiny songs on several voices that steal the voices they need. Whether `std.sound` stands as proposed is pending.

The whole proposal is [05-kernel-sequencer.md](05-kernel-sequencer.md).

The tracker needs to set pitch, duty, envelope, length, sweep, the wave's shape, noise, pan and volume itself. Options: (a) **`std.sound`, a `std` module in LoadHigh whose calls write an image of the voices that the VBlank handler applies with each published frame**, in typed terms (a pitch in 256ths of a semitone, an `Env` record, enums), with one small routine added to the hardware layer; (b) the same calls, but each writes its registers at the statement: simpler, but a note's start then wanders with the tick's load, a tick can write a voice many times, and the oracle has to match writes scattered through the frame; (c) built-in statements (`strike pulse1 …`), which add grammar for what a module already says; (d) nothing new: the raw registers through `use std.hw.gb.reg` (05 ▸ Hardware access), which is register names and magic numbers, `dmg` only, and warns on every write. **Recommendation: (a).** It is general, not for the tracker alone: sound toys, a rhythm game's hit sounds, a racer's engine note tuned every tick, and effects built in code all use it. The pitch unit is part of this question: 256ths of a semitone keeps notes, slides and vibrato in one integer and the same on a second target; the alternatives are the machine's period values (exact, but `dmg` only and uneven across the range) or `fx` semitones (cannot hold a `u8` note above 127 without a checked conversion).

### 75. Who owns a voice when music and effects also play (found 2026-11-10, leaf `5vUXyz`) — ruled

**Ruled 2026-11-10 (rulings ▸ Thirty-fifth round 1: option (a), with `voices` only for continuous direct play; effects steal their voices with no declaration).** Not yet applied.

> Direction 2026-11-10 (rulings ▸ Thirty-fourth round 9): an effect steals its voices for its length with no declaration and the music keeps its time. Whether `voices` remains for a program that plays voices directly is pending.

hUGEDriver writes every channel it is not told to leave. Options: (a) **a scene declaration, `voices pulse2, noise` or `voices all`: those voices are the program's in that scene, effects borrow from the music, music has the rest, and the driver is linked only when a `song` is declared**; (b) the same declaration once for the whole program, in the `game` header: one rule fewer at scene changes, but a rhythm game cannot give its title music all four voices; (c) a claim and release at run time (`sound.claim(.pulse2)`): most flexible, and nothing is known statically, so no check and no budget line; (d) a program that uses `std.sound` has no music driver at all: simplest, and it rules out a hit sound over a song, the rhythm game's case. **Recommendation: (a).** It is the form `sprites cycle` took for the same reason: a fixed fact the checker and `ldh budget` can read.

### 76. Hexadecimal in a text template (found 2026-11-10, leaf `5vUXyz`) — withdrawn

> **Withdrawn 2026-11-10 (leaf `9BWfvG`).** The question came from the hex tracker, which Ben ruled out (rulings ▸ Thirty-fourth round 10). [05-kernel-sequencer.md](05-kernel-sequencer.md), Revision 2, shows no byte in hex, and no other program in the design does. Parked in [backlog.md](../backlog.md) with what would un-park it. The text below is the question as asked.

03 ▸ Templates has decimal formats only. A tracker shows bytes in hex, and so would a level editor, a memory viewer, a debug overlay or a color value. Options: (a) **add `{n:x}` and `{n:02x}`, upper-case digits**; (b) leave it: a 16-row table of digit texts works today, as this part's bodies show, at one long template a row. **Recommendation: (a)**; it is a format in the hole grammar and a digit loop the runtime already has for decimal.

### 77. What `play` is underneath (found 2026-11-10, leaf `5vUXyz`) — ruled

**Ruled 2026-11-10 (rulings ▸ Thirty-fifth round 1: option (a), an effect being a tiny song on several voices that starts at the next published frame).** Not yet applied.

> Direction 2026-11-10 (rulings ▸ Thirty-fourth round 9): an effect is a tiny song, several voices and many notes; the part is to be revised.

05 ▸ Audio glue gives effects one sentence, 09 sketches a `.sfx` text of register-level steps, and gbcli has not built that format. With `std.sound` in the design there are two ways to play an effect. Options: (a) **an effect is a short list of timed strikes in `std.sound`'s terms, run by a `std` player through the same image, on a voice borrowed from the music**: one path to the registers, the oracle compares effects as it compares the tracker, and an effect works in a program with no driver; (b) effects stay with the music driver's side, as the sketch has it, and `std.sound` is a separate path beside them: two writers to reason about per voice. **Recommendation: (a)**, decided when effects are next worked on; nothing in the tracker depends on it, since the tracker plays no effects.

### 79. A raster target that blanks lines, `show` (found 2026-11-10, leaf ETnBkt) — ruled

**Ruled 2026-11-10 (rulings ▸ Thirty-fourth round 2: option (a)).** Not yet applied.

The whole proposal is [05-kernel-rogue.md](05-kernel-rogue.md); "this part" in questions 79 to 81 means it.

**What.** The roguelike's wipes between floors need to blank screen lines, and a band can only scroll them (04 §7: `scroll.x`, `scroll.y`). **Options.** (a) A third target, `raster NAME show { lines A..B: BOOL }`: false blanks the line (background, fixed layer and sprites) to the color a `cut` shows; wipes are then pattern tables in `std.wipes` and a `u8` the author moves; a test-only `show_at(line)` reads it. (b) A statement, `cut wipe NAME N { … }`, with the patterns built into the runtime: one line for the author and a timeline as exact as `cut fade`'s, but new syntax, a closed list of patterns, and nothing for letterboxes or reveals. (c) Nothing new: a wipe that scrolls each line to a blank row of the map, with the author hiding every sprite by hand and keeping a blank row in every map. **Recommend (a).** It is one word, it is general (letterbox bars, a row-by-row reveal, a power-down, a blank bar in a split screen), and a wipe across a `goto` falls out of the implicit cut with no new rule (this part ▸ A wipe across a scene change). It asks six things of the raster service (W1–W6), of which W3, an idle band costing nothing, decides whether it is affordable. (b) can be added later as sugar over (a).

### 80. Four things 04 does not say about writing a map (found 2026-11-10, leaf ETnBkt) — ruled

**Ruled 2026-11-10: all four sentences as first worded** (rulings ▸ Thirty-fourth round 3, Thirty-fifth round 2); the diagnostic recommended for sentence 4 is dropped. Not yet applied.

> Sentences 1 to 3 are ruled (rulings ▸ Thirty-fourth round 3). Sentence 4 is pending: Ben asked why a generated map should be limited more than an authored one, and the integrator now recommends the streamer read a `ram` map's shadow.

**What.** The big boss draws a picture over a `ram` map and later puts the map back, and a generated floor may be larger than the hardware's map. Four cases are unstated. **Recommend stating each as follows:**

1. *"`settile(m, x, y, k)` writes the shadow and queues the cell even when the cell already holds `k`."* So `settile(m, x, y, tile_at(m, x, y))` redraws a cell from the map. It is what `spikes/s2/interp.py` does [V `settile`, line 637: it appends an item unconditionally]. The alternative, eliding an unchanged write, saves bytes and would then need a separate "redraw this cell" built-in.
2. *"`blit(p, col, row)` writes the picture's tiles into the background at a tile position in the map's space. It does not change a `ram` map's shadow or an edit log: `tile_at` and `props_at` still read the map under the picture."* A picture's tiles are not kinds of the map's tileset, so the shadow could not hold them. The unit is the 8-pixel tile [V `spikes/s4/rpg.ldh:537` places 48-pixel pictures 6 apart].
3. *"A `settile` to a map the running scene does not show changes that map's shadow or edit log and queues nothing."* The alternative is an error. A roguelike would use this to keep the true floor in one map and the fogged one on screen; without it the truth lives in the kernel's own array, which works.
4. *"The streamer draws a `ram` map's columns and rows from its shadow."* 05 ▸ Camera and streaming names only ROM data and the edit log. Without it a generated floor cannot be larger than 32 × 32 tiles. The alternative is to say a `ram` map may not be larger than that (a diagnostic), which keeps the streamer as it is and is enough for this example.

Sentences 1 and 2 are needed by `std.bigsprite`; 3 and 4 only widen what the roguelike's kernel may do. Recommend 1, 2 and 3 now, and for 4 the diagnostic, with streaming of `ram` maps left until a game needs a bigger generated floor.

### 81. Seeding a random stream at run time (found 2026-11-10, leaf ETnBkt) — ruled

**Ruled 2026-11-10 (rulings ▸ Thirty-fifth round 3: option (a)).** Not yet applied.

**What.** `rng NAME seeded N` takes a literal (02; `scripts/ldh.lark:47`), and the power-on seed is 1 (04 ▸ Semantics the draft didn't cover). So no program can start a stream from a saved value or from the moment the player pressed Start: a roguelike cannot rebuild a floor after `restore`, and every game plays the same after power-on until the player's timing happens to change how many numbers were drawn. **Options.** (a) `NAME.reseed(n)`, a proc-level built-in on a named stream, taking a `u16`; `reseed(0)` is an interpreter-checked precondition, since state 0 never changes (D-RNG-SEED-ZERO's reason). (b) `rng NAME seeded N saved`, putting the stream's state in the save record: it restores a stream mid-sequence but still cannot start one from `ticks`. (c) Nothing: a kernel that needs it writes its own xorshift on a `u16`, three lines, which works today and leaves two generators in one program. **Recommend (a).** It is general, since every game with randomness wants a different run each play and replays, daily seeds and link play all want to set a seed; it is one built-in; and the stream's state is already compared (04 §11), so the oracle needs nothing. The name avoids `seed`, which is a test statement.

### 82. A positional argument after a labeled one (found 2026-11-10, review of 42de835) — ruled

**Ruled 2026-11-10 (rulings ▸ Thirty-fifth round 4: option (a)).** Applied 2026-11-10 (leaf `BE6kUr`): 03 Revision 27 (Callables ▸ Arguments), 08 Revision 26 (D-ARG-ORDER and D-ARG-TWICE), `crates/ldh-check/src/arg_binding.rs`.

> Pending (rulings ▸ Thirty-fourth round 11): Ben offered all-labeled arguments; the integrator recommends positional first, then labeled.

03 ▸ Callables states no rule. Today, with `proc p(a: u8, b: u8 = 0)`, the call `p(b: 3, 1)` binds the `1` to `b` by position and reports D-ARG-COUNT for `a`, and `p(1, a: 3)` binds `a` twice and checks clean (`crates/ldh-check/src/args.rs` ▸ `param_for`; probe `rv1_positional_after_label`). **Options:** (a) **a positional argument after a labeled one is an error**, and so is binding one parameter twice, as in Swift; (b) positional arguments fill the unlabeled parameters left to right, whatever labels precede them. **Recommendation:** (a): it keeps a call readable left to right and needs no binding rule to learn.

### 83. The range of an rng stream's seed (found 2026-11-10, review of ea473b6) — ruled

**Ruled 2026-11-10 (rulings ▸ Thirty-fourth round 4: a seed is 1 to 65535).** Not yet applied.

`rng NAME seeded N` takes an integer literal and no part gives its type. The stream's state is a `u16`, so `rng bag seeded 65536` is accepted and is state 0, the seed the Twenty-eighth round made an error (probe `a_seed_that_wraps_to_zero_in_u16_is_refused`, ignored). **Recommendation:** the seed is a `u16` literal from 1 to 65535; anything else is D-LITERAL-RANGE, with 0 staying D-RNG-SEED-ZERO. Question 81's `reseed(n: u16)` would take the same range.

### 84. `rand` on two bare literals with no expected type (found 2026-11-10, review of 60c664d) — ruled

**Ruled 2026-11-10 (rulings ▸ Thirty-third round 2): option (a), overriding the last clause of Twenty-ninth round 11.**

Twenty-ninth round 11 says two bare literals with no context "take the literal default, `u8`", and the checker range-checks them against it: `let dx = rand(-1, 1)` is D-LITERAL-RANGE, and so is `let big = rand(0, 300)` later stored in a `u16`. A plain `let b = -1` or `let a = 300` is accepted, since 03 promotes a literal-only initializer by its first use. **Options:** (a) **`rand` on two bare literals is typed as a bare literal is**, by its first use, with no check against `u8`; (b) keep the letter of the ruling, so a signed or wide random `let` needs an annotation (`let dx: i8 = rand(-1, 1)`). **Recommendation:** (a): the ruling's own sentence was "rand types as a literal does", and a random signed step is a common idiom. Tests `rand_of_a_negative_literal_with_no_context_is_out_of_range` and `rand_of_literals_with_no_context_is_u8` pin (b) today.

### 85. A `let` of a union's only variant (found 2026-11-10, review of c1dae46) — ruled

**Ruled 2026-11-10 (rulings ▸ Thirty-fourth round 5: option (a), it stays an error).** Not yet applied.

D-LET-REFUTABLE is decided "by the pattern's shape alone" (03, Revision 20), so `let .Only(v) = w` on a one-variant union and `let .solo = o` on a one-member enum are errors though they cannot fail. Question 39's recommendation said such patterns "need not be special-cased". **Options:** (a) **leave it**: the shape rule is simple, the case is rare and `if let` works; (b) count a pattern naming a type's only variant as irrefutable. **Recommendation:** (a), confirmed by Ben since the checker's contract is no false errors and this is one by the letter.

### 86. The music kernel's name (found 2026-11-10, leaf `9BWfvG`) — ruled

**Ruled 2026-11-10 (rulings ▸ Thirty-sixth round 25): (b), `std.sequencer`. Applied 2026-11-10: the part is [05-kernel-sequencer.md](05-kernel-sequencer.md), Revision 4.**

`std.tracker` was named for a hex tracker, and Revision 2 of [05-kernel-sequencer.md](05-kernel-sequencer.md) is a step sequencer for a band of creatures. Options: (a) keep `std.tracker`: no churn, and the name misleads; (b) **`std.sequencer`**: what it is, and the catalog already has a `sequencer` row; (c) `std.band`: the example's word, which fits the app and not the next program that sequences sound. **Recommendation: (b)**, applied when the part lands, with the file renamed to match.

### 87. Paused, do left and right move a step or a beat? (found 2026-11-10, leaf `9BWfvG`) — ruled

**Ruled 2026-11-10 (rulings ▸ Thirty-sixth round 26): (a), a step.**

Ben asked for left and right to "step through the beats" while paused (rulings ▸ Thirty-sixth round 1). A bar is sixteen steps, four to a beat. Options: (a) **a step**: every place a note can go is reachable, which step entry needs; a bar is sixteen presses, or held with the pad's repeat; (b) a beat: four presses a bar, and notes off the beat can only be played in live. **Recommendation: (a)**; `tracker.shift` moves a step.

### 88. Is sitting a creature out part of the song? (found 2026-11-10, leaf `9BWfvG`) — ruled

**Ruled 2026-11-10 (rulings ▸ Thirty-sixth round 27): (b), stored in the pattern.**

In the band view A brings a creature in and B sits it out (rulings ▸ Thirty-sixth round 1). Options: (a) it is a live gesture, kept in the player and forgotten when the app closes; (b) **it is stored in the pattern**, like the hat and the trick: a pattern where the lead rests is an arrangement, it comes back with the saved song, and its first use makes an untouched pattern its own, as any change does. **Recommendation: (b)**; the bodies store `Part.resting`. The cost is that a mute played live changes the song, and A undoes it.

### 89. The tricks: one at a time, and what each does (found 2026-11-10, leaf `9BWfvG`) — ruled

**Ruled 2026-11-10 (rulings ▸ Thirty-sixth round 29 to 31): one trick at a time, creature, hat and trick as proposed, echo on its own voice. Each trick's numbers are still to be tuned by ear.**

Ben listed arpeggiation, echo, swing, syncopation and pitch bend as specialist behaviors (rulings ▸ Thirty-sixth round 4). The integrator's proposals, in [the interface doc](../2026-11-10-music-app-interface.md) ▸ Proposed and in 05-kernel-sequencer.md ▸ The tricks: **one trick for each creature in each pattern**; arp steps through a chord of the scale every 2 ticks; echo repeats a note 3 and 6 steps later, quieter, on its own voice, where those steps are empty; swing starts odd steps 2 ticks late; bend slides in from the note before; sync plays a note written on a beat one step late. The alternative to one at a time is a set of tricks a part, which needs a second row of accessories on a 32-pixel creature. **Recommendation: as proposed**, with the numbers tuned by ear.

### 90. In the option screens, A and B step a row's choice (found 2026-11-10, leaf `9BWfvG`) — ruled

**Ruled 2026-11-10 (rulings ▸ Thirty-sixth round 28): neither option as written. Left and right are time wherever a pattern can be seen (band view, creature view, flair), where A and B step a row's choice; in the band chooser and the song's options, which show no pattern, left and right change the row's choice.**

Ben ruled that left and right switch the pattern in the flair screen too (rulings ▸ Thirty-sixth round 18), so they cannot also change a row's value there. Options: (a) **A steps the focused row's choice forward and B steps it back, in the flair screen, the band chooser and the song's options alike**, so left and right mean time on every screen; (b) the same in the flair screen only, with left and right changing values in the song's options, where the pattern does not matter. **Recommendation: (a)**: one rule.

### 91. How does a program change screens without stopping its song? (found 2026-11-10, leaf `uBdrg8`) — ruled

**Ruled 2026-11-10 (rulings ▸ Thirty-seventh round 1): (b), seamless scenes.** Applied to the design parts 2026-11-10 (04 §7 ▸ Tile data under `seamless`; [the proposal](../2026-11-10-seamless-tiles-and-sprite-parts-proposal.md)); not yet in the grammar or the parser (leaf `WjOBei`).

[05-kernel-sequencer.md](05-kernel-sequencer.md) ▸ Timing said the music app is one scene whose screens are modes, because ticks do not run inside a cut. Spike S13 counted the tiles ([finding](../2026-11-10-spike-s13-tile-census.md)): the band view and the creature view fit one scene (163 of 256 background tiles), and all five screens need about 700. A seamless scene change exists (04 §7 ▸ Scene start), but no part says how it brings the new scene's tile data in. Options: (a) one scene, with the chooser, the song's options and flair redrawn to share one tight tile set: by arithmetic about 470 even on the tile grid, so those screens would lose features (one font, no large numerals, fewer icons); (b) **the band view and creature view stay one scene, and the three option screens are scenes reached with `goto … seamless`; 04 §7 gains the rule for tile data under `seamless`**: the new scene's tiles go through the write queue at the canvas's share, k tiles a tick (05-kernel-draw.md ▸ The trickle), the scene has a read-only `pending` that is true until they have landed, and the program holds a fade or a plain ground until then, which needs a fade that is not a cut. About 19 ticks for 150 tiles, with ticks running throughout; (c) scenes with ordinary cuts, and `std.sequencer` gains a `skip` that makes up the two to four ticks a cut loses: the beat holds, and one note may start up to four frames late at each change of screen. **Recommendation: (b)**: it is the only one that keeps both the screens as mocked and the song unbroken, and a scene change that loads tiles without a white flash is useful to any game.

### 92. How does a sprite's picture change at run time? (found 2026-11-10, leaf `uBdrg8`) — ruled

**Ruled 2026-11-10 (rulings ▸ Thirty-seventh round 2): none of the three below. Ben proposed a fourth, a swap of tiles by parts, and chose it over (a):** a sprite declares parts with variants, the build stores each tile once for each combination of the parts that draw in it, and a change of part copies the changed tiles from ROM through the write queue. It is (b) with the baking done per tile, which takes (b)'s ROM from at most 193 KB to a few hundred bytes a creature [I], and it uses no RAM. Applied to the design parts 2026-11-10 (04 §7 ▸ Sprite parts, 09 ▸ Sprite parts); not yet in the grammar, the parser or gbcli's converter (leaf `WjOBei`).

A creature in the music app wears a hat and one trick's accessory, per pattern (rulings ▸ Thirty-sixth round 29 to 31). Spike S12 showed they cannot be extra sprites: the band view is at the ten-a-line limit. So flair must be in the creature's own tiles, and there are 252 looks of creature, hat and trick, each in three poses [I: 6 × 3 × 6 + 4 × 4 × 6 + 4 × 2 × 6]. The canvas draws pixels at run time but shows them as background tiles, and a creature must be sprites to bop by a pixel. Options: (a) **an actor can show a canvas**: `canvas` gains a second use, as an actor's picture, with frames side by side; the program composes with `stamp` (the pose, the hat, the accessory) and the trickle carries the tiles. RAM is 16 bytes a tile: four creatures in three poses are 192 tiles, 3,072 bytes [I: 4 × 3 × 16 × 16], 38% of RAM; a 32 × 32 stamp is about 7,200 M [I: 16 × the 450 M of an 8 × 8 stamp, itself an estimate]; a pose reaches the screen in 2 ticks; (b) looks baked at build time from layers, and frames streamed: a sprite declares layers, the converter writes every combination to ROM (at most 193 KB before shared cells [I: 252 × 3 × 256]), and the runtime copies the frames an actor shows into its tile slots through the queue. No RAM and no composing; it needs new syntax for layers, a way to name a look, and sprite frames that are not all resident; (c) overlay sprites after all, with every creature drawn at most 24 pixels wide: no new capability, exactly 40 objects, and the art of each animal is held to three columns. **Recommendation: (a)**: one rule added to a service that is already ruled (question 68), and it serves any program that draws its own sprite. Its cost is RAM, which this app has (the song is 1,159 bytes).

### 93. Do variable text's `speed max` and the canvas's trickle count the group header? (found 2026-11-10, review of `caf4c6b`) — ruled

**Ruled 2026-11-10 (rulings ▸ Thirty-seventh round 4): (a). Ben: "Sounds good." Applied the same day to 04 §7 ▸ Speed and 05-kernel-draw.md ▸ The trickle and Cost.**

Tile streaming takes ⌊(B − w) ÷ 21⌋ tiles a tick with the group header H = 8 in w, so 7 with nothing else written (04 §7 ▸ Tile data under `seamless`). Two older rules give 8 at W = 0 with no header: 04 §7 ▸ Fonts in text ▸ Speed, and [05-kernel-draw.md](05-kernel-draw.md) ▸ The trickle, k = ⌊(B − W) ÷ 21⌋. By 04's own charges 8 × 21 + 8 = 176 is over B = 170. Options: (a) **both count H, so 7 tiles a tick, and the canvas's worked figures (a wipe of `pad` in 24 ticks) are redone**; (b) the header is not charged to a lane whose only entries are tile data. **Recommendation: (a)**: one rule for every tile copy. Spike S14's drain did 200 charged bytes with no audio driver in VBlank, so there may be room to raise B instead; that is a measurement on the real runtime, not a ruling.

### 94. What does `goto X fade N`, with no `seamless`, report? (found 2026-11-10, leaf `WjOBei`) — ruled 2026-11-10, option (a), as built (rulings ▸ Thirty-ninth round)

**Built 2026-11-10: (a), D-SYNTAX at `fade` (02 ▸ Revision 24).**

`fade N` belongs only after `seamless` (02 ▸ Revision 23), and an author who knows `cut fade N` may write `goto Options fade 4`. Options: (a) **plain D-SYNTAX, `unexpected fade; expected …`**, what both syntax checkers say with no rule added; (b) a named code with a fix, D-FADE-NEEDS-SEAMLESS, `goto Options fade 4 fades only a seamless change` fixed to `goto Options seamless fade 4`, which needs a row in 08, a catalog entry, a help page and the same recovery in both parsers; (c) accept it as `cut fade N { goto X }`, a second spelling of one thing. **Chosen: (a)**: conservative and reversible, since a named code can replace a D-SYNTAX later without changing what parses. Its cost: the message names what was expected, not the fix.

### 95. May a line start with `part`? (found 2026-11-10, leaf `WjOBei`) — ruled 2026-11-10, option (b); applied (rulings ▸ Thirty-ninth round)

**Built 2026-11-10: (b), a line break allowed before each `part` after a sprite's frame list or a part, the newline rule's one look ahead, in both syntax checkers (02 ▸ Revision 26; leaf `loCO0j`).** First built the same day as (a), parts on the frame list's line (02 ▸ Revision 24).

02's production for a sprite's parts holds no line break, and the newline rule ends the declaration at the frame list's `)`, since it looks only at the token before a newline. A sprite with three parts is then one long logical line, written wrapped inside its variant lists (05-kernel-sequencer.md ▸ What it looks like in a program, where every line of a row sprite ends in `(`); the proposal showed each part on a line of its own. Options: (a) **as written: no break before `part`**; (b) a break before `part` allowed, as before `every` in `animtiles` (Revision 9); here that is not free, because a sprite's parts are optional and the item may end at the `)`: Lark's LALR(1) cannot tell a terminator from a continuation without seeing the word after it, so the newline rule would need a look ahead (a TERM dropped when the next line starts with `part` after a sprite's frame list) in both checkers, which 02 ▸ Lexical rules says the rule never does. **Chosen: (a)**: conservative and reversible, since allowing a break later breaks no program. **Recommendation for Ben: (b)**, if one look ahead in the newline rule is acceptable; the four row sprites read badly without it.

### 96. May a part's enum be written as a type? (found 2026-11-10, leaf `WjOBei`) — ruled 2026-11-10, option (b); applied (rulings ▸ Thirty-ninth round)

**Built 2026-11-10: (b), `lead.Hat` a type wherever a type stands and the qualifier of `lead.Hat.narrow` (a frame `Hat` wins there); D-PART-TYPE-WRITTEN withdrawn (03 ▸ Revision 30, 04 ▸ Revision 30, 08 ▸ Revision 32; leaf `loCO0j`).** First built the same day as (a), inferred only, a written one D-PART-TYPE-WRITTEN (03 ▸ Revision 26, 08 ▸ Revision 25).

03 names a part's enum `lead.Hat` for `part hat` of sprite `lead`. Options: (a) **inferred only in edition 1**: `var look = lead.hat` and `lead.hat = .narrow` work, and `lead.Hat` in a type annotation or after `as` is refused, D-PART-TYPE-WRITTEN; (b) nameable wherever a type stands, `var kept: lead.Hat = .bare`, `n as lead.Hat`; it commits to the `sprite.Capitalized` spelling, and a qualified name whose head is a sprite becomes a type path the resolver must know. **Chosen: (a)**: conservative and reversible, since a program written for (a) is legal under (b). Its cost is real: a top-level `var` needs a written type, so a look kept across scenes (04 §7 ▸ Sprite parts: "keeps it in a `var` and assigns it back") is kept as a number and turned back with a `match` (question 97); and D-TYPE-MISMATCH's remedy, `convert it (as)`, points at a cast this choice refuses.

### 97. How does a number a song stores become a part's variant? (found 2026-11-10, leaf `WjOBei`) — ruled 2026-11-10, option (b); applied (rulings ▸ Thirty-ninth round)

**Built 2026-11-10: (b), `n as lead.Hat`, typed by ldh-check as `as` to any enum, its range left to the interpreter; D-TYPE-MISMATCH's `convert it (as)` now holds for a part (03 ▸ Revision 30, 04 ▸ Revision 30, 08 ▸ Revision 32, 05-kernel-sequencer.md ▸ Revision 6; leaf `loCO0j`).** First built the same day as (a), a `match` the program writes.

The sequencer's song stores a part's hat as a `u8` and its trick as `Trick`; the program sets each row sprite's `hat` and `trick` from them after `dress`. Options: (a) **no conversion in the language: the program matches**, `match pt.hat { 0 => { lead.hat = .eighth }, … }`, one arm a variant; (b) an integer to a part's enum with `as`, interpreter-checked like `min(part.hat, 2) as sound.Duty` (05-kernel-sequencer.md ▸ Typing notes), which needs question 96's (b); (c) a built-in that sets a part by variant index, `lead.hat = lead.Hat(n)`, a new form. **Chosen: (a)**: no new rule, and reversible. Its cost, measured on the example: `wear` is four procs of ten lines (05-kernel-sequencer.md ▸ What it looks like in a program), where (b) would make each `match pt.hat` one line; the `Trick` to accessory match stays under any option, since the two enums are different types.

### 106. When can a scene "hold two" actors showing one parted sprite? (found 2026-11-10, review of `1a34a6f`) — ruled

**Ruled 2026-11-10 (rulings ▸ Thirty-eighth round 2): (a). Ben: "I trust you on this. We can do a)". Applied 2026-11-10 by leaf `JYAUtz`: 04 §7 ▸ Sprite parts (Revision 28) says "can hold" means capacity, W-PARTS-SHARED's help page example spawns two, and the three probes below assert the warning.**

04 §7 ▸ Sprite parts warns W-PARTS-SHARED on a scene that can hold two actors showing one parted sprite. As built (04 Revision 26, `crates/ldh-check/src/parts_shared.rs`), a kind the scene spawns counts twice whenever its pool holds two or more. So `pool band: Singer[4]` with one straight-line `spawn Singer in band` in the scene's script warns, though that scene only ever holds one Singer (a new scene's pools start empty); it is the warning's own help example. Options: (a) **keep capacity as the test**: a pool of two or more of a kind whose sprite is parted warns wherever the scene spawns the kind; simple to predict, and the remedy is to size the pool to 1 or make the kind single; (b) count what the scene can spawn: one `spawn` statement outside any loop, handler or `every` counts once, anything repeated counts twice; quieter, but the warning then appears when a spawn moves into a handler; (c) (b), and also follow `kill` before `spawn`. **Recommendation: (a)**, with the help page's example changed to one that plainly holds two, and 04 saying "can hold" means the pool's capacity: a pool sized for four singers that share one look is the mistake the warning exists for, whether or not the second spawn is written yet. The reviewer's probes for (b) are `one_spawn_into_a_pool_of_four_cannot_hold_two` and two neighbors (leaf `JYAUtz`).
