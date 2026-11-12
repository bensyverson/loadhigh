# LoadHigh: the core language, desugaring and the typed AST

Part of the [LoadHigh design](../2026-11-07-loadhigh-design.md). This part defines how the checker gets from syntax to something both executors run. It has four parts:

- **the core language:** a small set of forms, each with one typing rule and one evaluation rule;
- **the sugar table:** what every surface form desugars to;
- **the typing entry point:** the one function every expression position goes through;
- **the typed AST:** the checker's output, which the interpreter runs and the lowering reads.

Parts 03 and 04 still say what each rule *is*. This part says where each rule is *applied*, so that no syntactic position can skip one.

**Status (2026-11-12, thirty-second session):** designed under rulings ▸ Fifty-fourth round. Nothing here is built yet. The plan is `project/2026-11-12-core-language-plan.md`. Why this exists: `project/2026-11-12-desugaring-and-typed-ir.md` (the reviews rv33 to rv40 kept finding the same defect, a rule that some position never applies) and the inventory it rests on, `project/2026-11-12-sugar-inventory.md`.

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
  - for now, the effects pass, the optional-flow walk, exclusivity and the CFG checks. Each node of the typed AST keeps its origin, and the checker derives today's `expr_types` and `resolutions` side tables from the typed AST, keyed by origin, so those passes keep working unchanged. Moving them onto the typed AST is later work (the plan's last stage).

## The core language

The core is what the elaborator types and the interpreter runs. Each form has one typing rule (▸ Typing) and one evaluation rule (04).

**Expressions.** Each one is pure (04:100):

- a literal, as written (integer, fixed-point, `true`/`false`, `none`, a string);
- a template string, a `text` whose holes are evaluated when shown (03:57). It is core because its holes cannot be moved into temporaries at its position;
- a name: a local, a parameter, an owner's field, a root `Actor` field, a top-level declaration or a built-in;
- a field read `e.f`, an index `e[i]`, an optional link `e?.f` (core: its value is an optional, which only a chain may carry, 03:41), and `a ?? d`;
- a unary or binary operator, including the wrapping and saturating ones, comparisons and `&&`/`||`;
- `e as T` and `e as! T`;
- an `if` expression (`if c { a } else { b }`);
- a call of a `fn`, `proc` or built-in, with arguments in parameter order (▸ The sugar table: labels and defaults are gone by then);
- a record construction, a union variant, a `v2`/`vel2` construction, an array literal and an array rule `[for i in A..B: e]`;
- `x is .V`;
- a spawn (a right-hand side only, 02:27) and `await t(…)` (a right-hand side only).

**Statements:**

- `let`/`var` of one binder;
- an assignment `place = e`;
- a call statement;
- `if` with a list of clauses: each clause is a test or a `let` binder, there is one `else`, and the clauses run in order (04:100, Revision 49). Keeping a clause list in the core is how the one `else` stays shared;
- `guard CLAUSES else { … }`, whose binders escape into the rest of the block;
- `match`;
- `while c max N`;
- `repeat n`;
- `for` over a range, an array, a pool or a protocol's live actors, or a table (each its own core form: pool iteration's kill rule, 04:34, and the loop-must-wait exemptions, 04:46, belong to the form);
- `return`;
- the waits (`wait n`, `wait until c`, `wait press b`, `yield`);
- `race`/`par` with `finally`;
- `emit`, `kill`, `goto`, `suspend others`, `cut`;
- a test's `expect`.

**Declarations** keep their own shape: owners, kinds, fields with defaults, callables with parameter defaults, records, unions, enums, tables, assets, rasters and handlers. A handler is core (04:17, 04:28). A table is a declaration whose cells are positions with an expected type (▸ Positions).

## The sugar table

Each row's rewrite carries an **origin**: the span the user wrote and which sugar produced the node (▸ Origins and diagnostics). "Elaboration" marks a conversion that depends on types. The elaborator inserts it as an explicit node, since a syntactic pass cannot know when it applies. The rows are the inventory's section 1 as ruled in rulings ▸ Fifty-fourth round 3.

