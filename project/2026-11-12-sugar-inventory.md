# Sugar inventory: desugaring, checker positions, interpreter re-derivations

Research for the desugar / one-entry-point / typed-IR design. Repo state: working tree of
2026-11-12 (HEAD `d0c39ca` plus the uncommitted rv36/dir_vec changes in the git status).
Design citations are `part:line` (the design files are one paragraph per line, so a line is
a paragraph; quotes are verbatim). Code citations are `file:line` under
`crates/ldh-check/src/` (checker) or `crates/ldh-interp/src/` (interpreter).

**Probes.** Every "silent" claim in section 2 was run, not read: the current tree built with
`CARGO_TARGET_DIR=<scratch>/target cargo build -q -p ldh`, then `ldh check` on four probe
programs in `<scratch>/probe/p{1..4}.ldh` (scratch =
`/private/tmp/claude-501/-Users-ben-git-loadhigh/fc019220-14d5-4c22-a13e-9157fc55a557/scratchpad`).
Each probe puts the same three faults into a `u8` position: `1.5` (fixed in an integer
place, q213), `300` (D-LITERAL-RANGE), a `u16` `w` (D-NARROWING / D-MIXED-TYPES).
`target/debug/ldh` in the repo was stale (built 07:52, before leaf `3gw6qr`), so use a fresh
build when re-running.

---

## 1. Sugar forms

"Stated?" = does the design already state it as an equivalence. "Blocks pure desugaring" =
a rule the surface form has that its core form would not (or vice versa), so a rewrite must
carry an origin tag or the rule must move.

### 1a. Assignment and arithmetic

| surface | design meaning (cite) | core form | stated? | blocks pure desugaring |
|---|---|---|---|---|
| `x op= e` for `+= -= *= /= %= &= \|= ^= <<= >>= +\|= -\|= +%= -%= *%=` | "**Compound assignment `x op= e` is exactly `x = x op e`** … it is legal where `x op e` is legal and has `x`'s type, and nothing is converted" (04:102); same in 03:21, 03:93 ("A compound assignment of literals is a step, since `x op= e` is exactly `x = x op e`"); `+%=` etc. "exist because `x op= e` is `x = x op e`" (04:102); `x +\|= e` is `x = x +\| e` (04:122), `x +%= e` is `x = x +% e` (04:124) | `x = x op e` | **yes**, explicitly, several times | (1) **Diagnostics differ from the core form.** Core `x = x + w` (u8, u16) gives D-MIXED-TYPES at `x + w` with a lossless remedy `(x as u16) + w`; the compound gives D-MIXED-TYPES at the statement with the remedy `x += w as u8 (interpreter-checked)` — "this part's reading of the remedy rule" (04:102; built mixed_types.rs:350-373). (2) Where the operands meet in a type other than the place's (`f += p`, `vel += pos`, `vel += d`), the core form is D-NARROWING / D-TYPE-MISMATCH at the store; the compound is D-MIXED-TYPES with remedy "add a vel2 to vel, or make vel a v2" (04:56 Rev 85, 04:79, 04:80; mixed_types.rs:381-416). (3) The place is written once in the source; the core form reads it twice. Expressions are pure (03 Callables; 04:100), so double evaluation of an index is unobservable except through debug checks, but a chained place `b?.hp -= 1` "does nothing when it is none" (03:41) — the core form `b?.hp = b?.hp - 1` is refused (D-OPTIONAL-RESULT on the right side). (4) Order: "It reads `x` before it evaluates `e`" (04:102) — matches the core form. (5) Literal-only local steps: `x += 300` steps the local like `x = x + 300` (03:93 Rev 89) — matches. |
| `-x`, `~x` on a literal | `~` on a literal "flips within the place's type" / the partner's type (04:96); `-` on unsigned is D-NEGATE-UNSIGNED (04:69) | none (context-typed primitive) | no | `~0` has no single core value: its value depends on the expected type (04:96, Rev 82/84). It is literal typing (1c), not sugar. |
| `clamp(v, lo, hi)` | "`clamp(v, lo, hi)` is `min(max(v, lo), hi)`" (04:88) | `min(max(v, lo), hi)` | **yes** | One-type check is over all three args at once, remedy casts every arg (04:68 Rev 87: "In `min`/`max`/`clamp`/`rand` every argument is cast to the one type holding them all"); nested `min(max(..))` would report pairwise. `v` evaluated once either way (pure). |
| `min(a, b)`, `max(a, b)` | "take one type for every argument, literals adapting … D-MIXED-TYPES as for `+`" (04:88) | a binary operator node with `+`'s operand rule | partly ("as for `+`") | none beyond the remedy text naming the call. |
| `abs`, `sign` | `abs` keeps its type, overflow checked; `sign(x)` is `i8` (04:88, 04:92) | builtin calls | no | not sugar. |
| `rand(a, b)` | "types as a literal does" (04:90) — takes the expected type | builtin with an expected type | no | Its type comes from context like a literal: needs the expected-type entry point, not a rewrite. Also a proc-level effect: only a whole right-hand side (03:73). |
| `a .. b`, `a ..= b` | "A range's two bounds meet as the operands of `+` do" (04:62) | a pair of integers of one type, iterated by `for` | partly | A range is not a value ("a range outside a `for`" is Unsupported in the interpreter, arith.rs:69); it exists only as `for`'s iteration and `[for i in A..B: e]`. |
| `x ?? d` | "`a ?? d` is `a`'s value type when `d` is not optional, and optional when `d` is … `d` is typed against `a`'s value type … `d` runs only when `a` is none" (03:41, Rev 82) | `if let t = a { t } else { d }` — but `if let` is a statement and an `if` expression's condition "stays one expression" (02:33), so the core needs an expression-level `match`/`if let` | no | (1) D-NEVER-NONE "`?? 0` is never used", fixable by dropping it (03:41) names the sugar. (2) "a proc or ring call heading the chain on the left of a `??` that is a whole right-hand side counts as that right-hand side" (03:41) — a rule about the surface position. (3) the core form has no expression-level binder today. |
| `a?.b`, `a?.b.c`, `a?.f()` | "when a link is none the rest is skipped. A chain's type is its last member's made optional, flattened" (03:41) | `match a { none => none, some t => t.b }` per link | no | (1) A chain ending in a non-reference value is "an optional value, used up where it stands" and refused when stored (D-OPTIONAL-RESULT) — the core form would need optional values, which the type system forbids (`u8?` is D-OPTIONAL-VALUE, 03:41). (2) Writes through a chain (`walkers[0]?.squashed = true`, `b?.hp -= 1`) are a conditional statement, "a may-write for effects and exclusivity" (03:41). (3) `chain == v` "means present and equal; two nones are equal" (03:41) — a dedicated comparison rule. (4) D-NEVER-NONE on `?.` with fix `write b.vx` (03:41). |

