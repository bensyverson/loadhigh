# Optional chaining, `??` and optional pool subscripts: the design (2026-11-11)

Leaf `munIAl`. What rulings ▸ Fifty-first round 11 to 15 decided, and the points they left open, each with options and a recommendation for Ben. **Ruled 2026-11-11: every point as recommended** (rulings ▸ Fifty-first round 16; Ben: "all as recommended"), so each recommendation below is now the design. Nothing here is built yet; the design parts (02, 03, 04, 06, 08) change as the build leaves land.

## What is ruled (rounds 11 to 15)

1. **A pool subscript is `Kind?` everywhere,** in game code and in tests (`bs[0]`). The D-NEVER-NONE that a `none =>` arm on `bs[0]` draws today goes.
2. **`a?.b` chains through anything that may be absent:** a `Kind?` or `Protocol?` local, parameter, field, or pool subscript. The result is optional, even when it is a value (`paddles[0]?.pos.y` is an optional number).
3. **A chain's optional value cannot be stored, passed or returned.** It is used up where it stands, by `if let`, `guard let`, `let … else`, `match`, `??`, or `==` and `!=`.
4. **A write through an empty chain does nothing:** `walkers[0]?.squashed = true`.
5. **`a ?? d`** gives `a`'s value, or `d` when `a` is none. Fallbacks chain: `a ?? b` with an optional `b` is optional; with a `b` that is not optional, it has `b`'s type. A stored value needs that concrete end: `var y: u8 = s[0]?.pos.y ?? 0`.
6. **`??` on an actor reference** takes a reference of the same kind as its fallback. `none` is the only spelling of a missing actor; there is no new sigil.
7. **An optional compares with `==` and `!=` only.** `paddles[0]?.pos.y == 8` means present and equal to 8. Ordering and arithmetic on an optional are errors, and their remedy shows `?? default` or `if let`.
8. **`?.` on a value that is not optional is an error,** and a name narrowed on every path to the use counts as not optional.
9. **A call through a chain is Swift's.** It runs only when the receiver is present, its arguments are evaluated only then, and a value it returns is optional.
10. **`Dir?` and a ring's results stay storable optionals,** the named exceptions.

## A correction to round 13's example

Round 13 wrote the call example as `b?.hurt(1)`. In edition 1 an actor has no methods (03 ▸ Protocols: "Protocols carry no methods"), so that form does not exist. The calls that can follow a `?.` are a ring's methods through a field (`b?.hist.push(3)`, `b?.hist.pop()`) and any built-in member call an actor has. A proc that takes the actor, `hurt(b, 1)` with `b: Ball?`, is not a chain, and it still needs `if let b`. Point P6 asks whether that is enough.

## Open points

### P1. Grammar: the tokens and where `??` binds

`?.` becomes one token, taken only after a postfix expression: `postfix "?." IDENT`, followed by the ordinary postfix operators (`.f`, `[i]`, `(args)`). `?` still marks optional types. No `?[` is needed, because no subscriptable thing is itself optional: a pool's subscript is the optional, so the chain is `bs[0]?.x`.

`??` is a new binary operator, right-associative (`a ?? b ?? c` is `a ?? (b ?? c)`). Where it binds:

- **(a) Swift's level:** below `.. ..=` and above the comparisons. `p?.hp ?? 0 == 3` is `(p?.hp ?? 0) == 3`, and `p?.hp ?? 0 + 1` is `p?.hp ?? (0 + 1)`.
- **(b) Same level as (a), but an arithmetic or bitwise operand of `??` must be parenthesized,** as `& ^ |` mixes must be today (02 ▸ Operators). `p?.hp ?? 0 + 1` is a syntax error that shows both readings.
- **(c) Its own level, just above `&&`.** Then `p?.hp ?? 0 == 3` would be `p?.hp ?? (0 == 3)`, a type error.

> **Correction (2026-11-11, leaf `5cLxUf`):** (b)'s "as `& ^ |` mixes must be today" was wrong. 02's "parenthesize mixes" is advice that no checker enforces (`return a & b | c` checks clean), so `??`'s refusal is the first of its kind. The ruling stands for `??`; whether `& ^ |` mixes should be refused too is [question 390](design/11-open-questions.md).