| surface | core | kind | notes |
|---|---|---|---|
| `x op= e`, for every operator that has a compound form | `x = x op e`, with the place `x` evaluated once | rewrite | 04:102 already states the equivalence. Since expressions are pure (04:100), reading the place twice and evaluating it once cannot be told apart. The desugarer relies on that and records it as its precondition. Diagnostics: ▸ Origins. |
| `a?.b… op= e`, `a?.b… = e` (a write through a chain) | `if let t = a { t.b… = t.b… op e }` (or `= e`), one `if let` per optional link | rewrite | Rulings ▸ Fifty-fourth round 9. A write through a chain "does nothing when it is none" (03:41), which is this `if let`. |
| `clamp(v, lo, hi)` | `min(max(v, lo), hi)` | rewrite | 04:88. `min` and `max` are core built-ins under the one-type rule. Where nested pairwise checking reports differently from today's three-argument report, the convergence stage compares the two (▸ Origins). |
| `if a, b { … }` (test clauses only) | the core `if` with two test clauses | none | Already core. The clause list replaces 02:33's "is `if a && b`", which has the same meaning. |
| `if let NAME { … }` | the clause `let NAME = NAME` | rewrite | The binder is marked as an unwrap-in-place, so the shadowing lints do not see a new name. |
| `let P = e else { … }` | `guard let P = e else { … }` | rewrite | 02:33: "the guard's one-clause form". |
| `let (a, b, c) = (x, y, z)` | `let a = x; let b = y; let c = z` | rewrite | 03:28 ("is sugar"). A component-count mismatch is still reported on the pattern (origin). |
| `let (a, b): v2 = e` | `let t: v2 = e; let a = t.x; let b = t.y`, with `t` a hidden local | rewrite | 03:28. |
| an untyped top-level `let K = 2` | its literal at each use | rewrite | 04:82. The use keeps the origin `K`, so messages name `K` ("K does not fit u8"). |
| an argument left out, `f(a)` for `f(a, k: u8 = 1)` | the argument slot filled with a reference to the parameter's default | rewrite | 03:75. The default is elaborated once, at its declaration, in the declaration's scope. A type error in a default is reported there, never at each call site. |
| labeled and positional arguments | arguments in parameter order | rewrite | D-ARG-ORDER, D-ARG-TWICE and D-ARG-COUNT are reported by the desugarer, which still sees the surface order. |
| a field left out of a construction or spawn | the field filled with a reference to its default | rewrite | As for parameters. 04:36's order (defaults, then arguments) is the evaluation rule of the core spawn. |
| `loop { … }` | `while true { … }` | rewrite | |
| a tuple `(a, b)` | a `v2` or `vel2` construction | elaboration | Its type comes from the expected type (03:28). With none, it is D-ANNOTATION-NEEDED. |
| a `Dir` under `+ - * /` and the wrap and saturation forms | a conversion of the `Dir` to its unit `v2`, then the vector row | elaboration | 04:80, 04:81. Comparisons still compare tags. |
| `K.field` for a single actor | a read through K's one live slot | elaboration | 03:44. |
| `.member`, `rand(a, b)`, `~lit` | resolved and typed against the expected type | elaboration | 03 ▸ Inference rule 2; 04:90; 04:96. |
| a literal-only local `var k = 0` | `var k: T = 0`, with `T` written by the inference pre-pass | elaboration | ▸ Inference that stays. |

**What stays core** (rulings ▸ Fifty-fourth round 3):

- `?.` and `??`;
- template strings;
- `guard`;
- `for` over a pool, a protocol, an array, a table or a range;
- `while … max`, `repeat`;
- `race`/`par` and `finally`;
- handlers;
- the `if` expression;
- `match`.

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
- **`Count`:** an unsigned integer of any width (`repeat n`, `while … max N`, `wait n`, an index);
- **`Nothing`:** no expectation (an operand, a hole, a statement call).

Three judges sit inside `check`, and each diagnostic class is emitted by exactly one of them:

