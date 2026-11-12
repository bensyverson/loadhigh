# Plan: the hard line on mixed-type arithmetic (question 384)

2026-11-11, thirtieth session, leaf `POnmeh`. Question 384 is ruled whole (rulings ▸ Fifty-second round 1 to 4, in [the rulings log](2026-11-07-rulings-design-review.md)); this plan stages the build. The map of what changes is [the mixed-arithmetic survey](2026-11-11-mixed-arithmetic-survey.md) ▸ What the change touches, and every count below is that survey's (`python3 -I scripts/mixed_arith_survey.py`).

> Imported into `job` on 2026-11-11 under `xGrTeI` (Build the hard line), a child of `lOMskt`. The tracker is the plan from here on: change a leaf with `job edit`, not the YAML below.

## The rule, as ruled

Two numbers that meet in an operator are one type, and the result is that type. A bare literal still adapts to the other side.

1. **Same type in, same type out.** `u8 - u8` is a `u8` and `u8 * u8` a `u8`; 04 §6's widening rows for `-` and `*` go. An integer `+`, `-` or `*` whose result does not fit stops the interpreter with a debug check, as division by zero and a checked `as` do; the ROM wraps at no cost. A wrap meant on purpose is written `+%`, `-%`, `*%` (round 1).
2. **Two integer types are an error** (`u8 + u16`, `u8 + i8`), remedy a cast that loses nothing: `a + (b as u16)` widens the narrower side; mixed signedness casts both sides to the smallest signed type holding both, `(hp as i16) - (d as i16)` (round 4 (2)).
3. **An integer with `fx` or `px` needs a written cast, every operator**: `speed * (dir as fx)` (round 2).
4. **`fx` with `px` is `px`**, and `v2` with `vel2` a `v2`; storing that into an `fx` needs a cast (round 3).
5. **Integers of any two types compare by exact value**: `-1 < 200` is true. An integer against `fx` or `px` still needs a cast (round 4 (5)).
6. **`min`, `max`, `clamp` and `rand` take one type for every argument**, literals adapting (round 4 (6)).
7. **`x op= e` is exactly `x = x op e`**, so the right side follows 2 to 4 and the compound assignment's hidden checked conversion goes away (round 4 (7)).
8. **An untyped numeric top-level `let` is its literal at each use** and adapts; writing a type pins it (round 4 (8), question 380 (a)).

## Decisions the plan makes (two-way doors, reported to Ben)

Each follows from the rule; none is in the rulings, so each is reported in the handoff for Ben to reverse.

- **The code is renamed D-MIXED-TYPES**, one code for any two numeric types meeting (width, signedness, integer with fixed point). D-MIXED-WIDTH no longer describes what it covers. W-MIXED-U32, catalogued and never built, is retired.
- **`+%=`, `-%=`, `*%=` exist**, as `+|=` does for `+|`, by rule 7.
- **The bitwise operators `& | ^`, the saturating `+| -|` and a range's two bounds follow rule 2 too**: one type, or D-MIXED-TYPES. 04 §6 gave them the same- and mixed-signedness rows; with those rows gone the one-type rule is the only one left, and the survey found no bitwise, saturating or range site that mixes.
- **`literal_beside`'s widening fallback becomes D-LITERAL-RANGE**: `w + 256` with a `u8` `w` was `i16`; under rule 1 no operation widens, so a literal its partner cannot hold is out of range (0 sites in the survey).

## Questions the plan raises (for Ben; built provisionally as recommended)

To be recorded in `design/11-open-questions.md` by the design leaf, numbers 399 to 401:

- **399: does the overflow check cover `fx` and `px`?** Round 1 names integer `+ - *`. A position or velocity that wraps past ±127.996 (`fx`) or ±32,767 (`px`) is the same kind of bug. Recommended: yes, the same check, with `+% -% *%` on fixed point too. Built for integers only until ruled.
- **400: unary `-` and `/` at a signed minimum** (`-x` with `x: i8 = -128`, `-128 / -1`). `abs` there is already interpreter-checked (04 §6). Recommended: checked the same way. Built as recommended.
- **401: overflow in a typed constant's compile-time value** (`let BIG: u8 = 200 + 100`, or `let A: u8 = 200` then `let B: u8 = A + A`). Recommended: a compile error, D-LITERAL-RANGE, since the checker already folds such constants and the run would stop at its first read. Built as recommended where the checker folds.

## Order and why