**Recommendation: (b).** The comparison reading is the one people expect. The arithmetic one, `?? (0 + 1)`, surprises even Swift users, and LoadHigh already refuses a mix that reads two ways. The cost is parentheses in a rare spelling.

### P2. What a chain's result is, and when it is storable

A chain skips the rest of its postfix sequence when a link is none (Swift's rule). Its type is the last member's type made optional, flattened: `b?.target`, where `target: Foe?`, is `Foe?`, not `Foe??`. What can be stored then follows from the type rules already in place:

- A chain that ends in a reference (`bs[0]?.owner`, `b?.target`) is a `Kind?`, which a local, field or parameter may hold.
- A chain that ends in a value (`b?.pos.y`, `b?.pos`, `b?.alive`) is an optional value. It cannot be stored, passed or returned (ruled item 3).
- A chain that ends in a `Dir`, or in a `Dir?` (`b?.facing`), is a `Dir?`.

Options for that last case:

- **(a) Storable,** since `Dir?` is a storable type: `var d: Dir? = b?.facing`.
- **(b) Not storable,** like every other chained value: "a chain's result is never storable" as one flat rule, with `Dir?` storable only from the d-pad and `Dir?` places.

**Recommendation: (a).** The type rule decides storability, so there is one rule rather than two. A reader who sees `var d: Dir?` already knows it may be none.

### P3. The error for an escaped or misused optional value

Storing, passing or returning a chained value, and ordering or doing arithmetic on one, all need a code.

- **(a) One new code, D-OPTIONAL-RESULT,** with one message per misuse. For example: `paddles[0]?.pos.y may be none, so it cannot be stored in y`, or `… so it cannot be compared with <` (also `added`, `passed to f`, `returned`). One remedy for all: `give a default: paddles[0]?.pos.y ?? 0, or unwrap it: if let y = paddles[0]?.pos.y { … }`.
- **(b) Reuse D-OPTIONAL-VALUE** (today the code for `u8?` written as a type) for store, pass and return, and **D-OPTIONAL-UNCHECKED** for ordering and arithmetic.

**Recommendation: (a).** It is one mistake, an optional value used as a plain one, and one remedy. D-OPTIONAL-UNCHECKED stays anchored at a name, where its flow walk lives. D-OPTIONAL-VALUE stays about a written type, whose remedy ("use a union or a sentinel") is wrong for a chain.

Not fixable by `ldh fix`: the default value is the writer's choice.

### P4. A pool subscript: its index, and whether it narrows

`bs[i]` is `Kind?` (ruled). Two details are left.

- **Index.** **(a)** An index past the pool's capacity reads as none, like a dead slot. **(b)** It is what an array subscript past its end is today (03 ▸ Arrays, Forty-third round 5): D-LITERAL-RANGE at check time for a constant index, and the interpreter's check for any other.
  **Recommendation: (b).** A slot that is empty is the game's state. An index past capacity is a bug, and reading it as none hides that bug in exactly the code (tests) that should catch it.
- **Narrowing.** **(a)** `bs[0]` never narrows: `if bs[0] != none { bs[0].x = 1 }` is D-OPTIONAL-UNCHECKED, with remedy `if let b = bs[0] { … }` or `bs[0]?.x = 1`. **(b)** It narrows within one statement, as a field does, when the index is a literal or a constant.
  **Recommendation: (a).** There is one fewer rule to learn and to build, and `if let b = bs[0], b.x > 0` and `bs[0]?.x` already say it more briefly.

### P5. `?.` and `??` on something known to exist

Ruled: `?.` on a value that is not optional, including a name narrowed on every path to it, is an error (item 8).

- The code is **D-NEVER-NONE** with new wording: `b cannot be none here (already checked), so ?. never skips`, remedy `write b.vx`. It is **fixable**, since swapping `?.` for `.` on a value that cannot be none never changes meaning.
- **`??` whose left side cannot be none**, as in `b.vx ?? 0` or `5 ?? 0`: **(a)** D-NEVER-NONE too, `… so ?? 0 is never used`, remedy `drop ?? 0`, fixable. **(b)** Allowed.
  **Recommendation: (a),** the same judgment as `?.`. When the fix for a `?.` leaves a `??` that can never be used, the same fix drops the `??` as well, so one `ldh fix` run settles both.

### P6. Calls through a chain, and procs under `??`

A ring method through a chain (`b?.hist.push(3)`) runs only when `b` is present (ruled item 9). As a statement it is fine. The questions are about procs, which 03 allows only as a statement or as the whole right-hand side of a `let` or an assignment.

- **The left of `??`.** `v = b?.hist.pop() ?? 0` and `let t = pick()?.target ?? self`. **(a)** A proc or ring call on the left of a top-level `??` counts as the whole right-hand side. It runs first, then the default applies. **(b)** It is D-PROC-IN-EXPRESSION, hoisted by the fix.
  **Recommendation: (a).** Hoisting `pick()` would bind an optional to a local, which is fine for a `Kind?`. But for a ring's value it reads worse than the line it replaces, and the order of evaluation is plain.
- **The right of `??`.** It is evaluated only when the left side is none, as Swift does it. So the right side is a conditional position: it joins the list of places where the D-PROC-IN-EXPRESSION fix is withheld (the right of `&&` and `||`, a branch of an `if` expression). `y = s[0]?.pos.y ?? nearest_y() ?? 0` is fine when `nearest_y` is a `fn`. When it is a proc, the line is D-PROC-IN-EXPRESSION with no fix. **Recommendation: as written.** The alternative, a proc allowed in the last fallback, adds a rule for a rare line.
- **A proc taking an optional actor,** `hurt(b, 1)` with `b: Ball?`. **(a)** It stays as today, so write `if let b { hurt(b, 1) }`. **(b)** A new form, `hurt(b?, 1)`, skips the call when `b` is none.
  **Recommendation: (a).** Swift has no (b). It would be the first argument that can cancel a call, and `if let b` is one line.

### P7. Compound assignment through a chain

`walkers[0]?.hp -= 1` and `b?.pos.x +|= 2` do nothing when the chain is empty, exactly as `=` does (Swift allows the same). **Recommendation: allowed,** with the same rule as `=`. Refusing it would make people write `if let w = walkers[0] { w.hp -= 1 }` for no gain.

### P8. Comparing two optionals

`a?.x == b?.x`, when both are none. **(a)** Swift's rule: two nones are equal, so the result is true. **(b)** It is false whenever either side is none.

**Recommendation: (a).** It is Swift's rule, which round 12 adopted ("the Swift way"), and it keeps `==` an equivalence. The case is rare in a game. If a probe of the corpus finds a line that would read (a) wrongly, the lint can flag that shape. `chain == none` and `chain != none` are presence tests and stay legal.

### P9. Narrowing through a chain

`if let y = b?.pos.y { b.vx = 1 }`: is `b` narrowed in the block, since `y` exists only if `b` does? **(a)** No, as in Swift. Write `if let b, …` or `if let b2 = b`. **(b)** Yes, for a local or parameter base (the flow walk already narrows names), and likewise after `b?.x == 3` and `b?.x != none`.

**Recommendation: (a).** It is Swift's rule, it adds nothing to the flow walk, and the D-OPTIONAL-UNCHECKED remedy shows `if let b`. This is a two-way door: (b) can be added later without breaking any program.

### P10. D-OPTIONAL-UNCHECKED's remedies

A field read or written through an un-narrowed optional gains chain remedies:

- **A write:** `walkers[0].squashed = true` gets the remedy `chain it, skipped when none: walkers[0]?.squashed = true, or unwrap it: if let w = walkers[0] { … }`.
- **A read:** `b.vx` gets the remedy `unwrap it: if let b { … }, or give a default: b?.vx ?? 0`.

The `?.` rewrite is **not an automatic fix**. It changes "refused" into "silently skipped", which is what the remedy text offers, and the choice belongs to the writer. The existing remedies (`if let b`, `guard let b`, spawn … else) stay first where a spawn bound the name.

### P11. Lowering (06) and the interpreter

**Lowering (06).** Each `?.` is one generation test on the slot (06 ▸ Memory layout: a `Kind?` is a slot index and a generation) and one branch to the chain's end. A chain's value travels in registers with carry as its "present" flag. `??` is a branch on carry. `==` against a value is a branch on carry, then the compare. A write through a chain is the test, then the store. Nothing new reaches LIR beyond a conditional branch.

**The interpreter.** A chain evaluates to the existing `none` value, or to the plain value when present. The checker has already refused every place where an optional value would escape, so no new value kind is needed. An optional value reaching arithmetic is unreachable in a checked program, and stops with a typed internal error if a caller passes an unchecked one.

### P12. Effect facts

A write through a chain is a write for the effects pass and for exclusivity, the same as a write under an `if`: may-write, not must-write. A ring call through a chain writes that ring. A chain's test reads the slot's generation, which is no field and adds no read fact. No new rule is needed. One existing gap does bear on this: a ring method inside an expression (leaf `FmVzKb` item 2), now reachable as `b?.hist.pop() ?? 0`. P6 (a) settles it as a whole right-hand side.

### P13. The lint and the help

**The lint.** The Stage 5 lint already rewrites `if b != none { … }` to `if let b { … }` (Forty-eighth round 22). It will offer `b?.f = v` only when the block is a single write or a single call through `b`. Otherwise it offers `if let`.

**The help.** The topic on optionals gains `?.` and `??` with one example each. A recipe, "one actor of a pool in a test", shows `expect walkers[0] != none` followed by `set walkers[0]?.pos = (64, 120)`. Code pages: D-OPTIONAL-RESULT (new) and D-NEVER-NONE's `?.` case.

### P14. What changes in the corpus

These are the lines today's rules accept and the ruled rules refuse (`grep -n "walkers\[0\]\|paddles\[0\]" spikes/s4/*.ldh`):

| Line | Today | Under the ruling |
|---|---|---|
| `pong.ldh:107` | `expect paddles[0].pos.y == 8` | `expect paddles[0]?.pos.y == 8` (fails when absent) |
| `pong.ldh:136, 141, 146` | `set Ball.pos = (14, paddles[0].pos.y + 8)` | `set Ball.pos = (14, (paddles[0]?.pos.y ?? 0) + 8)`, or a preceding `expect paddles[0] != none` and `if let`. To decide when the corpus is rewritten. |
| `platformer.ldh:184` | `set walkers[0].squashed = true` | `set walkers[0]?.squashed = true` |
| `platformer.ldh:229` | `set walkers[0].pos = (64, 120)` | `expect walkers[0] != none`, then `set walkers[0]?.pos = (64, 120)` |
| `platformer.ldh:232` | `expect within 4: walkers[0].squashed && Hero.vel.y < 0` | `expect within 4: walkers[0]?.squashed == true && Hero.vel.y < 0` |

The `pong` lines show the cost of item 7 in a test. If Ben finds `(paddles[0]?.pos.y ?? 0) + 8` too heavy for a test line, the alternative is a test-only `expect let p = paddles[0]` that binds for the rest of the test. That is a new form, so it is not proposed here, only noted.

## The build, once ruled

Filed as leaves after the rulings, roughly in this order:

1. **Grammar:** `?.` and `??` in `scripts/ldh.lark` and `crates/ldh-syntax`, with 02's operator line. Re-freeze the fixtures.
2. **Checker:** pool subscript as `Kind?` (removing `6NHnRu`'s `none =>` refusal), chain typing, D-OPTIONAL-RESULT, D-NEVER-NONE's `?.` and `??` cases with their fixes, the new remedies, the proc rules of P6, and effect facts.
3. **Interpreter:** chain evaluation, writes and calls through a chain, `??`, and `==` on optionals.
4. **Corpus and docs:** the P14 rewrites, 03 ▸ Optional references, 04, 06 ▸ lowering, 08's rows, the help topic, the recipe and the code pages.

Neighbors: `VFAGKn` (`if let`, `guard`, the clause list) touches the same parser and checker files, so the grammar and checker leaves here follow it or ride with it.