1. **`fit(value, want)`:** a typed value meets an expectation. This is the one place where a value meets a place. It owns D-TYPE-MISMATCH, D-NARROWING, D-LITERAL-RANGE into a place, W-INEXACT-LITERAL, question 213's fixed-point-in-an-integer remedy and D-OPTIONAL-RESULT. It also inserts the explicit conversions: a literal given its type and rounded, and a `vel2` widened into a `v2`. A value wider than its place is D-NARROWING whatever the position, arguments included (rulings ▸ Fifty-fourth round 6, question 420); the remedy is an explicit `as`, checked by the interpreter.
2. **`operands(op, l, r)`:** two operands meet under an operator, by 04 §6's rows. It owns the one-type rule, a literal adapting to its partner, D-MIXED-TYPES, the operator-row refusals (question 368), vector rows, the `Dir` conversion, shift-count rules and divide-by-zero, and it gives the result type. A range's bounds, `min`/`max`'s arguments and a comparison's sides all go through it.
3. **`place(p)`:** a place's type and writability, for an assignment's left side and for `&p` arguments (an `inout` argument takes exactly the parameter's type, 03:75, with no widening).

**Literals** are synthesized with a value-carrying literal type: an integer with its value, a fixed-point number with its value in 256ths after 04 Revision 94's rounding. Arithmetic on literals alone folds exactly (04:82). A literal is given a concrete type where it meets a place (`fit`), a typed partner (`operands`) or no context at all (the default: `u8`, or `fx`, 03:17). **No literal type reaches the typed AST** (rulings ▸ Fifty-fourth round 7). So a fold such as `f + (100.0 + 100.0)` is judged by the same `operands` call as any other fold, and fixed-point literals need no special path.

**An `if` expression** pushes `want` into each arm under `check`. Under `synth`, its arms meet in one type, the way an operator's two literals do, and that type is what `operands` or `fit` judges. An `if` used as an operand is not judged value by value any more (rulings ▸ Fifty-fourth round 10, overturning 03 Revision 93). A mixed-type `if` operand that is accepted today becomes D-MIXED-TYPES, and the remedy is a cast in one arm.

**Unknown is poison, not a gap.** Unknown appears only where a diagnostic has already been reported, and it silences the checks that follow it so one fault gives one error. A construct the elaborator cannot type is a checker defect, which the elaborator surfaces in debug builds and tests, never a silent Unknown. Where the language leaves a type open, the answer is still D-ANNOTATION-NEEDED (03 ▸ Inference rule 5). This changes how rule 4 ("Unknown, not a guess") is read: its aim, no confident wrong error, stands, but Unknown can no longer stand in for a rule that was never applied. The convergence stage measures this. Ben has not ruled on it yet; it is one of the plan's questions for him.

### Positions

Every place an expression appears is one row here, with the `want` the elaborator passes. A position not in this table cannot exist, since the elaborator matches on core forms and each form's typing rule names its children's `want`. This replaces 03:22's and 04:82's per-position lists, which become pointers to this table.

| position | want |
|---|---|
| `let`/`var` with an annotation, at the top level or local; a field default; a parameter default; a test's `set` | `Exactly(T)` |
| `let`/`var` without an annotation | `Nothing`, and the binder takes the result. A literal-only local's type comes from the pre-pass. |
| an assignment's right side | `Exactly(place type)` |
| an argument of a `fn`, `proc` or built-in; a spawn argument; a construction field; a union payload | `Exactly(parameter or field type)` |
| an `inout` argument `&p` | `place(p)`, whose type must equal the parameter's |
| `return e` | `Exactly(return type)` |
| an array literal's element; an array rule's element; a ring push | `Exactly(element type)` |
| a table cell | `Exactly(column's field type)` |
| a tuple component | `Exactly(component type)` of the expected `v2`/`vel2` |
| an operator's operand; a range bound; `min`/`max` arguments | `Nothing`, then `operands` |
| a condition (`if`, `else if`, `guard`, `while`, `wait until`, `when`); an operand of `&&`, `||`, `!` | `Bool` |
| `repeat n`; `while … max N`; `wait n`; an array index | `Count` |
| a shift count | `operands`' shift rule |
| `a ?? d`: `d` | `Exactly(a's value type)` (03:41) |
| an `if` expression's arms | the whole's `want`, or `Nothing` with the one-type join |
| an `emit`'s argument | `Nothing`; the event's payload type is the join (▸ Inference that stays) |
| a template hole; an `as` operand; a call statement | `Nothing` |
| an `x is .V` subject | `Nothing`, then the variant is looked up in its type |
| a raster band value | `Exactly(band type)` |

## Inference that stays

Two inferences need more than one expression. Both run as a pre-pass over the Core, before elaboration, and both write their answer as if the user had written it. Elaboration then never revisits a choice (03 ▸ Inference rule 3).

- **Literal-only locals** (03:93, question 230, Revisions 58, 61, 85 and 89). A forward scan of one body gives `var k = 0` the smallest type holding its initializer, its writes and its steps. A compound assignment of literals is a step, since it is `k = k op lit` (rulings ▸ Fifty-fourth round 8; 03:93's older sentence "never changes the inferred type" is withdrawn). The answer is written into the Core as an annotation. W-WIDENED-LOCAL and D-ANNOTATION-NEEDED still name the declaration.
- **Event payloads** (04:30). An event's payload types are the join of its `emit`s. Where every `emit` passes only literals, the payload takes the smallest type holding all of them, `u8` (or `fx`) by default, and is no longer untyped (rulings ▸ Fifty-fourth round 7). So with `emit Ev(300)`, `on Ev(v) { hp = v }` is D-NARROWING.

## The typed AST

What the elaborator guarantees for a program with no errors, and so what the interpreter and the lowering may assume:

1. **Every expression has a concrete `Type`:** no literal type, no tuple-awaiting-context, no Unknown. The checker builds a typed AST only for a program with no errors. A program with errors gets diagnostics instead, which is already how the interpreter is used (it runs only programs `ldh check` accepts).
2. **Every conversion is a node.** A literal is a constant of its type, already rounded and fitted. A widening (`vel2` into `v2`), a `Dir` made a unit `v2`, an `as` (with whether it is checked), `bool as u8` and a row or enum cast are each explicit. Nothing converts implicitly at run time. Once the interpreter stops wrapping silently (`to_scalar`), a fit the checker has not proved can no longer be stored, because it never reaches the tree.
3. **Every name is resolved:** a local's slot, a parameter's index, an owner field, a root `Actor` field, a global, a built-in. An untyped top-level `let` is already its constant at each use.
4. **Arithmetic says its type.** A binary node carries its operator and the operands' one type (04 §6), or the vector-and-scalar row it uses. This is 06's `Bin(op, ty)` one layer up.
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

## Revisions

None yet.
