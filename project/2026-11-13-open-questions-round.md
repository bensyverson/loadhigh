# Open questions round (2026-11-13)

The interpreter is about to be ported to read only the typed AST (design part 12), then the old checker is cut over. This ballot collects every question in [11-open-questions.md](design/11-open-questions.md) whose heading is neither ruled nor answered, so the port builds each behavior once. Of the 23 such headings, 16 are on the ballot. 5 are already settled by later rulings or design text and need only to be closed, and 2 are held by Ben (▸ Already settled, stale or held). Each ballot item gives the question, its options, a recommendation with its grounds, and what is built today. "Changes code" means ruling as recommended changes code that exists today, in either checker or the interpreter. The rulings log checked is [2026-11-07-rulings-design-review.md](2026-11-07-rulings-design-review.md) through the Seventy-second round.

| # | Question, plainly | Rec. | Changes code? | Matters for the port? |
|---|---|---|---|---|
| 352 | A proc called in `v = fire()` stops its caller's trail: does the trail stop at that statement? | (a) yes, as built | no | yes |
| 353 | An `every` firing delayed by a freeze: do later firings keep their phase? | (a) keep phase, as built | no | yes |
| 325 | An actor spawned by a scene's field default after a `goto`: when does it go live? | (a) next phase 5, as built | no | yes |
| 414 | A spawn on a full pool: are its arguments still evaluated? | **(b)** only when a slot is free (differs from the question's (a)) | no | yes |
| 413 | Is a proc call allowed as a whole field default, and as a top-level `var`'s initializer? | (b) field default yes, top-level `var` no, as built | no | yes |
| 392 | What does `kill` of an optional reference (`kill bs[0]`) do? | (a) refuse it | yes | yes |
| 425 | May a local hold a ring's `pop()` result before it is unwrapped? | (a) no, as 03 says | yes | yes |
| 350 | A proc's `suspend others` that would have to wait to issue | (b) a run-time debug check | yes | yes |
| 324 | The interpreter's per-tick step budget | (a) now, (c) a run option once `ldh run` exists | no | yes |
| 323 | How a trace names an actor when a kind has both a pool and a single slot | (b) name the group, at the next trace-format change | yes, later | yes |
| 399 | Does the overflow check cover `fx` and `px`? | (a) yes | yes | yes |
| 400 | Are `-x` and `x / -1` at a signed minimum checked? | (a) yes, as built | no | yes |
| 419 | Does a union with no payloads compare with `==`? | (b) no, write an enum, as built | no | no |
| 334 | For D-EVENT-CYCLE, may a waiting `for` or `repeat n` run zero times? | (a) now, (b) once the backend sizes its stack | no | no |
| 415 | Is `1 + (hist.pop() ?? 0)` D-PROC-IN-EXPRESSION? | (a) yes, the same code, as built | no | no |
| 361 | Build D-MATCH-NOT-EXHAUSTIVE's fix? | (a) build it | yes | no |
| new | `ldh run`/`oracle --rand-seed 0`: refuse a zero seed on the command line too? | (a) refuse it | yes, later | no |

## 352. A stop through a proc called in an expression

`v = fire()`, where `fire`'s body emits to a handler that kills the caller's own slot, or runs `goto` or a bare `kill`. Question 320 (b) stops the trail when the `emit` returns. The question is whether a proc called as a whole right-hand side (the one place 03 ▸ Where a proc may be called lets a proc stand in an expression) stops its caller the same way.

- (a) The trail stops at the statement, its `finally` bodies run there, and the assignment is not made.
- (b) The assignment is made with the proc's return value, and the trail stops after it.
- (c) The checker refuses a proc in an expression whose body can stop its caller.

**Recommend (a).** There is one place to stop for every way a proc stops its caller, and (b) would assign a value from a body that never reached its `return`. **Built:** (a), stated in 04 §3 (Revision 72); with no trail running it stays a typed Unsupported that no checked program reaches (tests/it/rv27/expr_stop.rs).

## 353. An `every` timer after a delayed firing

Question 322 (b) delays an `every N` firing that comes due in a frozen tick to the handler's first unfrozen turn. With `every 3` due in tick 4 and the freeze ending in tick 5's phase 5:

- (a) The timer reloads when it comes due and keeps counting, so the next firings are in ticks 6 and 8.
- (b) The timer restarts at the delayed firing, so the next firings are in ticks 6 and 9.

**Recommend (a).** A ROM implements it with one due bit per handler, and the schedule stays a function of counted ticks alone (04 §3, Revision 72). **Built:** (a) (tests/it/fiftieth/every_frozen.rs).

## 325. When a scene default's actor goes live

A scene's field default may call a proc that spawns. For a scene started by `goto`, defaults run as the last step of phase 5, after that tick's spawns went live.

- (a) The actor goes live at the next phase 5, so it runs from the scene's second tick, as one spawned by the scene's main script in its first tick does.
- (b) It goes live at once and runs in the scene's first tick.
- (c) A spawn in a scene default is refused.

**Recommend (a).** It is one rule for every actor a scene starts with. The only oddity is that the trace of the `goto`'s tick does not list it, and 04 §3 ▸ Lifecycle should say so. **Built:** (a) (tests/it/rv25/flow.rs). Ruling it is a doc change only.

## 414. A spawn's arguments on a full pool

`spawn Ball(vx: speed / d) in balls` with `balls` full: is `speed / d` evaluated? Expressions are pure (03 ▸ Where a proc may be called), so only a trap in an argument (division by zero, an index out of range) shows the difference.

- (a) Always evaluated, in source order, before a slot is sought.
- (b) Evaluated only when a slot is free, after the defaults, as the fields are set.

**Recommend (b), not the question's (a).** Rulings ▸ Fifty-fifth round 3 (review rv41 F3) fixed a spawn's order as every default first, then the written arguments (04:36; part 12 ▸ Sugar, "a spawn's arguments"). Defaults run in the new actor's slot, so they cannot run before one is found. Under (a), arguments would be evaluated before the defaults, reversing that ruled order whenever a default calls a proc. (b) keeps the order and costs a full pool nothing in the ROM. **Built:** the interpreter is already (b): lifecycle.rs ▸ spawn_in returns before evaluating anything when no slot is free. The checker withholds D-PROC-IN-EXPRESSION's hoisting fix in spawn arguments, which is right under (b) (04:36, Revision 90).

## 413. A proc as a field's default, or as a top-level `var`'s initializer

03 ▸ Where a proc may be called allows a proc call as a statement or as the whole right-hand side of a `let` or an assignment. These two cases are neither: `hp: u8 = rand(1, 4)` as a field default, and `var g: u8 = pick()` at top level.

- (a) Both are allowed.
- (b) The field default is allowed, and the top-level `var` is refused.
- (c) Both are refused.

**Recommend (b).** A field default runs inside the spawning trail at a known point (04:36). A top-level `var` takes its value at power-on (04 ▸ Power-on), outside every trail, before any scene exists, in no fixed order across files, and `rand` there would give the same number every boot. **Built:** (b), provisionally (crates/ldh-check/src/decl_calls.rs; 03 Revision 92). The port must keep power-on free of procs.

## 392. `kill` of an optional reference

`kill bs[0]`, `kill c` with `c: Ball?`, and `kill b?.target` all check clean today, and no part says what killing `none` does.

- (a) Refuse it with D-OPTIONAL-UNCHECKED at the reference, remedy `if let b = bs[0] { kill b }`.
- (b) Allow it, and killing `none` does nothing, as a write through an empty chain does (optional-chaining design P7).

**Recommend (a).** `kill` is a statement with an effect, like a proc call taking the actor, which P6 keeps behind `if let` (rulings ▸ Fifty-first round 16). A kill aimed at an empty slot is the kind of bug a test should catch. Part 12's row already reads `kill e` as "the value must be an actor reference" (12 ▸ Positions). **Built:** today's checker accepts it. The elaborator refuses it with no rule of its own and records a defect (core_lang/elab/stmt_leaves.rs ▸ kill_stmt). Ruling (a) gives both checkers a real diagnostic and keeps the typed AST's `KillTarget` non-optional for the port.

## 425. A ring's `T?` held in a local

03:40 says a ring result "must be narrowed by `let … else`". Yet `let m = h.pop()` followed by `if let m { n = m }` is accepted, and so is the unchecked read `n = m`.

- (a) A local may not hold it: `let m = h.pop()` without `else` is D-OPTIONAL-RESULT, remedy `let m = h.pop() else { … }` or `if let m = h.pop() { … }`.
- (b) A local may hold it, and the flow walk judges every read before it is unwrapped (D-OPTIONAL-UNCHECKED at `n = m`).
- (c) As built: it may, and its reads are not judged.

**Recommend (a).** It is what 03:40 says, and it treats a ring's value optional as a chain's value optional is treated: used up where it stands, never stored (rulings ▸ Fifty-first round 12 and 16, P2 and P3). It also keeps one way to unwrap (Sixty-first round 1). **Built:** (c) in both checkers. The elaborator stores the `u8?` in the local (stmts.rs ▸ untyped_value refuses only a chain's value). Ruling (a) changes both checkers and one test (`ring_in_expression.rs` ▸ a_pop_as_a_whole_right_hand_side_stands), and spares the port optional values in locals other than `Dir?`.

## 350. A proc's `suspend others` that must wait to issue

A proc never waits (04 §4). If a handler that the caller's own `emit` entered earlier this turn issued first, the proc's `suspend others` would have to wait (04 §5: a later issuer is frozen at its statement).

- (a) As built: the interpreter stops with a typed Unsupported.
- (b) A run-time debug check (04 §6's kind): the interpreter stops and names the rule.
- (c) The checker refuses `suspend` in any proc.

**Recommend (b).** The case depends on a run-time fact (who issued first this turn), so only (c)'s blanket refusal could catch it statically, and that costs a pattern the kernels may want. An Unsupported reads as a gap in the interpreter, but this is an error in the program. **Built:** (a) (call.rs ▸ run_body; `rv27_probes.rs`). The port builds (b) instead.

## 324. The per-tick step budget

The interpreter stops a tick that runs more than `STEPS_PER_TICK` steps. A tick is not bounded by a frame (a long tick lags, 04 §3), so the budget is only a runaway guard.

- (a) As built: 4,194,304 steps, roughly 200 DMG frames of statements in one tick.
- (b) No budget: trust the checker's loop and `emit` bounds.
- (c) (a), with the figure a run option (`ldh run --max-steps`).

**Recommend (a) now and (c) when `ldh run` is built.** (b) waits until the checker refuses every unbounded `emit` cycle (04 §3). **Built:** (a) (exec.rs ▸ STEPS_PER_TICK = 1 << 22).

## 323. A trace path for a kind with both a pool and a single slot

`actors.P[0].hp` names slot 0 of kind P. A kind with a pool `ps` and a single slot has two slot 0s.

- (a) As built: the path takes the first group in walk order, the pool's.
- (b) The path names the group (`actors.ps[0]` for the pool, `actors.P` for the single slot), and the record carries the group.
- (c) The checker refuses a kind with both.

**Recommend (b), in the next change to ldh-ir's trace format** (question 247 is one, rulings ▸ Forty-eighth round 16), which regenerates the frozen traces anyway. Under (a), a poke at the single slot is impossible. **Built:** (a) (trace.rs; `rv25_probes.rs` ▸ s5_…).

## 399. Overflow checks on `fx` and `px`

Rulings ▸ Fifty-second round 1 checks integer `+ - *` in the interpreter, while the ROM wraps. A position that wraps past ±127.996 (`fx`) or ±32,767.996 (`px`) is the same bug.

- (a) Apply the same check to fixed-point `+ - * /`, with `+% -% *%` on fixed point as the deliberate wrap.
- (b) Fixed point keeps wrapping unchecked, and `+% -% *%` on it mean the plain operators.

**Recommend (a).** The ruling's reason holds for a position as for a counter: the interpreter can name a silent wrap at no cost to the ROM (04 §6 ▸ Rounding; the hard-line plan ▸ Questions). **Built:** integers only (ldh-tables one_type.rs; 04 §6 rows 127 to 129; 03:24). Ruling (a) changes ldh-tables and the interpreter's arithmetic.

## 400. Unary `-` and `/` at a signed minimum

`-x` with `x: i8 = -128`, and `-128 / -1`, have no `i8` result.

- (a) Checked: the interpreter stops with the overflow check, and the ROM wraps to −128.
- (b) Wrap unchecked.

**Recommend (a).** It is the same overflow, and `abs` is already checked there (04 §6 ▸ `abs`). **Built:** (a), marked provisional in 04:127 (one_type::neg and binop; the interpreter stops, including for a literal-only local since review rv35 F2). Ruling it only drops "provisional".

## 419. `==` on a union with no payloads

`union Mode { Idle, Run }` has no payload anywhere. Rulings ▸ Fifty-third round 2 asked 04 to state equality for "unions without a payload".

- (a) A union none of whose variants carries a payload compares with `==` and `!=`, as an enum does.
- (b) Every union stays refused (D-UNION-EQUALITY), and such a type is written as an enum.

**Recommend (b).** An enum already is a union without payloads, and one rule for unions (`is`, `match`) is easier to learn than one that flips when a variant gains a payload (rulings ▸ Twelfth round 2, Fortieth round 2). The Fifty-third round's phrase was the question's list of pairs to state, not a new row. **Built:** (b) (union_eq.rs; 04 §6, Revision 92).

## 334. Loops that may run zero times, for D-EVENT-CYCLE

D-EVENT-CYCLE reads a `for` or `repeat n` whose body always waits as never falling through wait-free, as D-LOOP-WITHOUT-WAIT does (Twenty-fifth round 6). But an empty pool or a count of 0 skips the body, so an `emit` after the loop runs wait-free.

- (a) As built: the loop runs at least once, one reading for both rules.
- (b) The loop may run zero times for D-EVENT-CYCLE only.

**Recommend (a) now and (b) when the backend sizes its stack from this bound.** The language states no numeric `emit` bound until Stage 4 (Fiftieth round 7, question 340). Once it does, a missed cycle is a stack overflow. **Built:** (a).

## 415. A ring's `pop` inside an expression

`n = 1 + (hist.pop() ?? 0)` writes the ring from inside an expression.

- (a) D-PROC-IN-EXPRESSION with its hoisting fix (`let p = hist.pop()` on the line before), withheld where the pop is conditional.
- (b) A new code, D-RING-IN-EXPRESSION, worded for a method.

**Recommend (a).** The design already counts a ring call as a proc call: P6 lets "a proc or ring call" head a top-level `??` (Fifty-first round 16), and `pop` is an effectful right side beside `rand` (Fifty-sixth round 1). One code keeps one remedy. **Built:** (a), provisionally (effects/local_methods.rs; 03 Revision 92).

## 361. D-MATCH-NOT-EXHAUSTIVE's fix

08:49 and catalog.rs mark the code fixable ("fix inserts them with empty bodies"), but no fix is emitted.

- (a) Build it: insert one arm per missing member, `.GHOST => { }`, with `_` for each payload field of a union variant.
- (b) Unmark it in 08 and the catalog until it is built.

**Recommend (a).** Ben's rule is "if we can offer a fixit, we should" (Forty-seventh round 1). **Built:** not built; patterns.rs emits only D-PATTERN-MISSING-PAYLOAD's fix. It is a leaf for after the cut-over, since only one checker should gain it.

## Already settled, stale or held

These headings are still open in 11-open-questions.md, but later rulings or design text decide them. Each needs only to be marked answered.

- **335, tuple arithmetic with no expected type.** Part 12 decides it as the question's (a). A tuple with no expected type is D-ANNOTATION-NEEDED, and a tuple beside a typed operand is checked against that operand's type (12 ▸ Sugar, the tuple row; ▸ Typing, judge 2; rulings ▸ Fifty-fifth round 3, F7). The elaborator does this (constructs.rs ▸ tuple). The old checker stays silent until the cut-over.
- **360, an enum compared with a number.** Ruled by Fifty-third round 3 (review rv37 F9), which names `m == 1`. Applied in 04:90 (Revision 95).
- **363, a scalar before a `Dir` under `/` or `-`.** Refused by question 368's rule, and 04:90 says it "answers question 363 as its recommendation reads". The only remainder is the remedy wording, which is not a design question.
- **391, `inc(&b?.hp)`.** Decided by P6 of the optional-chaining design ("no argument can cancel a call", rulings ▸ Fifty-first round 16), which excludes (b). Built as (a) (03 Revision 83).
- **402, `Dir * s`.** Decided by Fifty-fourth round 3 (`Dir` in arithmetic is an explicit conversion to a unit `v2`) together with the hard line (Fifty-second round 2). Built as (a) (04:83, Revision 85).
- **131, an actor's `pal`.** The type is ruled: `palette?`, where `none` means the sprite's own palette (Sixty-seventh round 4 (4)). Reading it on a kind with no sprite is an error (Sixty-first round 2). What a DMG build does with it stays held for the GBC build.
- **132, the signatures of `shown` and `played`.** Held until the interpreter's test runner is built. If the port reaches the test runner, this comes due then.

## Contradictions found while preparing this

- **Ring results.** 03:40 says a ring's `T?` "must be narrowed by `let … else`". But 03:41 Revision 77 says a local holding "a ring's result" stays narrowed across a wait, which presumes such a local exists. Part 12 (12:50) says only a chain may carry an optional value. Both checkers let a local hold one. Question 425 settles this.
- **Spawn order versus question 414's recommendation.** The question's (a) evaluates arguments before a slot is sought, but the ruled order is defaults first, then arguments (Fifty-fifth round 3). The question also says "not built in the interpreter", yet the interpreter already behaves as (b).
- **Stale headings.** 131, 335, 360, 363, 391 and 402 still read as open, or held without qualification, in 11-open-questions.md, although later rulings or revisions answer them in whole or in part.

## New. A zero seed on the command line

Found by agent seed0 (leaf `CcvjYn`): `ldh run --rand-seed 0` and `oracle --rand-seed 0` (07) set the default stream's state to 0, which the xorshift keeps at 0, exactly as a test's `seed 0` (now D-RNG-SEED-ZERO, rulings ▸ Seventy-first round 2) and `rng … seeded 0` do. Nothing refuses it.

- (a) The command refuses it as a usage error (exit 2, 07's CLI conventions), naming the same reason.
- (b) It is accepted and the run's random values are all the lower bound.

**Recommend (a).** The same mistake is refused in source in two places; a flag should not be the one way to make it. **Built:** neither verb exists yet (`ldh check` and `ldh help` are the only working verbs), so this is a note for when they are built.