### 1b. Control and binding

| surface | design meaning (cite) | core form | stated? | blocks pure desugaring |
|---|---|---|---|---|
| `if a, b { }` (test clauses) | "`if a, b { … }`, a chain of plain tests, is `if a && b { … }`" (02:33) | `if a && b` | **yes** | none for tests alone (`&&` short-circuits, 04:100). |
| `if let b, b.hp < 3, let t = nearest(b) { } else { }` (mixed clauses) | clauses "evaluated … left to right, each only when every clause before it held, so a call in a later clause runs conditionally and D-PROC-IN-EXPRESSION offers no hoist there" (04:100, Rev 49) | nested `if let` / `if` with the `else` block duplicated, or a jump to one `else` | no | (1) The single `else` is shared by every clause; nesting duplicates it (code size, and `else if` chains). (2) Hoisting rule for D-PROC-IN-EXPRESSION is stated per clause position (04:100). |
| `if let NAME { }` (unwrap in place) | "`let NAME` (the optional `NAME` unwrapped under its own name, `if let b { … }`)" (02:33) | `if let NAME = NAME { }` | effectively | D-NEVER-NONE on a name already narrowed (03:41) names the clause; shadowing rules (D-SHADOWS-*) would see a new binder in the core form. |
| `guard CLAUSES else { … }` | "**`guard CLAUSES else { … }`** is a statement … `let x = e else { … }` stays, as the guard's one-clause form" (02:33) | `if !(CLAUSES) { else-block }` with the clauses' binders in scope after it | partly ("the guard's one-clause form") | Binders escape into the enclosing block — no `if` form does that; the else block must not fall through (checked). Needs a core `guard`/`let-else`, or CPS of the rest of the block. |
| `let P = e else { … }` | covers a fallible spawn and `ring.pop()` (02:31) | `guard let P = e else { … }` | **yes** (02:33) | as `guard`. |
| `let (a, b, c) = (1, 2, 3)` | "**A destructured tuple is several variables, not a tuple** … `let (a, b, c) = (1, 2, 3)` is sugar that declares three locals … Each binder takes its component's type as a separate `let` would" (03:28) | `let a = 1; let b = 2; let c = 3` | **yes** ("is sugar") | D-TYPE-MISMATCH on a count mismatch "expected 2 components in let (x, y), found 3 components" (03:28) names the pattern. With an annotation, `let (a, b): v2 = (1, 2)` destructures a `v2` (03:28) — different rewrite (`let t: v2 = …; let a = t.x; …`). |
| `match e { … }` | "`match` is a statement in edition 1" (02:35); exhaustive (03:33) | primitive `Switch` (06:45 `Term := … Switch(v, [(k, b)])`) | — | Core; not sugar. A `none =>` arm on a pool subscript is legal (03:41). |
| `x is .V` | "a boolean test of the tag alone" (03:36) | tag comparison | no | variant must be one of `x`'s type (D-UNKNOWN-NAME / D-TYPE-MISMATCH). |
| `if c { a } else { b }` as an expression | "An `if` expression's values each expect the whole's type, and the literals among them take it" (03:103, Rev 84, 86, 93) | `Select(c, a, b)` (a typed core node), or a statement-level `if` assigning a temp | no | **Large.** (1) As an operand beside a typed value, an `if` with no one type "is judged value by value, as the operand would be" (03:103 Rev 93): each arm meets the partner separately. (2) Into a place, each arm draws its own D-TYPE-MISMATCH / D-NARROWING / D-LITERAL-RANGE (03:103 Rev 86). (3) As a shifted literal it is "recognized by this rule alone, not typed" (04:94 Rev 80). (4) A chained arm makes the whole optional (03:41). A pushed-down rewrite (`x = if c {a} else {b}` → `if c { x = a } else { x = b }`) reproduces (2) exactly and (1) for statements, but not as a sub-expression operand. |
| `for x in a..b { }` | binder typed by the bounds' one type; `for i in 0..N` (loop_binders.rs:91) | `var x = a; while x < b max (b-a) { …; x +%= 1 }` | no | Exempt from D-LOOP-WITHOUT-WAIT (04:46, "`repeat n` and `for` over an array or pool are exempt (bounded)"); the binder is block-scoped and not writable; the bound is static. A rewrite to `while` loses the exemption unless tagged. |
| `for b in pool`, `for r in table`, `for c in Protocol`, `for x in array` | pool: "iterates the slots live *at loop entry* and **skips a slot killed earlier in the same tick**" (04:34); protocol: every conformer, kinds in declaration order (03:48) | iteration primitive over a slot list | no | Kill-during-iteration semantics (04:34) are not expressible with an index loop over the pool without a snapshot. Keep as a core loop form. |
| `[for i in A..B: e]` (array rule) | "An array may be written as a rule" (02:30; 03:38); `A..B` only, never `..=` | an array value computed at compile time (top-level) or a loop filling a temp | no | It is an expression; its element type expects the array's element type (array_rule.rs:44). |
| `repeat n { }` | bounded, exempt from loop-must-wait (04:46) | counted loop | no | exemption as `for`. |
| `while c max N { }` | "`max N` counts per entry to the loop"; interpreter stops at N+1 (03:71; 04:46); `max` takes an expression (02:45) | `while c` + a hidden counter and debug check | no | The counter is the interpreter's alone (the ROM does not count, 03:71); `ldh budget` reads N. Keep `max` as an annotation on the core loop. |
| `loop { }` | — | `while true` | no | trivially. |

### 1c. Literals, construction and calls