The hard line touches the shared rows (ldh-tables), the checker, the interpreter, the S2 oracle vectors, the grammar, and roughly 117 sites in programs, std, help and design blocks, several of them tied byte for byte (std to 05's blocks, `fixtures/parse/s4` to `spikes/s4`). The pre-commit gate requires the corpus, std and help examples to check clean and the interpreter suite to pass at every commit, so the order is chosen so that every leaf lands green:

1. **Design text** first, since every later leaf reads it: 04 §6, 03, 02 (the new operators), 08, 01 and 06 (`+%` lowers to the plain wrapping operation). Prose only: the `ldh` blocks change in leaf 4, with the programs they are tied to.
2. **Grammar for `+% -% *%` and their compound forms**, in `scripts/ldh.lark` and `crates/ldh-syntax`, typed in the checker as their plain operators are today. Independent of 1 if its leaf restates the operators.
3. **ldh-tables gains the hard-line rows beside today's**, with the overflow-reporting arithmetic and the wrapping operators, and the S2 vectors re-frozen against the new rows (spike and gbcli). The old rows stay until their last consumer moves (leaves 5 and 6), so ldh-check and ldh-interp keep building.
4. **The programs, std, help examples and design blocks are rewritten to forms legal under both rule sets** (casts are legal today; `-%` arrives with leaf 2), so the checker can switch rules with a clean corpus. Tied copies and fixtures move together.
5. **ldh-check switches to the hard line**: types, D-MIXED-TYPES and its help page, comparisons by value, one-type built-ins, compound assignment, literal locals, range binders, and the untyped top-level `let`.
6. **ldh-interp follows**: the new rows, the overflow debug check, compound assignment as `x = x op e`, the wrapping operators; then the old rows are deleted from ldh-tables.
7. **Close-out**: the help topics' prose, the surveys re-run to show no typed mixed site, and the stage's criteria.

Leaves 2 and 3 can run in parallel with each other (different crates). Leaf 4 waits on 2 only for the `-%` lines. Leaves 5 and 6 are a chain over the same rows and go to one agent in order where a session allows.

## Seams and traps every leaf should know

- **ldh-check takes its number rules from ldh-tables** (leaf `BrXUtN`), so changing a row in `crates/ldh-tables/src/arith.rs` changes the checker's typing and the interpreter's values at once. That is why leaf 3 adds rows beside the old ones.
- **`crates/ldh-std/tests/it/design_blocks.rs`** ties each std module to its block in a 05 part byte for byte; after editing either, re-freeze `fixtures/parse/design` on main (`uv run --no-cache scripts/freeze_fixtures.py syntax`).
- **`crates/ldh-interp/tests/it/support.rs` runs only programs ldh-check accepts**, so a new refusal fails interpreter probes that used the refused form (project/gotchas.md).
- **Literal-only locals** (`var k = 0; k = k - 1`) are typed by steps in `crates/ldh-check/src/literal_locals.rs`, which leans on `-` widening today (rulings ▸ Forty-sixth round 6, question 230).
- **Stack depth**: `Checker::call`, `binary_level` and the interpreter's `eval`/`binary` are on deep recursions with measured budgets (project/gotchas.md, `crates/ldh-interp/src/depth.rs`).

```yaml
tasks:
  - title: "Hard line (1): write question 384's rulings into the design parts"
    ref: hl-design
    desc: |
      Why: question 384 is ruled whole (rulings ▸ Fifty-second round 1 to 4, project/2026-11-07-rulings-design-review.md) and no design part says it yet. Every later hard-line leaf reads 04 §6 as its spec. Plan: project/2026-11-11-hard-line-plan.md.

      What: 04 §6 rewritten to the rule: same type in and out (the widening `-` and `*` rows and the mixed-signedness and integer-with-fixed-point rows go); an integer `+ - *` that overflows is an interpreter debug check, the ROM wraps; `+% -% *%` and `+%= -%= *%=` wrap on purpose; two integer types are D-MIXED-TYPES (renamed from D-MIXED-WIDTH) with a remedy cast that loses nothing; an integer with `fx`/`px` needs a written cast for every operator; `fx` with `px` is `px`; integers compare by exact value; `min`/`max`/`clamp`/`rand` one type; `x op= e` is `x = x op e`; an untyped top-level `let` adapts. The rounding table's "everything else wraps" row, the `+|` row, the bitwise paragraph, the compound-assignment paragraph and "Changed from the draft" follow. 03 (line 18's three rules, ▸ Inference's literal-local steps, ▸ Arrays' range binder), 02 ▸ Operators (the new operators and their precedence, beside `+|`), 08 (D-MIXED-TYPES row, W-MIXED-U32 retired, D-NARROWING's example message no longer `hp - d`), 01-language.md:175-181 (`hurt`), 06 (`+%` lowers to the plain wrapping operation; the plain one too, since the ROM wraps).

      Already decided: the plan's "The rule, as ruled" and "Decisions the plan makes". Record questions 399 (overflow check on fx/px; recommended yes, built for integers only until ruled), 400 (unary `-` and `/` at a signed minimum; recommended checked, built so) and 401 (overflow in a typed constant's folded value; recommended D-LITERAL-RANGE) in design/11-open-questions.md with recommendations.

      Seams: prose only. Do not edit any ```ldh block: those are tied to std and fixtures and change in the programs leaf. Mark each change with the part's next Revision number and cite rulings ▸ Fifty-second round. Run scripts/question_refs.py.

      Risks: 04 §6 is long single-line paragraphs; another agent may be editing the same parts, so take revision numbers from the integrator's brief.
    criteria:
      - "04 §6, 03, 02, 08, 01 and 06 state the hard line; questions 399-401 recorded; scripts/question_refs.py passes"

  - title: "Hard line (2): the wrapping operators +% -% *% and their compound forms in both grammars"
    ref: hl-grammar
    desc: |
      Why: rulings ▸ Fifty-second round 1 (question 384 (1)) gives `+%`, `-%`, `*%` (Zig's spelling, beside the existing `+|` and `-|`) for a wrap meant on purpose, since a plain `+ - *` that overflows will stop the interpreter. The plan (project/2026-11-11-hard-line-plan.md) adds `+%=`, `-%=`, `*%=` by the rule that `x op= e` is `x = x op e`.

      What: the six tokens lexed and parsed in scripts/ldh.lark and crates/ldh-syntax at the precedence of their plain operators (as `+|` sits with `+`); the checker types each as its plain operator does today, and the interpreter computes each as a wrapping operation in the operands' type (ldh-tables' wrapping primitives, crates/ldh-tables/src/wrap.rs). A help topic line in crates/ldh-help topics/numbers.md naming them. Fixtures re-frozen (`uv run --no-cache scripts/freeze_fixtures.py syntax`) and the counts in crates/ldh-syntax/tests/it/fixtures.rs raised; the drift test agrees (`uv run --no-cache --with lark==1.3.1 --with interegular==0.3.3 python -B -I scripts/ldh_syntax_drift.py`).

      Seams: `%` is already the remainder; `a +% b` must not lex as `a + %b`, and `a % b` must still parse. Look at how SAT_ADD (`+|`) is lexed (ldh.lark:349-351) and parsed. The drift test's sample generator (scripts/ldh_syntax_drift.py) needs the new operators in its deterministic list.

      Out of scope: the overflow check itself (the interpreter leaf); the hard line's typing (the checker leaf).
    criteria:
      - "`a +% b`, `a -%= b` etc. parse in both grammars and check; `a % b` and `a %= b` unchanged; red-first tests; drift test 0 disagreements"

  - title: "Hard line (3): ldh-tables gains the hard-line rows, overflow-reporting arithmetic and wrapping operators; S2 vectors re-frozen"
    ref: hl-tables
    desc: |
      Why: ldh-tables (crates/ldh-tables) is the one source of every arithmetic row for the checker, the interpreter and the compiler, and S2's vectors (fixtures/traces/numeric/vectors.jsonl, from spikes/s2/num.py, checked against a ROM on gbcli) are its oracle. Question 384's ruling (rulings ▸ Fifty-second round 1 to 4; plan project/2026-11-11-hard-line-plan.md) changes the rows.

      What: beside today's `common` and friends in src/arith.rs, a hard-line API: the operands' common type is their one type, or an error naming both types for any two different numeric types (integer widths, signedness, integer with fx/px), except `fx` with `px`, which is `px`, and `v2` with `vel2`, a `v2`; comparisons of two integer types by exact value; `+ - *` on integers that report an overflow as a distinct result the interpreter can turn into a debug check (and a wrapped value for the ROM); `+% -% *%` that wrap; unary `-` and `/` at a signed minimum report an overflow too (question 400, provisional); `min`/`max` one type; compound assignment as the binary operation in the place's type with no conversion. `capped` and the widening rows are not used by the new API. Keep the old API working: ldh-check and ldh-interp still call it until their leaves move, and the last of them deletes it.

      The S2 re-freeze: spikes/s2/num.py's interpreter has the rows too; change it to the hard line (the 63 mixed `arith` vectors become a refused kind, as `mixed-width` is; the 16 widening vectors keep one type and wrap, which is what the ROM computes when the operation is done in that type), rebuild `rom/num`, and re-run against gbcli (`GBCLI=../gbcli/target/debug/gbcli python3 -I -B spikes/s2/num.py WORKDIR`; the release binary is stale, project/gotchas.md). No mismatches is the bar. fixtures/README.md ▸ traces/numeric and fixtures/MANIFEST.json follow. crates/ldh-tables/tests/it/vectors.rs checks the new API against the re-frozen vectors; review_90d_probes.rs and the unit tests follow.

      Seams: do not change ldh-check or ldh-interp; if the old API cannot be kept for them, stop and report.

      Risks: the ROM side of the S2 test may need the operation done in a narrower type than it does today (a `u8 * u8` the ROM computes as 16-bit); read rom/ before assuming. gbcli quirks in project/gotchas.md (session names, `.gbcli/` store).
    criteria:
      - "the hard-line rows, overflow results and wrapping operators exist in ldh-tables with unit tests, red first; the old API still serves ldh-check and ldh-interp (their suites pass unchanged)"
      - "vectors.jsonl re-frozen from the changed spike with no ROM mismatch on gbcli; vectors.rs checks the new API"

  - title: "Hard line (4): rewrite the corpus, std, help examples and design blocks to forms legal under both rule sets"
    ref: hl-programs
    blockedBy: [hl-grammar]
    desc: |
      Why: the checker leaf will refuse every typed mixed site and change what a widened `-` or `*` means; the gate needs the corpus (spikes/s4, fixtures/programs), std (crates/ldh-std/std), help examples (crates/ldh-help/text) and the design parts' ```ldh blocks to check clean at every commit. Rewriting them first, into forms legal today and under the hard line, lets the checker switch rules on a clean corpus. Plan: project/2026-11-11-hard-line-plan.md; the sites are listed in project/2026-11-11-mixed-arithmetic-survey.md ▸ Each sub-question, and `python3 -I scripts/mixed_arith_survey.py --list ROW` / `--tsv` lists every one (117 affected sites).

      What: each affected site rewritten as the survey's (c)/(a) columns show: `hp = hp -| d` for `max(0, hp - d) as u8`; explicit widening casts where a product or difference must not wrap (`(gap as u16) * (f as u16)`, `(c.x as i16) * 8`, `(bend as i32)`); `-%` for a wrap meant on purpose (`angle_of(b) -% angle_of(a)` replacing `(… - …) as! u8`); `(x as px)` / `(dir as fx)` for an integer beside fixed point; `n as u16` in a mixed compound assignment. Each rewrite must check clean today AND mean the same under the hard line; where no form does both, say so and leave it for the checker leaf. Tied copies move together: crates/ldh-std/std/*.ldh with their blocks in project/design/05-*.md (crates/ldh-std/tests/it/design_blocks.rs), fixtures/parse/s4/*.ldh with spikes/s4/*.ldh; re-freeze fixtures/parse/design (`uv run --no-cache scripts/freeze_fixtures.py syntax`). Keep comments that explain a cast true ("u8 * 8 is u16, which px refuses" must go).

      Seams: help code pages are one failing and one fixed block (project/gotchas.md); `scripts/corpus_survey.sh` must show no new diagnostic. Leaf hl-grammar provides `-%`.

      Out of scope: design prose (leaf hl-design); checker behavior.
    criteria:
      - "every affected site in the survey's list is rewritten or named as needing the checker leaf; corpus_survey.sh unchanged; std and design blocks still tied; the suite passes"

  - title: "Hard line (5): ldh-check switches to the hard line, with D-MIXED-TYPES"
    ref: hl-check
    blockedBy: [hl-tables, hl-programs, hl-design]
    desc: |
      Why: the checker is where an author meets the rule. Rulings ▸ Fifty-second round 1 to 4 and 8; 04 §6 as rewritten by leaf hl-design is the spec; plan project/2026-11-11-hard-line-plan.md; the map is project/2026-11-11-mixed-arithmetic-survey.md ▸ What the change touches ▸ crates/ldh-check.

      What: ldh-check calls ldh-tables' hard-line API. Same type in and out; two numeric types meeting in `+ - * / %`, `& | ^`, `+| -|`, `+% -% *%` or a range's bounds are D-MIXED-TYPES (crates/ldh-diag/src/catalog.rs renames D-MIXED-WIDTH; 08's row), its remedy the cast that loses nothing (`a + (b as u16)`; `(hp as i16) - (d as i16)`; `(vx as px)`), so following it gives today's result; a literal its partner cannot hold is D-LITERAL-RANGE (`w + 256`); comparisons of two integer types are by value (no diagnostic), integer against fx/px D-MIXED-TYPES; `min`/`max`/`clamp`/`rand` one type; `x op= e` judged as `x = x op e` (src/write.rs); literal-only locals' steps no longer widen (src/literal_locals.rs, literal_widen.rs, widen_warning.rs: `var k = 0; k = k - 1` stays `u8`; review question 230's ruling against the new rows and say what changes); an untyped numeric top-level `let` is its literal at each use (question 380 (a)); question 401's constant overflow as D-LITERAL-RANGE where the checker folds. A help code page for D-MIXED-TYPES (crates/ldh-help/text/codes/, listed in src/code_page.rs ▸ EXAMPLES, counted in tests/it/examples_check.rs; tests/golden/codes.txt follows the catalog). W-MIXED-U32 leaves the catalog.

      Seams: files named in the survey (ty.rs, table_types.rs, binary.rs, builtins.rs, write.rs, loop_binders.rs, literal_*.rs, widen_warning.rs, mismatch.rs, constant_ops.rs) and the tests that assert widened types (gaps5.rs, round49_vectors.rs, rules.rs, rv20_*.rs, rv24_tables.rs, rv28_probes.rs, and others: grep). Every test changed because the rule changed is named in the report with why. Run cargo test -p ldh-interp too (its probes run only programs the checker accepts). Stack budgets: binary_level and Checker::call (project/gotchas.md). `scripts/corpus_survey.sh` before and after; `python3 -I scripts/mixed_arith_survey.py` after should show no typed mixed site except fx-with-px.

      Out of scope: the interpreter (next leaf, same agent if the session allows).
    criteria:
      - "each rule of the plan's 'The rule, as ruled' has a red-first test in ldh-check; D-MIXED-TYPES catalogued with a help page; corpus, std, help and design blocks check clean; mixed_arith_survey shows no typed mixed site but fx with px"

  - title: "Hard line (6): ldh-interp follows the hard line, with the overflow debug check; the old rows leave ldh-tables"
    ref: hl-interp
    blockedBy: [hl-check]
    desc: |
      Why: rulings ▸ Fifty-second round 1: an integer `+`, `-` or `*` whose result does not fit its type stops the interpreter with a debug check, as division by zero and a checked `as` do, while the ROM wraps. That check is how the hard line catches the 17 corpus sites that would otherwise wrap silently (survey ▸ (1)). Plan project/2026-11-11-hard-line-plan.md.

      What: crates/ldh-interp's arithmetic (src/arith.rs, src/builtins.rs `min`/`max`/`clamp`, src/stmts.rs compound assignment, src/lifecycle.rs range bounds) calls ldh-tables' hard-line API; a new `DebugCheck` for overflow on `+ - *` (and unary `-` and `/` at a signed minimum, question 400, provisional), reported with the operator, the operands and the type, and treated by the oracle as a division by zero is (a test failure, never a mismatch: design 04 §6 ▸ Rounding); `+% -% *%` and their compound forms wrap; `x op= e` is `x = x op e` with no hidden conversion. Then delete ldh-tables' old rows (`capped`, the widening arms, `compound`'s checked conversion) and their tests, now that nothing calls them. A debug check's text goes through the same path as DivideByZero's.

      Seams: crates/ldh-interp/src/depth.rs budgets eval and binary (project/gotchas.md); fixtures/traces must still reproduce.

      Out of scope: fixed-point overflow (question 399) unless Ben has ruled it by then.
    criteria:
      - "an overflowing u8 `+`, `-` and `*` each stop with the new DebugCheck, `+%` wraps, compound assignment follows, red first; ldh-tables has no widening row left; fixtures/traces reproduce"

  - title: "Hard line (7): help topics, surveys re-run and the stage's close-out"
    ref: hl-close
    blockedBy: [hl-interp]
    desc: |
      Why: the definition of done for question 384's build (plan project/2026-11-11-hard-line-plan.md).

      What: crates/ldh-help topics follow (topics/numbers.md:5-10's table of rows, topics/types.md, recipes/aim.md, pong.md, scroll.md, topics/input.md, codes/D-NARROWING.md: the survey's Help list), with goldens; `python3 -I scripts/mixed_arith_survey.py` re-run and its finding doc corrected in place where a premise changed (a marked block quote); scripts/corpus_survey.sh clean; a review of the stage's commits by a fresh reviewer (project/agents/review.md), its findings filed.
    criteria:
      - "help topics state the hard line; the survey re-run shows no typed mixed site but fx with px; the stage reviewed"
```
