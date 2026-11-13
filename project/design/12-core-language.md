# LoadHigh: the core language, desugaring and the typed AST

Part of the [LoadHigh design](../2026-11-07-loadhigh-design.md). This part defines how the checker gets from syntax to something both executors run. It has four parts:

- **the core language:** a small set of forms, each with one typing rule and one evaluation rule;
- **the sugar table:** what every surface form desugars to;
- **the typing entry point:** the one function every expression position goes through;
- **the typed AST:** the checker's output, which the interpreter runs and the lowering reads.

Parts 03 and 04 still say what each rule *is*. This part says where each rule is *applied*, so that no syntactic position can skip one.

**Status (2026-11-12, thirty-second session):** designed under rulings ▸ Fifty-fourth round, then revised the same day after review rv41 under rulings ▸ Fifty-fifth round (▸ Revisions lists each change). The Core tree and the desugarer are built, private to ldh-check and run by `check` since Revision 10 (leaf `A9r6WT`, `crates/ldh-check/src/core_lang/`), and so is name resolution over Core, guarantee 3 short of member names (leaf `F2Mldd`, `core_lang/resolve/`; the desugarer and the resolver share one scope module, `core_lang/scope.rs`, and the resolver checks the desugarer's constant inlining, its bare callees' argument order and its `clamp` rewrite against its own resolution, `core_lang/resolve/drift.rs`; the effectful-right-side decisions, `rand`, a ring's `pop` and a `proc` callee, are not checked there (Revision 4)). Its table equals today's `resolutions` on every key both record over the corpus (`tests/it/core_resolve_oracle.rs`). The elaborator is built for expressions, unit-tested and not wired in (leaves `A0YNJp`, `3mBbIM` and `Ntl6rx`, `core_lang/elab/`): `check(e, want)` over every expression form but a spawn, an `await` and the `map` forms, and the three judges, `fit` with every conversion and refusal ▸ Typing gives it, `operands`, and `place` (Revision 6 lists what `Ntl6rx` left as checker defects; Revisions 8 and 9 what leaves `0kQEMl` and `GIji4V` changed); a form or case not built is a checker defect the tests see. Statements, declarations and whole programs are built (leaf `VCYufn`, `core_lang/elab/stmts.rs`, `flow.rs`, `forms.rs`, `stmt_forms.rs`, `program.rs`; Revision 10): `ldh_check::check` gives the typed AST (`Checked::typed`) for a program with no error, and shadow mode (the cargo feature `core-typing` of ldh-check) takes every judge-owned diagnostic from the elaborator. The plan is `project/2026-11-12-core-language-plan.md`. Why this exists: `project/2026-11-12-desugaring-and-typed-ir.md` (the reviews rv33 to rv40 kept finding the same defect, a rule that some position never applies) and the inventory it rests on, `project/2026-11-12-sugar-inventory.md`.

**Every new surface feature states its row in ▸ The sugar table:** either the core form it desugars to, or why it is core. A feature without a row is not designed.

## The pipeline

```text
source ─► CST (ldh-syntax) ─► Core ─► typed AST ─┬─► interpreter (ldh-interp)
              │               desugar   elaborate  └─► LIR (ldh-lower) ─► asm (ldh-gb)
              └─► formatter, fixes, name-level lints (unchanged)
```

Three trees follow the CST. Each has one job, and each sits on a different side of a boundary:

| tree | made by | read by | holds | never holds |
|---|---|---|---|---|
| **Core** | the desugarer (in ldh-check, private) | the elaborator only | core forms only; names as written; literals as written; an origin on every node | a sugar form, a type, a conversion |
| **typed AST** | the elaborator (ldh-check) | the interpreter, the lowering, later the effects and flow passes | core forms with every name resolved, every node a concrete type, every conversion an explicit node | a literal type, Unknown, an unresolved name, sugar |
| **LIR** (06) | the lowering | the backend | flat blocks over static memory, waits as terminators | anything typed that the typed AST did not decide |

- **Why not one tree.** The Core and the typed AST differ in what they guarantee, not in their shape. A single tree with optional types and optional resolutions would need every reader to handle the not-yet-typed case. That is the complex single IR that rulings ▸ Fifty-fourth round 4 warns against. Two trees make the guarantee a type: code holding a typed AST cannot meet an untyped node.
- **Why the typed AST is not LIR's upper layer.** LIR splits scripts at waits into blocks, which the interpreter must not depend on. The interpreter runs the typed source, not a lowering (06 Revision 1, so that the oracle can see lowering bugs). So the typed AST is 06's existing "typed AST, the contract both executors start from", made a real data structure instead of CST views plus side tables. LIR makes no typing decision of its own. It only lowers what the typed AST decided.
- **Where the types live.** The typed AST, and the concrete `Type` it carries, are defined in `ldh-ir`. That crate becomes "the typed AST, the LIR types and the trace types" (07 ▸ Rust workspace). So the interpreter and the lowering depend on a data definition, not on the checker's internals. The checker's own working type adds the states that exist only while checking (a literal's type, a tuple waiting for its context, Unknown after an error) on top of `Type`, by composition. It is not a twin of `Type`.
- **What stays on the CST:**
  - the formatter;
  - `ldh fix`'s edits, which are spans of source text;
  - the name-level lints;
  - for now, the effects pass, the optional-flow walk, exclusivity and the CFG checks. They read today's `expr_types` and `resolutions` side tables, keyed by CST node. The elaborator writes those tables as it goes, from its working types (Unknown included) and its resolutions, for every node that has a CST counterpart; a hidden node (a desugarer's temporary, a default's reference) has none and writes nothing. So the tables exist for a program with errors too, and a program with one type error still gets its flow and effects diagnostics, as today; `ldh fix` depends on that. Moving these passes onto the typed AST is later work (the plan's last stage). (**Revision 1 (2026-11-12, review rv41 F5):** said the tables were derived from the typed AST, which exists only for a program with no errors.)

## The core language

The core is what the elaborator types and the interpreter runs. Each form has one typing rule (▸ Typing) and one evaluation rule (04).

**Expressions.** Every one is pure (04:100) except three: a `proc` call, a spawn and an `await`. Those three appear only as the whole of a right-hand side (a binding, an assignment, a field default, 03:69) or as a statement, never inside another expression (D-PROC-IN-EXPRESSION), so the desugarer can always move one into a hidden `let` (▸ The sugar table). (**Revision 1 (2026-11-12, review rv41 F1):** said every core expression is pure, while listing these three.)

- a literal, as written (integer, fixed-point, `true`/`false`, `none`, a string);
- a template string, a `text` whose holes are evaluated when shown (03:57). It is core because its holes cannot be moved into temporaries at its position;
- a name: a local, a parameter, an owner's field, a root `Actor` field, a top-level declaration or a built-in;
- a field read `e.f`, an index `e[i]`, an optional link `e?.f` (core: its value is an optional, which only a chain may carry, 03:41), and `a ?? d`; a ring method's call after a chain link (`b?.hist.pop()`), run only when the chain's links are present, its value the chain's optional value (rulings ▸ Sixty-first round 4);
- a unary or binary operator, including the wrapping and saturating ones, comparisons and `&&`/`||`; a chain compared with `==` or `!=` (03:41) is a comparison whose one side is an optional value;
- `e as T` and `e as! T`;
- an `if` expression (`if c { a } else { b }`);
- a call of a `fn`, `proc` or built-in, with arguments in parameter order (▸ The sugar table: labels and defaults are gone by then);
- a record construction, a union variant, a `v2`/`vel2` construction, an array literal and an array rule `[for i in A..B: e]`;
- `x is .V`;
- a spawn (a right-hand side only, 02:27) and `await` of a task call, `say`, `fade`, `menu` or `dialog` (a right-hand side or a statement, 02 `wait_expr`).

**Statements** (a list checked against ldh-syntax's statement parser, `crates/ldh-syntax/src/parser/stmts.rs` ▸ `stmt`, and its test statements, `parser/owner.rs` ▸ `test_stmt` (the Lark grammar these were first checked against was retired, rulings ▸ Fifty-seventh round 1); **Revision 1 (2026-11-12, review rv41 F6):** `break`, `continue`, the spawn statement, `play`, `music`, `anim`, `text`, `allow tear`, `suspend NAME, …`, the `await` statement and the test statements were missing):

- `let`/`var` of one binder, and a destructuring `let` of several binders whose values are all evaluated before any binder is bound (▸ The sugar table);
- an assignment `place = e`;
- a call statement;
- `if` with a list of clauses: each clause is a test or a `let` binder, there is one `else`, and the clauses run in order (04:100, Revision 49). Keeping a clause list in the core is how the one `else` stays shared;
- `guard CLAUSES else { … }`, whose binders escape into the rest of the block;
- `match`;
- `while c max N`;
- `repeat n`;
- `for` over a range, an array, a pool or a protocol's live actors, or a table (each its own core form: pool iteration's kill rule, 04:34, and the loop-must-wait exemptions, 04:46, belong to the form);
- `break`, `continue`, `return`;
- the waits (`wait n`, `wait until c`, `wait press b`, `wait release b`, `yield`) and the `await` statement;
- `race`/`par` with `finally`;
- the spawn statement, with its optional `else` block;
- `emit`, `kill` (of `self` or of an expression), `goto`, `cut`;
- `suspend others { … }` and `suspend A, B { … }`, `allow tear { … }`;
- the presentation statements `play`, `music`, `anim` and `text … at (x, y)` with its options;
- a test's statements: `set place = e`, `press`, `release`, `hold … for n` and `hold … until c within n`, `tick n`, `expect c`, `expect within n: c`, `screen`, `seed` and `sav`.

**Declarations** keep their own shape: owners, kinds, fields with defaults, callables with parameter defaults, records, unions, enums, tables, assets, rasters and handlers. A handler is core (04:17, 04:28). A table is a declaration whose cells are positions with an expected type (▸ Positions).

## The sugar table

Each row's rewrite carries an **origin**: the span the user wrote and which sugar produced the node (▸ Origins and diagnostics). "Elaboration" marks a conversion that depends on types. The elaborator inserts it as an explicit node, since a syntactic pass cannot know when it applies. The rows cover the inventory's section 1. Rulings ▸ Fifty-fourth round 3 ruled which forms are core and which are rewritten; rulings ▸ Fifty-fifth round 1 ruled the effectful right side. The rest of the rows (`loop`, labels, field and spawn defaults, `if let NAME`, `abs` folding) are this design's, each following an existing rule cited in its notes. `if a, b` is kept core where round 3 listed it as rewritten, since the clause list is core anyway. (**Revision 1 (2026-11-12, review rv41):** said every row was as ruled in round 3.)

| surface | core | kind | notes |
|---|---|---|---|
| `x op= e`, for every operator that has a compound form, with `e` pure | `x = x op e`, with the place `x` evaluated once | rewrite | 04:102 states the equivalence. With `e` pure, the order of reading `x` and evaluating `e` cannot be observed. Diagnostics: ▸ Origins. |
| `x op= e` and `x = e` with `e` an `await`, a spawn, a `proc` call, `rand` or a ring's `pop` (rulings ▸ Fifty-sixth round 1) | `let t = e; x = x op t` (or `x = t`), with `t` a hidden local | rewrite | Rulings ▸ Fifty-fifth round 1, overriding 04:102's "reads `x` before it evaluates `e`" for such an `e`: the right side runs first, so the wait completes or the proc runs before `x` is read, and the read and write fall in one tick. A plain `x = e` needs no `t` unless the place itself has parts to evaluate (an index); the form is shown for uniformity. (**Revision 1 (2026-11-12, review rv41 F1):** new; the row above claimed purity for every `e`.) |
| `a?.b… op= e`, `a?.b… = e` (a write through a chain); a test's `set a?.b… = e`; a call statement `a?.b….f(…)` | with `e` pure: `if let t = a { t.b… = t.b… op e }` (or `= e`), one `let` clause per optional link, in order, in one core `if`; with `e` an `await`, spawn, `proc` call, `rand` or a ring's `pop`: `let v = e;` first, then the same with `v` for `e` | rewrite | Rulings ▸ Fifty-fourth round 9, Fifty-fifth round 1 and Fifty-sixth round 1. (**Revision 3 (2026-11-12, review rv42 B1 and M5, leaf `WTbOg5`):** said one `if let` per link, which the desugarer built as one nested `if` per link and which overflowed the stack at 4000 links; and the effectful list lacked `rand` and `pop`.) A write through a chain "does nothing when it is none" (03:41), which is this `if let`. A pure `e` is not evaluated when the chain is none, which cannot be observed; an effectful `e` always runs, and the chain is tested after it, since `a` can die during a wait. An index in a link is evaluated once, before the test. A test's `set` and a call statement through a chain are the same `if`, its body the `set` or the call on the last link's hidden local (`b?.q.push(1)` is `if let t = b { t.q.push(1) }`), so they too do nothing when a link is none; a call's arguments are evaluated only when every link is there, which cannot be observed, since an argument is pure (D-PROC-IN-EXPRESSION). (**Revision 4 (2026-11-12, review rv43 M4):** new; both kept their `?.` in Core, which no typed-AST place can hold.) A chain's call in an expression (`g = b?.hist.pop() ?? 0`) has no row yet: it awaits a ruling. |
| `clamp(v, lo, hi)` | `min(max(v, lo), hi)` | rewrite | 04:88. `min` and `max` are core built-ins under the one-type rule. Where nested pairwise checking reports differently from today's three-argument report, the convergence stage compares the two (▸ Origins). |
| `if a, b { … }` (test clauses only) | the core `if` with two test clauses | none | Already core. The clause list replaces 02:33's "is `if a && b`", which has the same meaning. |
| `if let NAME { … }` | the clause `let NAME = NAME` | rewrite | The binder is marked as an unwrap-in-place, so the shadowing lints do not see a new name. |
| `let P = e else { … }` | `guard let P = e else { … }` | rewrite | 02:33: "the guard's one-clause form". |
| `let (a, b, c) = (x, y, z)` | the core destructuring `let`: `x`, `y` and `z` are evaluated in order in the scope before the statement, then `a`, `b` and `c` are bound | rewrite | 03:28 ("is sugar"): each name is typed as `let a = x` would type it. Not three `let`s in sequence: `let (gx, gy) = (gy, gx)` is a swap, and `let (p, q) = (1, p)` is D-UNKNOWN-NAME, as today. A component-count mismatch is still reported on the pattern (origin). (**Revision 1 (2026-11-12, review rv41 F2):** was `let a = x; let b = y; let c = z`, which let a later component see an earlier binder.) |
| `let (a, b): v2 = e` | `let t: v2 = e; let a = t.x; let b = t.y`, with `t` a hidden local | rewrite | 03:28. |
| an untyped top-level `let K = 2`, or one whose value folds from literals and such constants (`let S = 60 * 4`; rulings ▸ Fifty-sixth round 2) | its literal, folded exactly (04:82), at each use | rewrite | 04:82. The use keeps the origin `K`, so messages name `K` ("K does not fit u8"). |
| an argument left out, `f(a)` for `f(a, k: u8 = 1)` | the argument slot filled with a reference to the parameter's default | rewrite | 03:75. The default is elaborated once, at its declaration, in the declaration's scope. A type error in a default is reported there, never at each call site. |
| labeled and positional arguments | arguments in parameter order | rewrite | D-ARG-ORDER, D-ARG-TWICE and D-ARG-COUNT are reported by the desugarer, which still sees the surface order. |
| a field left out of a record construction | the field filled with a reference to its default | rewrite | As for parameters. |
| a spawn's arguments | the core spawn, its written arguments in written order, each resolved to its field; no field is filled in | rewrite | 04:36: a spawn evaluates **every** field's default in declaration order in the new actor's scope, overridden fields included, then the written arguments in written order. A default may have effects (a `proc` as its whole, 03:69; one that kills its own actor, 04:36), so filling in only the omitted fields would change what runs. That order is the core spawn's evaluation rule. (**Revision 1 (2026-11-12, review rv41 F3):** spawns were filled in like constructions.) |
| `loop { … }` | `while true { … }` | rewrite | |
| `abs` of a literal | folded exactly, as an operator on literals alone is (04:82, 04:88) | elaboration | A literal-only operation; its result is a literal until it meets a type. |
| a tuple `(a, b)` | a `v2` or `vel2` construction | elaboration | Its type comes from the expected type (03:28). With none, it is D-ANNOTATION-NEEDED. |
| a `Dir` under `+ - * /` and the wrap and saturation forms | a conversion of the `Dir` to its unit `v2`, then the vector row | elaboration | 04:80, 04:81. Comparisons still compare tags. |
| `K.field` for a single actor | a read through K's one live slot | elaboration | 03:44. |
| `.member`, `rand(a, b)`, `~lit` | resolved and typed against the expected type | elaboration | 03 ▸ Inference rule 2; 04:90; 04:96. |
| a literal-only local `var k = 0` | `var k: T = 0`, with `T` found by ▸ Inference that stays | elaboration | |

**What stays core** (rulings ▸ Fifty-fourth round 3):

- `?.` and `??`;
- template strings;
- `guard`;
- `for` over a pool, a protocol, an array, a table or a range;
- `while … max`, `repeat`;
- `race`/`par` and `finally`;
- handlers;
- the `if` expression;
- `match`;
- a chain compared with `==` or `!=`;
- `allow tear { … }` and `suspend … { … }`, each a block with a property.

No expression-level `match` or `if let` is added just so `??` can be written as sugar.

## Origins and diagnostics

Each Core node and each typed-AST node carries an origin: the source span, plus the sugar that produced it, if any (`+=`, a chain write, `clamp`, a destructuring, a default, a top-level constant's use, …).

- **One rule, the core form's** (rulings ▸ Fifty-fourth round 1). A condition is judged once, by the core rule, and that rule chooses the code. The origin supplies only the span (which points at the text the user wrote) and the wording ("in `+=`", "argument k of take (its default)"). Where the sugar's existing message or fix is the more specific or more helpful one, that text becomes the core rule's wording *at that origin*: same condition, same code, better words. An origin never chooses a rule.
- **Known cases to look at,** decided one by one in the convergence stage:
  - compound assignment's D-MIXED-TYPES against the core form's D-NARROWING at the store (`f += p` against `f = f + p`, the handoff's "known and not fixed");
  - compound assignment's remedy, `x += w as u8 (interpreter-checked)`, against the core form's `(x as u16) + w`;
  - `clamp`'s one report over three arguments against nested pairwise reports.
- **The test suite is the oracle, not an authority** (rulings ▸ Fifty-fourth round 2). Programs accepted and refused should stay as they are. Where the new pipeline differs from a test, someone reads the difference, and the test changes when it held the wrong behavior. The commit says so.

## Typing: one entry point

03 ▸ Inference already rules the shape: bidirectional, one pass, no search, no backtracking except the literal-local scan. This section makes it one function.

**`check(e, want)`** is the only way to type an expression. It returns a typed-AST expression. `synth(e)` is `check(e, Nothing)`. `want` is one of:

- **`Exactly(T)`:** a place of type `T` (a binding, an assignment, an argument, a field, a `return`, a cell, …);
- **`Bool`:** a condition (rulings ▸ Fifty-fourth round 5: no implicit truthiness, as in Swift);
- **`Integer`:** an integer of any width and sign, an `Index` or `Row` counting as its integer (`repeat n`, `while … max N`, an index, 03:22);
- **`Unsigned`:** an unsigned integer of any width (`wait n`, question 342);
- **`Nothing`:** no expectation (an operand, a hole, a statement call).

A literal under `Integer` or `Unsigned` takes the smallest type of that kind holding it, as a literal-only local does (`wait 300` is a `u16` count). (**Revision 1 (2026-11-12, review rv41 F8, rulings ▸ Fifty-fifth round 2):** one `Count` want required an unsigned integer everywhere, a refusal no ruling made for `repeat`, `max` or an index.)

Three judges sit inside `check`, and each diagnostic class is emitted by exactly one of them:

1. **`fit(value, want)`:** a typed value meets an expectation. This is the one place where a value meets a place. It owns D-TYPE-MISMATCH, D-NARROWING, D-LITERAL-RANGE into a place, W-INEXACT-LITERAL, question 213's fixed-point-in-an-integer remedy, D-OPTIONAL-RESULT and D-EMIT-MISMATCH (an `emit` argument meeting its payload). It also inserts every implicit conversion the language has, as explicit nodes: a literal given its type and rounded; an integer widened into any integer that holds all its values, whatever the signedness (`w = x`, `u8` into `u16` or `i16`, 04 §6; **Revision 5 (2026-11-12, rulings ▸ Fifty-ninth round 1, leaf `3mBbIM`):** said "a wider integer of the same signedness"), and `fx` into `px`; an `Index` or `Row` read as its integer; a `vel2` widened into a `v2`; a value of kind `K` into a `K?` place; and a table row where its record is expected (03 ▸ Tables, `let s: Foe = foe_kinds.SLIME`, a copy out of ROM; **Revision 2 (2026-11-12, leaf `vO9Q6r`):** this one was missing). No other conversion is implicit. (**Revision 1 (2026-11-12, review rv41):** the list named only the literal and the `vel2` widening.) A value wider than its place is D-NARROWING whatever the position, arguments included (rulings ▸ Fifty-fourth round 6, question 420); the remedy is an explicit `as`, checked by the interpreter.
2. **`operands(op, l, r)`:** two operands meet under an operator, by 04 §6's rows. It owns the one-type rule, a literal adapting to its partner, D-MIXED-TYPES, the operator-row refusals (question 368), vector rows, the `Dir` conversion, shift-count rules and divide-by-zero, and it gives the result type. A range's bounds, `min`/`max`'s arguments and a comparison's sides all go through it. It also owns the unary operators' rules (D-NEGATE-UNSIGNED, `~` and `!`), as `operands(op, e)`. **An operand that needs context is typed from its partner:** `operands` synthesizes each side, and a side that cannot be typed alone (a `.member`, `~lit`, `rand(a, b)`, a tuple) is then checked against the other side's type, so `m == .run`, `.run == m` and `~0 & x` are typed as today. Two such sides together are D-ANNOTATION-NEEDED. (**Revision 1 (2026-11-12, review rv41 F7):** `Nothing` for every operand left these untyped.)
3. **`place(p)`:** a place's type and writability, for an assignment's left side and for `&p` arguments (an `inout` argument takes exactly the parameter's type, 03:75, with no widening).

**Literals** are synthesized with a value-carrying literal type: an integer with its value, a fixed-point number with its value in 256ths after 04 Revision 94's rounding. Arithmetic on literals alone folds exactly (04:82). A literal is given a concrete type where it meets a place (`fit`), a typed partner (`operands`), the target of a cast (`300 as u16` and `-1 as i8` judge the literal against the target, 03:21, so neither is refused), or no context at all (the default: the smallest integer type holding it, unsigned where it is not negative, so `300` is a `u16`; or `fx`, 03:17; **Revision 5 (rulings ▸ Fifty-ninth round 3):** said `u8`). An integer *value* never meets an `fx` or `px` place implicitly: D-TYPE-MISMATCH, remedy `as`, as built (rulings ▸ Fifty-ninth round 2). A built-in generic in its argument (`abs`, `min`, `max`) passes its own `want` to a literal argument, so `abs(300)` is typed as `300` would be there. **No literal type reaches the typed AST** (rulings ▸ Fifty-fourth round 7). So a fold such as `f + (100.0 + 100.0)` is judged by the same `operands` call as any other fold, and fixed-point literals need no special path.

**An `if` expression** pushes `want` into each arm under `check`. Under `synth`, its arms meet in one type, the way an operator's operands do, and that type is what `operands` or `fit` judges; **an `if` whose arms are all literals stays a literal** until its context types it, as one literal does: beside a typed partner `operands` gives it the partner's type, beside another literal it folds as two literals do, value by value (Revision 7), in a place `fit` gives it the place's, each arm checked against that type, and with no context it takes the smallest type holding every arm (**Revision 5 (2026-11-12, rulings ▸ Fifty-ninth round 4, leaf `3mBbIM`):** two literal arms joined at once in the smallest type holding both, so `x += if c { 1 } else { 300 }` with a `u16` `x` met a `u16` only by chance, and with a `u8` `x` was D-MIXED-TYPES rather than D-LITERAL-RANGE at 300). An `if` used as an operand is not judged value by value any more (rulings ▸ Fifty-fourth round 10, overturning 03 Revision 93). A mixed-type `if` operand that is accepted today becomes D-MIXED-TYPES, and the remedy is a cast in one arm.

**Unknown is poison, not a gap.** Unknown appears only where a diagnostic has already been reported, and it silences the checks that follow it so one fault gives one error. A construct the elaborator cannot type is a checker defect, which the elaborator surfaces in debug builds and tests, never a silent Unknown. Where the language leaves a type open, the answer is still D-ANNOTATION-NEEDED (03 ▸ Inference rule 5). This changes how rule 4 ("Unknown, not a guess") is read: its aim, no confident wrong error, stands, but Unknown can no longer stand in for a rule that was never applied. Ruled (rulings ▸ Fifty-eighth round): a type the checker cannot work out is one of three things, each with its outcome: an error in the program (a diagnostic, then Unknown silences what follows), an error in the checker (a defect, failed by the tests), or an expression too indirect to type in one pass (its own diagnostic: D-ANNOTATION-NEEDED where a type is left open, D-NESTING-TOO-DEEP past the depth limit, as Swift says "unable to type-check this expression in reasonable time"). Never a silent Unknown. The survey's 633 Unknown expressions in clean corpus programs (`project/2026-11-12-core-rules-survey.md`) are checker work this rules in scope.

### Positions

Every place an expression appears is one row here, with the `want` the elaborator passes. A position not in this table cannot exist, since the elaborator matches on core forms and each form's typing rule names its children's `want`. This replaces 03:22's and 04:82's per-position lists, which become pointers to this table.

| position | want |
|---|---|
| `let`/`var` with an annotation, at the top level or local; a field default; a parameter default; a test's `set` | `Exactly(T)` |
| `let`/`var` without an annotation; each value of a destructuring `let`; the value of an `if let` or `guard let` clause | `Nothing`, and the binder takes the result (an `if let`/`guard let` value must be optional or a chain, and the binder takes its value type). A literal-only local's type comes from ▸ Inference that stays. |
| an assignment's right side | `Exactly(place type)` |
| an argument of a `fn`, `proc` or built-in; a spawn argument; a construction field; a union payload | `Exactly(parameter or field type)` |
| an `inout` argument `&p` | `place(p)`, whose type must equal the parameter's |
| `return e` | `Exactly(return type)` |
| an array literal's element; an array rule's element; a ring push | `Exactly(element type)` |
| a table cell | `Exactly(column's field type)` |
| a tuple component | `Exactly(component type)` of the expected `v2`/`vel2` |
| an operator's operand; a range bound; `min`/`max` arguments; a chain compared with `==`/`!=` | `Nothing`, then `operands` (a context-needing side typed from its partner) |
| a condition (`if`, `else if`, `guard`, `while`, `wait until`, `when`, a `match` arm's `if` guard, `hold … until c`, `expect c`, `expect within n: c`); an operand of `&&`, `||`, `!` | `Bool` |
| `repeat n`; `while … max N`; an array index; `map NAME[n]` | `Integer` |
| `wait n` | `Unsigned` |
| a test's frame counts: `tick n`, `hold … for n`, `hold … within n`, `expect within n` | a count of frames, as 07 types it today (`Unsigned` unless the checker accepts more; the leaf checks) |
| a shift count | `operands`' shift rule |
| `a ?? d`: `d` | `Exactly(a's value type)`, or a chain or optional of that value type (`b?.hp ?? c?.hp ?? 0`, 03:41), whose own `??` must end in a value |
| an `if` expression's arms | the whole's `want`, or `Nothing` with the one-type join |
| an `emit`'s argument | `Exactly(payload type)`, the payload type fixed by ▸ Inference that stays before the body is elaborated |
| a `match` scrutinee | `Nothing`; each arm's pattern is looked up in its type |
| `for p in e`: `e` | `Nothing`; the form is chosen by the type (range, array, pool, protocol, table) and the binders typed from it |
| `kill e` | `Nothing`; the value must be an actor reference |
| `text e at (x, y)` and its `speed s`; `await say e`, `dialog e choice c`, `fade in/out n`, `menu [ … ]` or `menu targets e` and its `at (x, y)` | as 04 §7 types each operand: text for `e`, `say`, `dialog` and menu items; a position for `at`; a count for `fade` and `speed` |
| a template hole; an `as` operand that is not a literal; a call statement | `Nothing` |
| an `as` operand that is a literal | the cast's target, judged as 03:21 says |
| an `x is .V` subject | `Nothing`, then the variant is looked up in its type |
| a raster band value | `Exactly(band type)` |

(**Revision 1 (2026-11-12, review rv41 F6, F7, F8):** the `match`, `for`, `kill`, `text`, `await say`/`menu`/`dialog`/`fade`, test, `map`, `if let` and destructuring rows were missing; `Count` became `Integer` and `Unsigned`; `emit` arguments were `Nothing`; `??`'s right side could not be optional; a literal `as` operand had no context.) Where a row says "as 04 §7 types it", the elaborator leaf that builds it states the exact `want` in its tests and, if 04 §7 leaves one open, files the question rather than choosing.

## Inference that stays

Two inferences need more than one expression. Both need the types of the expressions they look at (03:94: "An assignment of a typed value promotes it"; 04:30: a binder takes the type of the first typed `emit` value), so neither can be a pass that runs before typing. Both are **the first use of the one entry point:** they call `check(e, Nothing)` on the expressions they inspect, with a quiet diagnostic sink, and record only the types. Then the real elaboration runs and reports, and it reads each answer as if the user had written it, never revisiting a choice (03 ▸ Inference rule 3). No expression is typed by anything but `check`. (**Revision 1 (2026-11-12, review rv41 F4):** said both ran as a pre-pass over the Core, before elaboration, which could not see a typed value's type.)

- **Order.** Event payloads first, on demand: the first time an event's binder type is needed (by a handler body, or by an `emit` whose value is a binder of another event), its `emit`s are inspected in source order, as event_types.rs orders them today. A binder whose event is still being inferred (a relay cycle) contributes nothing to that event, as an untyped literal does. Each answer is kept. Literal-only locals second, per body: the scan of one body runs when elaboration reaches that body, and may ask for an event binder's type (which is then inferred on demand), never the other way round, since a literal-only local never leaves its body.

- **Literal-only locals** (03:94, question 230, Revisions 58, 61, 85 and 89). A forward scan of one body gives `var k = 0` the smallest type holding its initializer, its writes and its steps. A compound assignment of literals is a step, since it is `k = k op lit` (rulings ▸ Fifty-fourth round 8; 03:94's older sentence "never changes the inferred type" is withdrawn). The answer is kept as the local's type, which the real elaboration reads as an annotation. W-WIDENED-LOCAL and D-ANNOTATION-NEEDED still name the declaration.
- **Event payloads** (04:30). An event's payload types are the join of its `emit`s. Where every `emit` passes only literals, the payload takes the smallest type holding all of them, `u8` (or `fx`) by default, and is no longer untyped (rulings ▸ Fifty-fourth round 7). So with `emit Ev(300)`, `on Ev(v) { hp = v }` is D-NARROWING.

## The typed AST

What the elaborator guarantees for a program with no errors, and so what the interpreter and the lowering may assume:

1. **Every expression has a concrete `Type`:** no literal type, no tuple-awaiting-context, no Unknown. The checker builds a typed AST only for a program with no errors. A program with errors gets diagnostics instead, which is already how the interpreter is used (it runs only programs `ldh check` accepts). The CST passes' side tables do not come from this tree (▸ The pipeline), so they exist either way.
2. **Every conversion is a node.** A literal is a constant of its type, already rounded and fitted. A widening (`vel2` into `v2`), a `Dir` made a unit `v2`, an `as` (with whether it is checked), `bool as u8` and a row or enum cast are each explicit. Nothing converts implicitly at run time. Once the interpreter stops wrapping silently (`to_scalar`), a fit the checker has not proved can no longer be stored, because it never reaches the tree.
3. **Every name is resolved:** a local's slot, a parameter's index, an owner field, a root `Actor` field, a global, a built-in. An untyped top-level `let` is already its constant at each use. Resolution is the elaborator's own, over Core, with its own scopes and slots (hidden locals included); it does not read the old checker's `resolutions` table, which it writes instead (▸ The pipeline). Member resolution needs the receiver's type, so it happens inside `check`. (**Revision 1 (2026-11-12, review rv41 F9):** no one owned resolution, and the plan let the elaborator borrow the old walker's.)
4. **Arithmetic says its type.** A binary node carries its operator and the operands' one type (04 §6), or the row it uses: vector, vector-and-scalar, shift (value and count types), a comparison of two different integer types by exact value (04 §6's one exception to the one-type rule, so it has no single operand type), or equality of a non-numeric type. This is 06's `Bin(op, ty)` one layer up. (**Revision 2 (2026-11-12, leaf `vO9Q6r`):** named only the one type and the vector rows.)
5. **Calls are positional and complete.** Every argument is in parameter order, with defaults referenced, and a `fn`, `proc`, task or built-in is told apart by its node.
6. **Every node keeps its origin,** for diagnostics at run time (debug checks name a line) and for the CST passes' side tables.
7. **The declarations come with what the executors need:** each kind's fields with types (the root `Actor` fields included), pool capacities, actor sizes, table contents and asset handles. These are the facts leaf `r1IqLV` found the interpreter re-deriving.

## What this retires

- **In ldh-check, the separate judging paths the inventory counted** (section 2a): `check_value`, `check_mismatch`, the direct `mismatch()` callers, `mixed`, `compound_types`/`compound_value`, `one_type_args`, the range-bound judges, and the per-statement count judges. They become `fit`, `operands` and `place`, plus wording keyed by origin. So do D-LITERAL-RANGE's 17 emission sites.
- **In ldh-interp, the 27 places that decide a type** (inventory section 3):
  - the run-time literal values `Val::IntLit` and `Val::FixedLit`;
  - the second compound-assignment implementation;
  - `bind_args`;
  - `store_like`'s reading of the type from the value already in the place;
  - the `Dir` operator list;
  - the range binder's stand-in.
- **In the design, the per-position lists in 03 and 04,** which now point at ▸ Positions.

**Open after leaf `vO9Q6r` (the typed AST's types), for the elaborator leaves to settle or file as questions:**

- **Hidden nodes** are more than temporaries and default references: an inserted conversion (its operand keeps the CST link, so the side tables record the operand's own type), the second read of `x` in `x op= e` and a chain link tested before a write (copies of one CST node), and a root `Actor` field a kind does not declare. `ldh_ir::ast::Hidden` lists them.
- **Root `Actor` field types**: on a kind with no sprite, `frame`, `anim` and `pal` are D-UNKNOWN-NAME (rulings ▸ Sixty-first round 2; 03 Revision 104); on one with a sprite, `frame` is `Frame(sprite)`, `anim` an optional `Anim(sprite)` and `pal` a palette handle, which 03 should still state.
- **Built-in values** are typed by rulings ▸ Sixty-second round (03 Revision 104, 04 Revision 106): `it` in `any`/`all`'s predicate, `line` in a raster band, `tear`, `lag` and `oam.max_per_line` in a test; `screen`, `fixed`, plain `bg`, `reg`, `oam` and bare `held`/`pressed`/`released` are D-TYPE-AS-VALUE; `alive` is a member only.
- **Declarations** this part's list leaves out: `rng`, `game`, `start`, pools (top-level items), events, rasters, and a scene's settings (`map`, `hud`, `messages`, `sprites cycle`, `voices`). The typed AST models them; `asm` items and `effect` clauses are not modeled yet.
- **A `none` arm in `match`** (`match o { none => … }`) checks clean today, but 03 designs no such arm; the typed AST can hold one (`PatternKind::None`, review rv42 I3). 03 should say whether it is legal.
- **Ring methods** (`push`, `pop`, `top`, `size`, `clear`, 03:40) are calls whose first argument is the ring as a place (`Callee::Ring`, review rv42 I1). `rand` and a ring's `pop` as a whole right side are effectful, as a `proc` call is (rulings ▸ Fifty-sixth round 1).
- **Folded constants** (rulings ▸ Fifty-sixth round 2): an untyped top-level `let` whose value folds exactly from literals and other such constants (04:82) is its constant at each use, so `let S = 60 * 4` inlines as `240`; anything else stays a name. Built in the desugarer (Revision 3).

## Revisions

- **Revision 1 (2026-11-12, review rv41 of `89154f0`, rulings ▸ Fifty-fifth round).** Each change is marked where it was made:
  - an `await`, spawn or `proc` call on a right side runs before the place is read (F1);
  - destructuring evaluates every value before binding (F2);
  - a spawn evaluates every default, then its arguments (F3);
  - the two inferences use `check` with a quiet sink instead of a pre-pass (F4);
  - the side tables are written by the elaborator for every program (F5);
  - missing statements and positions added (F6);
  - context-needing operands typed from their partner, literal casts and generic built-ins, an optional `??` right side, `emit` arguments as `Exactly` (F7);
  - `Count` split into `Integer` and `Unsigned` (F8);
  - resolution is the elaborator's own (F9);
  - `fit`'s implicit conversions listed in full, D-EMIT-MISMATCH and the unary rules given owners, `abs` folding, a chain compared with `==`, `allow tear` and `suspend` given rows, and 03:93 corrected to 03:94.
- **Revision 2 (2026-11-12, leaf `vO9Q6r`, from building the typed AST's types in `ldh_ir::ast`):** guarantee 4 names the comparison, shift and equality rows; `fit` lists the row-as-record conversion; a spawn keeps its arguments in written order (04:36), each resolved to its field, where Revision 1 said field order; the open points above are listed.
- **Revision 3 (2026-11-12, review rv42 of `e5a48b0`, rulings ▸ Fifty-sixth round, leaf `WTbOg5`):** a chain write is one core `if` with a `let` clause per link, and `rand` and a ring's `pop` are effectful right sides (the chain-write row). Built with it, no text changed: folded constants inline (the constant row; the desugarer reuses ldh-check's constant folding, const_values.rs, so it inlines exactly the untyped `let`s today's checker types as integer literals), a spawn statement keeps its pool, a let-else destructuring reports its component count as today, a test's `set place = e` is a place and a value (▸ Positions) instead of a form, a negated constant's literal is a hidden copy so no two Core nodes carry one CST link, and a place read past the depth limit (`b.m.m….hp += 1`, more than 256 segments) is not desugared, as a written read that deep is not; today's checker types both a long place and a long field read with no D-NESTING-TOO-DEEP, which the convergence stage must compare.
- **Revision 4 (2026-11-12, review rv43 of `85f4141`, `9a3c3d1` and `5a50320`, leaf `MFyrrw`):** the chain-write row covers a test's `set` and a call statement through a chain, which kept their `?.` in Core. The Status line said the resolver checks every scope decision the desugarer made; drift.rs checks constant inlining, argument order and `clamp`, not the effectful-right-side decisions. Built with it, no text changed: a constant is not inlined where a root `Actor` field of its name hides it, read bare as a value in an actor (`let flip = true` and `flip` there is the actor's field, as today), though it still is as a field read's base (`flip.x`), as today; a constant folded from a fixed-point zero is fixed-point (`let A = 0.0; let C = A + 1` is 1.0, which today's checker typed as the integer 1 and so accepted in `var r: u8 = C`; it now refuses it, as it refuses a fixed-point literal there, 04:82), and stays a name in Core, as does `let B = A`, the edge Revision 3 left inlined as the integer 0; only an untyped `let` today's checker types is inlined, an integer or one fixed-point literal, so `true`, a string or a char stays a name; a chain write's place records its written root's resolution, as today; and ldh-ir's `Place` is flat, a base and its segments, so a place of any length is dropped without recursion.
- **Revision 5 (2026-11-12, rulings ▸ Fifty-ninth round, leaf `3mBbIM`):** ▸ Typing: `fit` widens an integer into any integer holding all its values, whatever the signedness; a literal with no context takes the smallest type holding it; an integer value into `fx` or `px` stays refused; an `if` of literals stays a literal until its context types it. Built with it, no text changed: `operands`, with each binary node carrying its row; a side that cannot be typed alone checked against its partner's type; literal folding exact, fixed point as an exact fraction.
- **Revision 6 (2026-11-12, leaf `Ntl6rx`):** built, no rule changed: `place(p)` with its five writability codes (a field through an actor reference starts the place again at that actor, `PlaceBase::ActorField`, so the binding's own write rule no longer applies; a test's `set` is typed as a write with no write rule); member reads, `K.field` through K's slot, indexes (an array's own `Index` stays itself, any other index meets `Integer`), `?.` and `??` (a `??` default that is itself optional keeps the whole optional), casts (a literal judged against its target), calls with arguments in parameter order, `&p` arguments of exactly the parameter's type, ring methods with the ring as a place, the generic built-ins (`abs` of a literal folds exactly, `min`/`max` through `operands` as `+`), `rand` by the expected type, template strings, `.member`, tuples, array literals and rules, `x is .V`, names of an owner's field and `self`. One addition to ldh-ir: `ExprKind::Alive` (`r.alive`, `K.alive`: no node said it). `sin` and `cos` take a `u8` byte angle, which builtins.rs does not state; the leaf's report files it. Left as checker defects, each for the leaf or question named in the leaf's report: a read through an optional reference narrowed by flow (no node), a root `Actor` field 03 does not type (`frame`, `pal`, `anim`), a table, protocol or scene read as a value, a sprite's, tileset's, scene's or std module's member, `r?.alive`, a payload variant named without its payload, `is` on an enum, an `as` 04 §6 gives no conversion for (no code refuses one), a variant's payload binding errors, and the built-ins with no fixed signature but `abs`, `sign`, `floor`, `ceil`, `round`, `min`, `max`, `rand`, `sin` and `cos`. Not judged yet: D-SINGLE-KIND-UNGUARDED (the flow walk's guards), D-HOLE-FORMAT (the Core keeps no hole span), D-OPTIONAL-UNCHECKED mid-chain, and D-NEVER-NONE on a link after a link.
- **Revision 7 (2026-11-12, review rv45 of `20244d3`, rulings ▸ Sixtieth round, leaf `7i6aAO`):** ▸ Typing, An `if` expression: an `if` of literals beside another literal folds as two literals do, value by value, as unary minus and a shift by a constant count do (04 Revision 105); its arms met by equality, and now meet by the operator rows' one-type rule, as the text said (`fx` with `px` is `px`). Built with it, no text changed: a constant shift count includes a typed top-level `let` (04 §6 Revision 77), `d + 1` is refused at the `Dir` (04 Revision 103), and several refusals are worded and placed as today's checker words them (a row compared with a literal, a literal `px` does not hold, a parenthesized operand, a shifted literal's type from its place, `min`/`max` as a call).
- **Revision 8 (2026-11-12, review rv46 of `e63e52a` and `a72bee8`, rulings ▸ Sixty-third round, leaf `0kQEMl`):** ▸ Typing, An `if` expression: an `if` of literals is cast value by value, `as` refusing a value its target does not hold and `as!` taking each value's low bits (03 Revision 103). Its folds have no limit on how many values: past 256 pairs an integer fold is a value set, each distinct value kept and the operation computed in a type holding every operand and result; a fixed-point or saturating fold keeps the tree. One fault there is one error. Built with it, no text changed: a mutating ring method in an expression judges its receiver as a write; an array rule's length is checked; `[]` into a ring is the empty ring (`ExprKind::Array` of the ring type); an integer literal cast to fixed point is judged against it; `rand`'s literal bounds take any expected type a literal stands in for (an `Index`, `fx`); an unannotated array of literals takes the type holding every value. Several wordings now match today's checker: a lend through a chain, `min`/`max`'s literal argument, `push`'s, a ring statement's receiver, D-NOT-SINGLE-KIND's span, and an `if` of literals as an index. Added to Revision 6's defects: a field written through an optional reference, a write to a single kind's slot itself (`Walker = one`), `&` against a value parameter and a value against an `inout` one, a method of an `rng` stream, and a table's `len` with no known rows.
- **Revision 9 (2026-11-12, rulings ▸ Sixty-first round 1, 2 and 4 and Sixty-second round, leaf `GIji4V`):** ▸ The core language's expressions gain the chain ring call (`ExprKind::ChainCall`). The built-in values are typed (03 Revision 104, 04 Revision 106); new in ldh-ir: `BuiltinValue::It`, `Line`, `OamMaxPerLine`. The elaborator's `Frame` gains `region` (body, test, raster band), which the statements and declarations leaf sets. A `none =>` arm on an optional is refused (03 Revision 104), and the `match` typing chooses its code. Not built: D-BAND-NOT-TABLE (the band's typing, which knows its lines), `any`/`all` over a protocol's conformers (no typed value for the set yet), and `bg.pal` and `reg`'s members.
- **Revision 10 (2026-11-12, leaf `VCYufn`):** built, no rule changed: every statement and declaration of ▸ The core language into the typed AST, each position under its ▸ Positions `want`, a test per row (`tests/it/core_elab_positions.rs`); `ldh_check::check` gives the typed AST for a program with no error, and shadow mode (`cargo test --workspace --features ldh-check/core-typing`) drops today's checker's emissions at the judges' sites (`src/shadow.rs`, by site as the emission inventory says) and takes the judges' codes from the elaborator. Decided while building, each for review: an `if let NAME` or `guard let NAME` gives the narrowed value a slot of its own (the resolver keeps the name on its binding); a `let` clause whose pattern can fail (`if let .Heal(t) = a`) matches the value's own type, a lone binder unwraps an optional; a `match` arm written as one expression is that call, spawn or `await`, any other (pure) value dropped; `at (x, y)` takes two `u8` tile coordinates, `speed` and `fade` counts and a test's frame counts `Unsigned`; `for (i, a) in pool` binds a `u8` slot index, so ldh-ir's `ForSource::Pool` gained `index`; a pool type is `Type::Pool` (a pool of a protocol, `pool Actor`, has no ldh-ir type yet); a root `Actor` field of a spriteless kind is typed `u8` (`frame`, `anim`) until 03 types it (rulings ▸ Sixty-first round 2 makes reading one an error). Rulings ▸ Sixty-first round 1 is applied: a `none` arm of a `match` on an optional is D-TYPE-MISMATCH at the pattern (`expected B in a match pattern, found none`). Not built, each a recorded defect or a gap: a table's cells and a raster's bands (the Core holds no body for either, `ItemBody::Other`), a scene's settings, `game`, `start`, rng seeds, a sprite's frame count and a kind's hitbox in the declarations; event payload types are today's event_types.rs's until the inference leaf, and a literal-only local takes its literal's default type there.
- **Revision 11 (2026-11-12, leaf `KVxl2Z`):** ▸ Inference that stays is built in the elaborator, no rule changed but the order of the event payloads, which reads: "on demand … a binder whose event is still being inferred (a relay cycle) contributes nothing to that event". Taken literally, `on A(a) { emit B(a) }`, `on B(b) { emit A(b) }` and `emit A(w)` would leave `B` untyped once memoized, where today's checker types both (`tests/it/event_binders.rs`); and an inference started from a deep `emit` would stack a quiet body on the loud walk. So every event is inferred before the first body is elaborated loud, by event_types.rs's worklist with `check` in place of today's walk (`elab/infer_events.rs`): each body holding an `emit` once in source order, then a handler again whenever the event it binds changes type; a binder not yet typed contributes nothing until it is. A position no typed value reaches takes the smallest type holding its literals (04 Revision 98), so `emit Ev(300)` alone types `Ev(u16)`. Literal-only locals (`elab/infer_locals.rs`): one walk per body finds each literal-only declaration and its writes by resolver slot; literals and steps type it before the body; a typed write or `&k` against an `inout` makes a quiet pass of the body first, joining each value's type as the pass reaches it, and the loud pass reads the answer as an annotation, with W-WIDENED-LOCAL and D-ANNOTATION-NEEDED at the declaration; a read of a local that is D-ANNOTATION-NEEDED is Unknown after it. Differences from today's checker, for the convergence leaf: the local has one type at every use, where today's has the type of the last typed write the walk passed (`rv20_fixes::a_second_typed_assignment_joins_the_first`, `pin_a_value_reading_another_name_is_no_step`); a literal-only payload is typed, so the `events` help topic's `score += points` with a `u16` score and `emit Scored(10)` is D-MIXED-TYPES under shadow mode.