| surface | design meaning (cite) | core form | stated? | blocks pure desugaring |
|---|---|---|---|---|
| untyped integer / fixed literal | "takes the context's type" (04:82); "an integer literal takes the type the context needs (`u8` by default); a literal with a point is `fx` unless the context asks for `px`" (03:17); on literals alone "an operation is exact, within 64 bits" (04:82) | `Lit(value, T)` with `T` filled by the checker; or an explicit `Conv(lit, T)` | partly | Not desugarable syntactically: the type is a checker output. A fold of literals is exact and typed only where it meets a place or a typed partner (04:82, Rev 94). |
| untyped top-level `let K = 2` | "**An untyped top-level `let` of literals is its literal at each use** and adapts as a literal does" (04:82) | inline the literal at each use (macro-like) | **yes** ("is its literal at each use") | Diagnostics name `K`, not the literal ("K does not fit u8", probe p2:34). |
| literal-only local `var k = 0` | "literal-only initializers default to `u8` / `fx`, with the first use that needs a wider type promoting the inference *at the declaration*"; smallest consistent type over its steps (03:93, q230, Rev 58, 61, 85, 89) | `var k: T = 0` with `T` written by the checker | no (it is inference) | A one-pass forward scan, "the one exception" to no-backtracking (03:100). D-ANNOTATION-NEEDED and W-WIDENED-LOCAL name the declaration (03:93). Desugar result: an annotation the checker inserts, after which the local is ordinary. |
| tuple `(a, b)` as a vector | "A tuple takes its type from its context … A tuple is only ever a `v2` or a `vel2`" (03:28) | `v2(a, b)` / `vel2(a, b)` construction | no | `let p = (1, 2)` is D-ANNOTATION-NEEDED (03:28): the rewrite needs the expected type. |
| `Dir` in arithmetic | "`Dir` with a `v2`, a `vel2` or a `Dir`, under `+` and `-`: that vector's sum with a unit `v2`"; `Dir * s` a `v2` (04:80, 04:81) | `dir_vec(d)` (a `v2` from the tag, `up` (0,-1)…) then vector arithmetic | **yes** ("a unit `v2`") | A comparison still compares tags (04:80 Rev 96), so the conversion is inserted only under `+ - * /` and wrap/sat forms. `d + 1` is D-TYPE-MISMATCH (04:86). A typed conversion node, not a syntactic rewrite. |
| `Name(field: v, …)` construction, omitted fields default | "omitted fields take their defaults" (02:25); "The same rule binds a record construction's fields, a spawn's fields and a union variant's payload" (03:74) | full positional construction with every field | partly | Default is evaluated at the top level, "where no parameter is in scope" (03:75). |
| labeled / positional args | "Positional arguments come first, then labeled ones … D-ARG-ORDER … D-ARG-TWICE … D-ARG-COUNT" (03:74) | positional call in parameter order | no | the diagnostics are about the surface order. |
| parameter default `k: u8 = 1` | "an argument of every call that leaves it out, evaluated where no parameter is in scope … held to its parameter's type as a field default is" (03:75, Rev 95) | insert the default expression at each call | **yes** ("an argument of every call that leaves it out") | Type errors in the default should report once at the declaration, not at every call site; name resolution is the declaration's scope, not the caller's. |
| field default `hp: u8 = 3` | "Actor fields reset to their defaults on every spawn; spawn arguments override" (03:88) | spawn = reserve slot, store each default, then each argument | partly | "A default that kills its own actor … the defaults end there, that field and every one below it keeping its zero" (04:36, Fifty-third round 4) — an ordering rule. |
| `spawn K(args) in pool` | "**A spawn reserves its slot at the statement:** … its fields set (defaults, then the arguments), and the reference returned … `let … else` is decided there" (04:36); `Kind?` without `else` (02:27) | `Spawn` primitive (06:43 `Op := … Spawn`) | — | core op; a right-hand side, never a sub-expression (02:27). |
| table rows / cells `SLIME: 12 5 2` | "a ROM array of records with named rows … Row names are an implicit enum `foe_kinds.Row`" (03:39) | `let T: R[n] = [R(hp: 12, …), …]` plus an enum of rows | no | Cells are not expressions in the grammar (a literal, a negated number, a top-level `let` name, a member, a nested tuple cell; table.rs:101). |
| template string `"{n:03} hp"` | "a `text` whose holes are typed expressions evaluated **when shown** … A template stored in a variable or passed to a task keeps *references* to its holes' sources" (03:57) | a `Text(rom_ptr, [hole sources])` value | no | Holes are re-evaluated at show time, so they cannot be hoisted into temps at the template's position — not desugarable to concatenation. Format check per hole (holes.rs:113). |
| `K.field` (single actor) | "the single live actor of kind K" resolved by the checker (02:49; 03:44) | `K.slot0.field` | no | debug error when no instance is live (03:44). |

### 1d. Time, events and handlers

| surface | design meaning (cite) | core form | stated? | blocks pure desugaring |
|---|---|---|---|---|
| `wait n` | count unsigned; `wait 0` D-WAIT-ZERO; 0 at run time a debug check (04:45) | `WaitTicks(n, resume)` (06:45) | — | core terminator. |
| `wait until c` | tests `c` at the trail's turn in phase 3; already true costs 0 ticks (04:32) | `WaitUntil(expr_block, resume)` (06:45); or `while !c { yield }` | no | Different cost: "A condition already true costs 0 ticks" holds for both, but `WaitUntil` evaluates `c` as a separate pure block "at the trail's turn" (06:52), and loop-must-wait accepts it. |
| `wait press b` | edge wait | `WaitEdge(button, resume)` (06:46) | — | core terminator. |
| `yield` | one tick | `Yield(resume)` (06:46) | — | core. |
| `race { } { }`, `par { }` | branches; a branch that never waits is D-RACE-BRANCH-NEVER-WAITS (04:47); abort runs losers' `finally` "in reverse nesting order" (06:72) | `Fork([b…], join, kind=par\|race)` (06:46) | — | core. |
| `… finally { }` | "runs at abort or normal completion, must not wait (checked: it's a proc body)" (04:48) | a cleanup block registered on the trail | — | runs on abort by `goto`/`kill`/race loss (04:38, 04:48): not a `try/finally` rewrite of the normal path alone. |
| `every frame { }`, `every N { }`, `on press b { }`, `when c { }`, `on hit as o { }`, `on E(x) { }` | handlers are owner members, trails; `when c` is an edge, a `when` guard a level (04:32); `every N` first fires N ticks after start (04:33) | trail + trigger test in the compiled walk (06:73) | no | Not expressible as a script loop: "While a handler is waiting its trigger is ignored, not queued" (04:17), its walk position is fixed by declaration order (04:28). |
| `emit E(v…)` | runs matching handlers' entry blocks synchronously (04:31); binders "typed by its `emit`s … a binder whose emits pass only literals is untyped" (04:30) | `Emit` op calling each handler's entry (06:43, 06:74) | — | The binder type is a whole-program join over `emit` sites (04:30) — inference, not sugar. |
| `await t(x)` / `let v = await t(x)` | task call that may wait; right-hand side only (02:27) | `AwaitTask(task, args, resume)` (06:46) | — | core. |
| `suspend others { }`, `cut { }`, `goto X` | 04 §5, §7; 06:47 | `Suspend`, `Cut`, `GotoScene` terminators | — | core. |
| `test { set p = v; expect c }` | `set` "typed as a write's place is" (03:41) | assignment + assertion | no | test-only statements (02:48). |

### 1e. Not in the brief's list, found while reading

- `x is .V` (03:36), `K.field` (03:44), `[for i in A..B: e]` (02:30), untyped top-level `let`
  inlining (04:82), `rand(a, b)` taking the expected type (04:90), bare `.member` resolved
  against the expected type (03:99, rule 2), `bool as u8` (03:21), `n as Dir` / row casts
  (04:117), `inout` `&place` arguments (03:75: "exactly the parameter's type, with no
  widening"), `chain == v` (03:41), `allow tear` blocks (02:28), single-arg `abs` folding of
  literals (04:88), `x op= e` on a chained place (03:41).

---

## 2. Expression positions in the checker

Checks: **MM** D-TYPE-MISMATCH, **NR** D-NARROWING, **LR** D-LITERAL-RANGE, **MX**
D-MIXED-TYPES, **FI** fixed in integer place (q213, `Repair::Rounded`), **ROW** operator rows
(q368, `operator_rows.rs:95 no_row`). Result column is from the probes (row = probe:line).

### 2a. The shared helpers

| helper | file:line | what it does |
|---|---|---|
| `expr_expecting(e, want)` | implicit.rs:69 (`expecting_inner` :87) | Pushes `want` into **only** these forms: `.member`, `rand(..)`, `.Variant(..)`, a bare name (literal-only local, implicit member), a field naming a variant, parens, `if` (:151), array list, array rule, tuple, unary `~`, binary **shift only**. Every other form (binary arithmetic, calls, `??`, casts, unary `-`) falls back to `self.expr(e)` with no expected type. Records the type in `out.expr_types`. |
| `check_value(target, v, e, what, name, stmt)` | write.rs:285 | The full "value into a place" judge: D-OPTIONAL-RESULT, `if` arms value by value (`check_arms`, literal_fit.rs:51), typed-index literal, **LR** (int and fixed literals, :317-346), W-INEXACT-LITERAL, **NR** int→int and px→fx (:347-357), else `check_mismatch` (**MM**, **FI**). |
| `check_mismatch(want, got, e, place)` | mismatch.rs:118 | **MM** and **FI** (via `mismatch()` mismatch.rs:42, `(Int, Fx\|Px\|FixedLit) => Rounded`, :78). **No LR** except typed-index literals, **no NR** (`mismatch()` returns None for any numeric pair, :79). |
| `mismatch(want, got)` | mismatch.rs:42 | The pure relation; used directly by table cells (table.rs:68). |
| `ty::arith(op, a, b)` | ty.rs:376 | The operator-row core (one type, literal adapts, LR / MX / vector errors as `ArithError`). Called from 14 sites in 10 files (binary.rs, mixed_types.rs, operand_ifs.rs, one_type_args.rs, builtins.rs, loop_binders.rs, literal_scan.rs, const_values.rs, vector_arith.rs, ty.rs). |
| `mixed(b, l, r, op)` | binary.rs:301 | Binary operator judge: optional operand, scalar-before-vector, **ROW**, `if` operand arms (operand_ifs.rs:53), fixed-literal operands (fixed_operands.rs:22), divide-by-zero, then `arith` → `operands_refused` (binary.rs:380: **MX**, **LR** via `literal_beside` :425 / `literal_beside_fixed` arith_refusals.rs:145, vector errors). |
| `compound_types` / `compound_value` | mixed_types.rs:262 / :293 | **A second copy of `mixed` for `x op= e`**: own `if` arms loop (:270-288), own **ROW** call (`compound_no_row` :233), own `arith` call (:333), own **MX** remedies (:334-416), own **LR** (:419-430), own vector errors (:433-446). |
| `one_type_args` | one_type_args.rs:21 | A third copy of the one-type rule for `min/max/clamp/rand` args (its own pairwise `arith(Add)` :56, own **LR** :77, own remedy builder :96). |

Diagnostic emission sites (grep `Code::X` over the crate): LiteralRange 17 sites in 10 files;
TypeMismatch 20 sites in 17 files; MixedTypes 2 sites (1 file) but `mixed_types()` /
`mixed_diagnostic()` are called from several; Narrowing 1 site (`narrowing.rs:13`, called
from `write.rs:350,356` only). `literal_beside(_fixed)` is called from 10 places.

### 2b. Positions

| # | position | handler (file:line) | how typed | MM | NR | LR | MX | FI | ROW | probe result |
|---|---|---|---|---|---|---|---|---|---|---|
| 1 | `let x: T = e` (local) | check.rs:384 → `initializer` annotation.rs:18 → `check_value` check.rs:395 | expr_expecting | y | y | y | – | y | – | all three caught |
| 2 | `var x: T = e` (local) | check.rs:406 → check.rs:411 | expr_expecting | y | y | y | – | y | – | caught (p1:27) |
| 3 | top-level `var g: T = e` / typed `let` | items.rs:125 | expr_expecting + check_value | y | y | y | – | y | – | caught (p1:8,9,12) |
| 4 | plain assignment `p = e` | write.rs:16 → `assigned_value` literal_widen.rs:105 → `check_value` write.rs:63 | expr_expecting | y | y | y | – | y | – | caught (p1:29-31, p2:18-22, chains p4:11-12) |
| 5 | compound `p op= e` | write.rs:20-57 → `compound_types` mixed_types.rs:262 | expr_expecting **only when the place is an integer or the value a tuple** (write.rs:30-36); else `expr` | via ROW | – (MX instead) | y (own) | y | y (as MX with integer remedy, mixed_types.rs:355) | y (own) | caught (p1:28,30,32; p2:19,21; p4:13,14) |
| 6 | call argument (fn/proc/builtin) | `typed_args` args.rs:90 → `checked_argument` args.rs:127 | expr_expecting | y | **no** | literal only (args.rs:143-147 calls check_value only when `got` is a bare literal type) | – | y | – | `take(w)` u16→u8 **silent** (p1:36, = open q420); `g(if true {1.5} else {2})` fixed via `if` into `u8` **silent** (p4:18) — `check_arms` is reached only through check_value |
| 7 | named argument | same as 6 (`label` args.rs:157 binds) | same | same | same | same | – | same | – | same |
| 8 | spawn argument / field override | `spawn` expr.rs:399 → `typed_args` | same as 6 | y | **no** | literal only | – | y | – | `spawn A(hp: w)` **silent** (p1:57) |
| 9 | record construction `R(a: v)` | `typed_args` | same as 6 | y | **no** | literal only | – | y | – | `R(a: w)` **silent** (p2:10) |
| 10 | union payload `.Hit(n: v)` | variant_args.rs:56-59 | expr_expecting + `check_mismatch` | y | **no** | **no** | – | y | – | `.Hit(n: 300)` **silent** (p2:11) |
| 11 | `return e` | returns.rs:15-30 | expr_expecting + `check_mismatch` | y | **no** | **no** | – | y (value only) | – | `return 300` and `return w` from `-> u8` **silent** (p1:18,19; p3:5,6); `return if true {1.5} else {2}` **silent** (p2:13) |
| 12 | parameter default | `param_defaults` items.rs:340-346 | expr_expecting + check_value | y | y | y | – | y | – | caught (p1:16,17) — new in Rev 95, absent from the stale binary |
| 13 | record field default | `record_defaults` items.rs:355-360 | expr_expecting + check_value | y | y | y | – | y | – | (same path as 14) |
| 14 | actor/scene field default | `owner_body` items.rs:365-374 | expr_expecting + check_value | y | y | y | – | y | – | caught (p1:22,23) |
| 15 | table cell | `table` table.rs:17-55 → `cell` table.rs:129 (members only) + `typed_cell` table.rs:64 | own `cell_type` table.rs:101 (literal, negated literal, `let` name, parens) + `mismatch()` | y | **no** | **no** | – | y | – | `ONE: 300 2` in a `u8` column **silent** (p1:5); `1.5` caught (p1:6) |
| 16 | array literal element | `list_items` chain_misuse.rs:143-152 | expr_expecting + check_value | y | y | y | – | y | – | caught (p1:13, p2:23,24) |
| 17 | array rule element `[for i in 0..n: e]` | array_rule.rs:44 | expr_expecting, **no check_value** | – | – | **no** | – | – | – | `let ARR2: u8[2] = [for i in 0..2: 300]` **silent** (p1:14); the element is typed `IntLit(300)` and surfaces later as `[for …][0] does not fit u8` at the use (p3:15) |
| 18 | tuple component (v2/vel2) | `tuple_expecting` tuples.rs:66-88 | expr_expecting + check_value per component | y | y | y | – | y | – | caught (p2:25,26) |
| 19 | tuple as operand `pos + (4, -8)` | `tuple_operand` tuples.rs:98 | typed by the other operand | y (count) | – | via component | – | – | – | not probed |
| 20 | destructuring `let (a, b) = (x, y)` | `destructured_locals` tuples.rs:125 | each binder as a separate `let` | count only | – | – | – | – | – | binders typed correctly (p4:15-17) |
| 21 | ring push `r.push(v)` | `pushed_variant` ring_method.rs:221-253 | check_value | y | y | y | – | y | – | caught (p1:37-39) |
| 22 | array index `a[i]` | `index_expr` typed_index.rs:203, `place_index` :223, `integer_index` :286, `foreign_index` :305 | `expr` + `check_mismatch`; constant index range by `constant_index` :248 | y | – | constant only | – | y | – | `ARR[1.5]` caught (p1:40); `ARR[w]` accepted (no rule wants a `u8`) |
| 23 | shift count | `checked_shift` constant_ops.rs:89; `literal_shifted` literal_shift.rs:178; `shift_expecting` literal_shift.rs:79 | own | y (signed/fixed count) | – | y (constant count, own) | – | y | – | caught (p1:42, p2:37,38) |
| 24 | binary arithmetic / bitwise operand | `binary_level` binary.rs:162 → `integer_operands` :219 → `mixed` :301 | `expr` both sides, literal adapts in `arith` | y | – | y | y | y (as MX) | y | caught (p2:29-31) |
| 25 | comparison operand | `compared_operands` binary.rs:271 → `mixed(Compare)`, `row_beside_literal` literal_compared.rs:20, `compared_literal` literal_fit.rs:121; `==`/`!=` via `compared` union_eq.rs:24 (expr_expecting the left type) | y | – | y | y | – | y (ordering only) | not probed (covered by suite) |
| 26 | range bound `a..b` | `range_bounds` binary.rs:359; `range_bounds_not_integers` loop_binders.rs:124; binder `range_binder` loop_binders.rs:91 (own `arith` :108) | own | y | – | y | y | y (as "expected an integer") | – | caught (p1:45,46); binder `u16` into `u8` caught as NR at the use (p1:44) |
| 27 | `if` / `else if` / `guard` / `while` / `wait until` / `when` condition; `&&` `\|\|` `!` operand | `condition` chain_misuse.rs:204; `typed_condition` :214; conditions.rs:32-61; check.rs:465-480 | `expr` only; checks **only D-OPTIONAL-RESULT** | **no** | – | – | – | – | – | `if x`, `when x`, `guard x`, `wait until x` with `x: u8`, `x && ok`, `!x` all **silent** (p3:8-12,20); `if 1 { }` silent (p2:51) |
| 28 | `while c max N` bound | `descend` (check.rs:472-477 walks it generically) | `expr` | – | – | – | – | – | – | `max 1.5` **silent** (p2:47) |
| 29 | `repeat n` count | generic descend (no handler found) | `expr` | – | – | – | – | – | – | `repeat 1.5`, `repeat w` **silent** (p3:13,14) |
| 30 | `wait n` count | `wait_stmt` wait_counts.rs:47 | `expr` + own checks | y (own) | – | y (own: negative, past u32) | – | y | – | caught (p1:58) |
| 31 | `every N` | every_zero.rs (syntactic pass over the token) | token | – | – | y (own) | – | – | – | literal only by grammar |
| 32 | `speed N`, `fade N`, `animtiles … every N` | counts.rs (syntactic, D-COUNT-RANGE) | token | – | – | own code | – | – | – | – |
| 33 | `if` expression arms (into a place) | `if_expecting` implicit.rs:151 + `check_arms` literal_fit.rs:51 (from check_value) | expr_expecting per arm | y | y | y | – | y | – | caught where the position uses check_value (p1:33, p2:40,42); missed where it does not (rows 6, 11) |
| 34 | `if` expression as an operand | `operand_arms` operand_ifs.rs:53 (binary), compound loop mixed_types.rs:270 | arm by arm via `arith` | – | – | y | y | – | – | caught (p2:41) |
| 35 | `??` right side | `coalesce` optional_chain.rs:309-335 | expr_expecting against the left's value type + check_value (:325) | y | y | y | – | y | – | caught (p4:20,21) |
| 36 | `?.` chain value stored | `optional_result` chain_misuse.rs:166 (inside check_value and checked_argument) | – | D-OPTIONAL-RESULT | – | – | – | – | – | not probed |
| 37 | `min/max/clamp` args | `one_type_args` one_type_args.rs:21 | own pairwise `arith` | – | – | y (own) | y (own) | y (as MX) | – | caught (p1:47-49, p2:32) |
| 38 | `rand(a, b)` bounds | `rand_type` builtins.rs:341-366 (check_value per bound against the expected type) | expected type via `rand_want` (implicit.rs:106) | y | y | y | y | – | – | caught (p2:36) |
| 39 | `abs`, `sign`, other builtins | `builtin_call` args.rs:46, `call_type` builtins.rs:220 | `expr` | – | – | – | – | – | – | result typed; `abs(1.5)` into u8 caught at the store (p2:33) |
| 40 | template hole | `template` holes.rs:94 → `hole_format` :113 (`misfit` :49) | `expr` | format only | – | – | – | – | – | holes have no expected type by design |
| 41 | `emit E(v)` payload | `emit` events.rs:209 → `admit` :270 (own `fits` :327, `same` :344) | `expr` + whole-program join | D-EMIT-MISMATCH (own) | – | own `fits` | – | – | – | literal-only emits leave the binder untyped (04:30): `emit Ev(300)` + `on Ev(v) { hp = v }` **silent** (p2:52,55) |
| 42 | event binder used | `event_binder_type` events.rs:198 | from the join | – | – | – | – | – | – | – |
| 43 | raster band value | `band_values` raster.rs:47-59 | expr_expecting + check_value | y | y | y | – | y | – | not probed |
| 44 | test `set p = v` | test_set.rs:25-27 | expr_expecting + check_value | y | y | y | – | y | – | not probed |
| 45 | `as` cast operand | `cast` literal_fit.rs:85 | `expr`; constant operand range | – | – | y (folded constant) | – | – | – | – |
| 46 | unary `-` / `~` | `unary` expr.rs:130; `negate_unsigned` binary.rs:16; `complement_expecting` complement.rs:80 | `~` takes the expected type | D-NEGATE-UNSIGNED | – | y (`~300`) | – | – | – | – |
| 47 | `inout` argument `&p` | `ref_argument` (args.rs:105) → `inout_mismatch` literal_widen.rs:248 | place type, exact | y (exact) | – | – | – | – | – | – |
| 48 | literal-only local's later writes / steps | `assigned_value` literal_widen.rs:105, `compound_literal_target` :134, `literal_scan.rs:350`, `name_expecting` literal_locals.rs:458 | forward scan | – | via promotion | y | – | y | – | – |
| 49 | `x is .V` | `is_test` (expr.rs:60) | variant against `x`'s type | y | – | – | – | – | – | – |

### 2c. Positions that bypass `check_value` (and so miss NR, LR, or arm-by-arm `if`)

- `check_mismatch` only (no NR, no LR except typed indexes): **return** (returns.rs:30),
  **union payload** (variant_args.rs:59), non-literal **call / spawn / construction
  arguments** (args.rs:149), index (typed_index.rs:296,317), comparison of two sets
  (binary.rs:296), wait text (wait_forms.rs:62), `settile` tile (tiles.rs:243), tuple operand
  (tuples.rs:108).
- `mismatch()` only (no NR, no LR): **table cells** (table.rs:68).
- No judge at all: **array rule element** (array_rule.rs:44), **conditions** (no `bool`
  check anywhere: chain_misuse.rs:204), **`while … max`**, **`repeat`** counts.
- Own copies of the operator-row judge instead of `mixed`: compound (mixed_types.rs:262-449),
  min/max/clamp (one_type_args.rs:21), range bounds (binary.rs:359, loop_binders.rs:91,124),
  `if` operand arms (operand_ifs.rs:53), shifts (constant_ops.rs:89, literal_shift.rs),
  wait counts (wait_counts.rs:47), emit (events.rs:270-360), complement partners
  (`complement_partners`, binary.rs:171).
- `expr_expecting` is not used at all by: compound assignment to a non-integer place
  (write.rs:35), comparisons other than `==`/`!=`, conditions, emit arguments, holes, index
  expressions, wait counts.

Small wording bug found by the probes: the argument path passes `place = "argument k of
take"` as `name` with `what = "argument"`, so the message reads "expected u8 in argument
argument k of take" (args.rs:139,146; p1:35, p1:56, p2:9).

---

## 3. Interpreter re-derivations

The interpreter keeps **untyped literal values at run time** (`Val::IntLit(i64)`,
`Val::FixedLit` — value.rs, enum `Val` docs at value.rs:22-29: "An integer literal not yet
given a type: it takes the type of the operand or place it meets") and decides at each use
whether and how to type them. It reads `CheckedProgram.expr_types` through `Exec::ty`
(eval.rs:52) where the checker recorded a type, and re-derives otherwise.

> **2026-11-13 (leaves `52Pfen` and `YiU7Z2`):** every row of this table is gone. The
> interpreter runs expressions (52Pfen) and statements, calls and declarations (YiU7Z2) from
> the typed AST alone: no `Val::IntLit`, no bridge from CST nodes, no second compound
> assignment (row 15: `x op= e` arrives as `x = x op e`, any index or effectful right side
> in a hidden local), and a return is checked against the typed declaration's return type
> (row 25). The file:line citations below are to the tree of 2026-11-12.

| # | file:line | what it decides itself |
|---|---|---|
| 1 | value.rs:22-29 (`Val::IntLit`, `Val::FixedLit`) | A literal stays untyped as a run-time value until something types it; literal-only locals are stored as such literals (stmts.rs:238-241: "a literal stays a literal: the checker does not record a literal-only local's type at its declaration"). |
| 2 | value.rs:125-132 `to_scalar` | Converting a typed value to another scalar uses `convert` (wrapping), "the checker has proved the conversion exact". Where the checker does not prove it (returns, non-literal args: section 2c) the interpreter wraps silently. |
| 3 | value.rs:144-153 `literal_operand` | A literal beside a typed operand takes the partner's scalar; out of range stops with Unsupported (`LITERAL_RANGE`) — the interpreter's own literal-range rule. |
| 4 | value.rs:156-178 `store_like` / :181 `store_as` | **The store type is the run-time value already in the place** (`like`), not the checker's place type; "an untyped local (a literal-only `var`) … takes the value as it is". |
| 5 | arith.rs:125-148 `typed_pair` | Re-derives the literal row of 04 §6: integer literal takes the other side's type; "a fixed-point literal is `px` beside a `px` and `fx` otherwise" — decided on the partner's run-time scalar. |
| 6 | arith.rs:151-207 `arith` | Literal/literal folds exactly (`fold` :76, `fold_fixed` :106); literal vs typed comparisons exact (:159-166); vector × scalar component typing (:176-193); scalar-before-vector refusal (:194). All by value shape, not checker type. |
| 7 | arith.rs:76-98 `fold`, fixed_lit.rs:113 `fold`, :97 `typed` | Exact literal arithmetic and the rounding point of a fixed-point literal (fixed_lit.rs:86-110). |
| 8 | eval.rs:160-187 `operate` | Chooses among literal shift / literal saturate / literal arith by the run-time `Val` shapes (:165-178), then for literal pairs reads the checker's type of the whole binary (`literal_arith` :268-289: "a literal-only local is its literals' type … which this interpreter keeps as its literal"). |
| 9 | eval.rs:213-230 `literal_shift`, :237-259 `literal_saturate` | Type of a literal shift / saturate from the checker's node type, with fallbacks by value. |
| 10 | eval.rs:292-317 `cast` | A checked `as` of an integer literal first picks the smallest of i32/u32 holding it (:306-312). |
| 11 | forms.rs:58-68 `in_its_type` | Converts a literal value to the checker's type of the operand where the checker typed it a number — the bridge for literal-only locals at their uses. Called from unary (forms.rs:47-51). |
| 12 | forms.rs:157-162 `flipped_operand` | `~` on a literal: reads the flipped constant from the checker's `IntLit(c)` type (Rev 84). |
| 13 | forms.rs:201-226 `tuple_expr` | Component scalar from the checker's `V2`/`Vel2`, then `to_scalar` per component (wrapping). |
| 14 | forms.rs:232-240 `leaf_form` | Literal → `Val::IntLit` / `Val::FixedLit(Written)`; the type is not looked up. |
| 15 | stmts.rs:252-276 `compound`, :286-314 `untyped_compound`, :327-340 `compound_scalar` | **A second implementation of `x = x op e`**: typed place uses `one_type::compound*` (not `arith::operate`), shift count special-cased (:267-270), a literal-only local's type read from the checker's type of the *place* node (:304) and the current literal converted to it (:309). Vectors fall through to `arith::operate`. |
| 16 | stmts.rs:241-250 `local_value` | A declared local's storage from the checker's type of the annotation, else parses the annotation text as a `Scalar` (:245-247), else keeps the value as is. |
| 17 | stmts.rs:208-229 `while_stmt`, `repeat_stmt` | `max` and `repeat` counts read with `.int()` on whatever value comes (the checker types neither: rows 28-29). |
| 18 | dir_vec.rs:26-43 `makes_a_vector`, :44-56 `unit`, :58-110 `dir_operands` / `dir_compound_value` / `dir_operand` | Which operators make a `Dir` a unit `v2` (own list, :26-43) and the unit vectors (:44-56); reads only "the checker typed it a `Dir`" (:97-110). The checker's `arith` has its own copy of the same operator list (vector_arith.rs). |
| 19 | lifecycle.rs:180-195 (`for_loop` range) | Range binder type: two literal bounds stay literal (`None`); otherwise `typed_pair` then `one_type::common(Add, …)` — "Stand-in (leaf r1IqLV): ldh-check types the binder … but does not record it" (:185-189). |
| 20 | exec.rs:98-101 `range_step` | Binder value is `Val::IntLit` when the range had no type. |
| 21 | builtins.rs:24-43 (`abs`, fixed literal args), :58-62 (`rand`), :87-90 `extreme` | Fixed literal argument "is the call's type, or `fx`"; `abs` of a literal-only local computed in the call's type; `rand` with no checker type yields `IntLit`; `min`/`max` of two literals stays literal. |
| 22 | call.rs:127-170 `bind_args` | **Re-implements argument binding** (label lookup, position, default evaluation at top level) that the checker did in arg_binding.rs / args.rs; converts each argument with `store_as` to the parameter type (wrapping where the checker did not prove the fit: row 6). |
| 23 | call.rs:207-208 | Return value converted to the declared return type by `store_as` (wrapping; the checker does not judge NR/LR on returns: row 11). |
| 24 | consts.rs:83-92 `evaluate_constant` | A typed constant converted with `to_scalar` to its written type; an untyped one stays a literal. |
| 25 | model.rs:212-222, :355-362 | Global and field storage from the checker's symbol types (reads, does not derive). |
| 26 | control.rs:129-140 `emit_args` | Emit arguments passed as evaluated, literals untyped; handler binder takes them as they are. |
| 27 | value.rs:195 `truth` | A condition's truth decided on any value shape (the checker never requires `bool`: row 27). |

---

## 4. Observations

1. **Five rules, ~49 positions, ~8 judges.** Sections 2b/2c count 49 positions with at least
   eight separate judging paths: `check_value` (write.rs:285), `check_mismatch`
   (mismatch.rs:118), bare `mismatch()` (table.rs:68), `mixed` (binary.rs:301),
   `compound_value` (mixed_types.rs:293), `one_type_args` (one_type_args.rs:21), range
   bounds (binary.rs:359 + loop_binders.rs:91/124), and the per-statement count checkers
   (wait_counts.rs, constant_ops.rs/literal_shift.rs, events.rs, every_zero.rs, counts.rs).
   A single `check(expr, Expected)` plus a single `operands(op, l, r)` would replace all of
   them; LiteralRange alone has 17 emission sites in 10 files. The probes found **11 silent
   positions** in today's tree: return (LR, NR, `if` arms), union payload (LR), non-literal
   argument / spawn / construction (NR, = open q420, and `if` arms), table cell (LR), array
   rule element (all), conditions (no `bool` check at all), `while … max`, `repeat`, and
   literal-only `emit` payloads. Every one is a position that bypasses `check_value`.

2. **Compound assignment is stated as pure sugar but is not, diagnostically.** 04:102 says
   "exactly `x = x op e`", but the built (and designed) diagnostics differ: the remedy writes
   `x += w as u8 (interpreter-checked)` ("this part's reading", 04:102), and a result in
   another type than the place's is D-MIXED-TYPES with a vector-specific remedy (04:56 Rev
   85, 04:79), where the core form would give D-NARROWING / D-TYPE-MISMATCH at the store.
   Chained places (`b?.hp -= 1`, 03:41) have no core equivalent (`b?.hp = b?.hp - 1` is
   D-OPTIONAL-RESULT). Desugaring needs an origin tag on the rewritten node, or the design
   must accept the core form's messages. The interpreter also implements it twice
   (stmts.rs:252-340 vs arith.rs).

3. **The forms that resist desugaring are context-typed, not syntactic.** `if` as an operand
   (judged arm by arm, 03:103 Rev 93), `??` (needs an expression-level binder the core lacks;
   02:33 keeps `if` expression conditions to one expression), `?.` (needs optional *values*,
   which `u8?` = D-OPTIONAL-VALUE forbids, 03:41), templates (holes evaluated when shown,
   03:57), `guard`/`let-else` (binders escape the block), `for` over pools (kill-during-loop,
   04:34) and `while max` / `for` / `repeat` (loop-must-wait exemptions, 04:46) all need core
   nodes or tags. The clean rewrites are few: `clamp` → `min(max)` (04:88), test-clause
   chains → `&&` (02:33), destructuring → separate `let`s (03:28), untyped top-level `let` →
   its literal (04:82), parameter default → argument (03:75), `let … else` → one-clause
   `guard` (02:33), `Dir` → unit `v2` (04:80).

4. **The interpreter re-types because the checker does not record what it inferred.**
   Literal-only locals ("the checker does not record a literal-only local's type at its
   declaration", stmts.rs:238-241), range binders ("ldh-check types the binder … but does not
   record it", lifecycle.rs:185-189), and literals generally are carried as untyped run-time
   values (`Val::IntLit`, value.rs:22-29) and typed at use by value shape (arith.rs:125
   `typed_pair`, value.rs:156 `store_like` reading the place's *current value*). Where the
   checker misses a fit (returns, arguments), `to_scalar`'s wrapping `convert` (value.rs:128)
   silently wraps. A typed IR with explicit `Conv` nodes removes rows 1-11, 15, 19-23 of
   section 3. `ldh-ir` exists but "The LIR types are not written yet" (crates/ldh-ir/src/
   lib.rs:1-5) and `ldh-lower` is an empty stub; 06:42-47 already sketches the LIR
   (`Op := … Bin(op, ty) | Cast{from,to,checked}`, `Term := … WaitUntil | WaitEdge | Fork`),
   which fixes the core for waits and concurrency.

5. **Design text that contradicts or complicates a desugaring reading.** (a) 03:93 still
   says "Compound assignment never changes the inferred type: `var x = 0; x -= 1` is a `u8`"
   in the same paragraph whose Rev 89 says a compound of literals *is* a step (`x += 300`
   makes `x: u16`), and q230's example "`var k = 0; k = k - 1` an `i8`" is contradicted later
   in the paragraph ("the first try holding the local's literals and its steps' literals
   wins"). (b) Literal typing is defined per position in several places (04:82 lists
   comparison, operator, fixed partner, argument, `min/max/clamp` separately; 03:22 lists
   binding, assignment, argument, field default, `return`, table cell for q213), which is the
   per-position shape the refactor wants to remove — the design should state one rule ("a
   value meets an expected type") and list positions only as the set where an expected type
   exists. 03:22 names `return` and table cell as q213 positions; the checker covers them for
   fixed values but not for LR/NR, which 03:17 ("A literal that is out of range for its
   context is an error") requires everywhere. (c) Event binders of literal-only emits are
   untyped by ruling (04:30), so `hp = v` with `emit Ev(300)` checks clean; a typed IR must
   either give them a type or keep a dynamic literal value. (d) The single-evaluation of a
   compound place's subexpressions is not stated anywhere; it is safe only because
   expressions are pure (04:100), which a desugarer should record as its precondition.
