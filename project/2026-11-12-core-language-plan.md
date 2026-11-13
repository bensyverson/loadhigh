# Plan: the core language, one typing entry point and the typed AST (2026-11-12, thirty-second session)

The design is [design part 12](design/12-core-language.md), ruled in rulings ▸ Fifty-fourth round. Why it exists: [the desugaring note](2026-11-12-desugaring-and-typed-ir.md) and [the inventory](2026-11-12-sugar-inventory.md). This plan is leaf `4BIFgz`'s output.

## Goal

By the end of the plan, a typing rule cannot be skipped by any syntactic position, and the interpreter decides no type itself:

- The checker desugars the CST into Core, types Core through one entry point, and produces a typed AST.
- The interpreter runs that typed AST.
- The classes of finding behind reviews rv33 to rv40 can no longer arise:
  - a rule some position never applies;
  - two copies of a judge that disagree;
  - an interpreter that re-derives a type differently.

**Done means:**

- ldh-check's old judging paths are deleted;
- ldh-interp has no run-time literal values;
- the suites pass, with every changed test justified in its commit;
- an independent review finds no position that skips a judge.

## Order and why

1. **Prepare the oracle, the design text and the data types, in parallel.** These touch disjoint files:
   - the probes and survey (ldh-check tests and an example);
   - the design text (`project/design`);
   - the typed AST (`ldh-ir`).
2. **Desugarer, then name resolution over Core, then the elaborator by judge (`fit`, then `operands`, then places, members and the rest), then statements, then inference.** Each builds on the last, and none is wired into user-facing output. A chain of leaves goes to one agent in order only as far as its context allows (about four judges' worth of today's code will not fit one agent; rv41).
3. **Run the new typing in shadow mode.** The suites can be run with the new typing selected and the default left as the old one. The switch is a cargo feature of ldh-check, `core-typing`, so no test call site changes: `cargo test --workspace --features ldh-check/core-typing`. Under it, a diagnostic whose code a judge owns (part 12 ▸ Typing) comes only from the elaborator, and the old checker's emissions of those codes are dropped; each of today's emission sites of those codes that is not a judge (D-TYPE-MISMATCH alone has 20 in 17 files) is assigned to a judge or kept under its own code by the elaborator leaves. Then the failures are exactly the differences, and every intermediate commit is green. This is the oracle idea the project already uses for the two executors, applied to the two checkers. The difference count is the convergence measure the desugaring note asked for. (**Built (2026-11-12, leaf `VCYufn`):** `cargo test --workspace --features ldh-check/core-typing` (src/shadow.rs drops today's checker's emissions at the judges' sites; the elaborator's judge-coded diagnostics are added). Difference count at leaf `X2YWKn`'s close (2026-11-13, the thirty-ninth session): 1, ldh-interp's `rv35` compound literal, which waits on the interpreter port (project/2026-11-12-shadow-differences.md ▸ Converged). Difference count at the thirty-fifth session's end (2026-11-13, at `7aa7355`): 14 failing tests, 12 in ldh-check and 2 in ldh-interp (same command), each classified in project/2026-11-12-shadow-differences.md and waiting on decision `hQtVKM` (D1 compound assignment's code, D2 unary minus on a vector), the interpreter port, or how shadow mode takes a non-judge code from the elaborator (rv30). Difference count at the thirty-fourth session's end (2026-11-12, after leaves `3771tG` and `cii9vK`): 192 failing tests, 185 in ldh-check, 6 in ldh-interp, 1 in ldh-help (same command). Before that, after leaves `0xPbxe`, `Gq9lnJ` (partial) and `CwEQD3`, merged on 2026-11-12: 197 failing tests, 190 in ldh-check, 6 in ldh-interp, 1 in ldh-help (same command). Before that, after leaf `KVxl2Z` (inference, 228) and review rv47's fixes (leaf `VQzw8m`), both merged on 2026-11-12: 221 failing tests, 203 in ldh-check, 16 in ldh-interp, 2 in ldh-help (same command). Earlier, at the merge of leaf `VCYufn` over the rv46 fixes; `cargo test --workspace --features ldh-check/core-typing --no-fail-fast`): 288 failing tests, 269 in ldh-check, 18 in ldh-interp, 1 in ldh-help (`examples_check`), against 0 without the feature (290 on the leaf's own base); by code in the failures' text, mostly D-TYPE-MISMATCH, D-LITERAL-RANGE, D-NARROWING, D-MIXED-TYPES and D-DIVIDE-BY-ZERO. 20 of the 22 `core_` probes pass under it (`cargo test -p ldh-check --test it --features core-typing core_probes:: -- --include-ignored`); the two left are a literal-only `emit` (the inference leaf) and a table cell (not elaborated yet).)
4. **Converge:** classify every difference until none is left unclassified, per rulings ▸ Fifty-fourth round 2. If the new pipeline is wrong, fix it. If the old test captured the wrong behavior, change the test and say why. If neither is clear, queue it for Ben.
5. **Port the interpreter, then cut over.** The interpreter port reads only the typed AST, which shadow mode already produces. The cut-over switches the default and deletes the old judges and the old walker's typing, so it waits for the port: the old interpreter reads literal types (`Ty::IntLit`) from `expr_types` (`crates/ldh-interp/src/eval.rs`, `forms.rs`), which the elaborator's tables would no longer give it. (**Revision (2026-11-12, review rv41 F10):** the two ran in parallel.) (**Built in part (2026-11-13, leaf `52Pfen`):** expression evaluation reads the typed AST; the statements still walk the CST, each expression looked up by its node (`crates/ldh-interp/src/bridge.rs`), until leaf `YiU7Z2`. `ldh_interp::trace` takes `&ldh_check::Checked` and refuses a program with no typed AST, so about sixty probes that ran a refused program past the checker kept only their refusal (`tests/it/support.rs` ▸ `not_run`), and eight whose program today's checker accepts but the elaborator cannot build yet (flow narrowing, a ring call through a chain, `every 4294967295`, a handler of an event no `emit` names) are ignored as red probes. Leaf `YiU7Z2` then ran call statements from the typed `Call` (no `bind_args`) and read the declarations' facts from the typed AST (leaf `r1IqLV`'s three); its compound assignment and the statements' walk itself, which hidden locals need, are still to port.)
6. **Review, then the pre-release suite.** Moving the effects and flow passes onto the typed AST is detailed only after the cut-over.

## Decisions that bind several leaves

- **Three trees, each with one job** (part 12 ▸ The pipeline):
  - Core is private to ldh-check.
  - The typed AST and its concrete `Type` live in `ldh-ir`.
  - LIR remains the backend's alone.

  Rulings ▸ Fifty-fourth round 4 left the IR's placement to the agent, with simplicity as the test.
- **One rule per core form, wording by origin** (round 1). An origin never chooses a code.
- **Conditions require `bool`** (round 5). Wide arguments are D-NARROWING (round 6, question 420). No literal type reaches the typed AST (round 7). An `if` operand's arms meet in one type (round 10).
- **Typing fixes in the old checker stay paused,** except false refusals, until the cut-over. A new typing finding becomes a probe for the oracle.
- **The CST passes stay on the CST** (effects, optional flow, exclusivity, CFG, lints, fix) through this plan, reading side tables the elaborator writes for every program, errors or not (part 12 ▸ The pipeline).
- **Review rv41 and rulings ▸ Fifty-fifth round revised part 12 and this plan the same day.** An `await`, spawn or `proc` right side runs before its place is read; `repeat`, `max` and indexes keep accepting any integer; the other changes are listed in part 12 ▸ Revisions. The YAML block below is the plan as imported; the tracker holds the leaves as revised (new leaves `F2Mldd` resolve, `3mBbIM` operands and `Ntl6rx` places, with `A0YNJp` narrowed to the entry point and `fit`; `cutover` blocked by the interpreter port; shadow mode moved to the statements leaf).

## Questions for Ben

1. **Unknown as poison** (part 12 ▸ Typing). 03 ▸ Inference rule 4 lets the checker type what it cannot model as Unknown, which then accepts anything. The design reads Unknown as legal only after a diagnostic, and makes a construct the elaborator cannot type a checker defect, surfaced in tests and debug builds. Rule 4's aim, no confident wrong error, stays. Recommended. **Ruled yes (rulings ▸ Fifty-eighth round, 2026-11-12):** program error, checker error, or an expression too indirect to type, which is its own diagnostic; never a silent Unknown.

## Tasks

Imported 2026-11-12 under `lOMskt` (Implement LoadHigh edition 1). After import the tracker is the plan: change leaves with `job edit`.

```yaml
tasks:
  - title: "Core language: desugar, one typing entry point, the typed AST"
    desc: |
      The plan in project/2026-11-12-core-language-plan.md, for the design in project/design/12-core-language.md (rulings ▸ Fifty-fourth round). The checker desugars syntax into a core language, types it through one entry point, and produces a typed AST that the interpreter runs, so that no syntactic position can skip a typing rule and the interpreter re-derives no type. Why: reviews rv33 to rv40 kept finding one structural defect, a rule some position never applies (project/2026-11-12-desugaring-and-typed-ir.md; project/2026-11-12-sugar-inventory.md).
    children:
      - title: "Re-probe the inventory's silent positions as oracle probes, and survey the corpus for the Fifty-fourth round's new refusals"
        ref: probes
        desc: |
          Why: the core-language work (design part 12) uses ldh-check's suite as its oracle. The inventory (project/2026-11-12-sugar-inventory.md, section 2b, "probe result" column) found 11 positions where a typing rule never fires, but its probes predate commits 5689fe7 and ed35686, so some rows may now be caught. Separately, rulings ▸ Fifty-fourth round adds refusals that the new checker will make. Before that checker exists, we need to know what they cost the corpus.

          What, part 1: re-run each "silent" row of the inventory's section 2b against today's tree with a fresh build (`cargo build -p ldh`; target/debug/ldh can be stale). For each row still silent, add an ignored probe to ldh-check's integration tests, `#[ignore = "core: <row and rule>"]`, asserting the diagnostic the design requires. Put them in a new module, tests/it/core_probes.rs, added to tests/it/main.rs. These probes are what the new elaborator must turn green. Positions to cover:
          - `return 300` and `return w` from `-> u8`;
          - union payload `.Hit(n: 300)`;
          - non-literal arguments, spawn arguments and construction fields wider than their place (question 420, now D-NARROWING);
          - a table cell `300` in a `u8` column;
          - an array rule element `[for i in 0..2: 300]` into `u8[2]`;
          - conditions on a `u8` (`if x`, `while x`, `guard x`, `wait until x`, `x && ok`, `!x`; now D-TYPE-MISMATCH, expected bool);
          - `repeat 1.5`, `repeat w` with a signed or fixed `w`, and `while … max 1.5`;
          - a literal-only `emit Ev(300)` with `on Ev(v) { hp = v }` and a `u8` `hp` (now D-NARROWING, since the payload is typed `u16`);
          - an `if` used as an operand whose arms have two types (`x + (if c { 1 } else { w })`, with `w` wider than `x`; now D-MIXED-TYPES);
          - the fold `f + (100.0 + 100.0)` past px's range.
          Pin a row that is now caught as an ordinary passing test only if nothing already pins it.

          What, part 2: write `crates/ldh-check/examples/core_rules_survey.rs`, modeled on `examples/mixed_arith.rs` and its driver `scripts/mixed_arith_survey.py`. It counts, over the corpus (fixtures/programs, the std modules, help examples and design blocks, the same set mixed_arith_survey covers):
          - conditions whose type is not bool;
          - `if` operands with arms of two types;
          - arguments, spawn arguments and fields given a value wider than the parameter or field;
          - events whose emits pass only literals.
          Record the counts, the command that reproduces them, and each site in a dated finding, project/2026-11-1x-core-rules-survey.md. If a count is large enough to make a ruling costly, say so at the top: Ben ruled these believing they are rare.

          Out of scope: fixing anything in the checker (typing fixes are paused). Not changing an existing test.
        criteria:
          - "Every inventory row still silent on today's tree has an ignored core_ probe that fails under --include-ignored for the stated reason"
          - "The survey finding gives per-rule counts with the reproducing command and lists every site"

      - title: "Apply rulings ▸ Fifty-fourth round to design parts 03, 04, 06, 07 and 11"
        ref: docs
        desc: |
          Why: the core-language design (design part 12) rests on ten rulings (rulings ▸ Fifty-fourth round, project/2026-11-07-rulings-design-review.md) that are not yet in the parts they change. A builder reading 03 or 04 today would build the old rules.

          What: edit each part in place, as a marked Revision block quote that names the ruling, per the project's documentation practice:
          - 03:93: Revision 89 wins. A compound assignment of literals to a literal-only local is a step. Withdraw "Compound assignment never changes the inferred type" and correct question 230's superseded example (round 8).
          - 03 Revision 93, `if` operands judged value by value: overturned (round 10). An `if` operand's arms meet in one type.
          - Conditions require `bool`, with no implicit truthiness (round 5). State it where 03 and 04 describe conditions.
          - Question 420: an argument wider than its parameter is D-NARROWING, with remedy `as` (round 6). Move 420 to 11-answered-questions.md, and run `python3 -I scripts/question_refs.py`.
          - 04:30: an event payload whose emits pass only literals takes the smallest type holding them (round 7).
          - 03:22's and 04:82's per-position lists of literal typing become pointers to part 12 ▸ Positions. The rule is stated once: a value meets an expected type.
          - 03 ▸ Inference rule 4 (Unknown): add only a pointer to part 12 ▸ Typing and its open question, since Ben has not ruled the "Unknown as poison" reading yet.
          - 06 ▸ Stages 2 and 3: name the typed AST as part 12's, a data structure in ldh-ir.
          - 07 ▸ Rust workspace: ldh-ir's row becomes "the typed AST, the LIR types and the trace types".

          Seams: 08's code rows are byte-tied to crates/ldh-diag/src/catalog.rs (crates/ldh-diag/tests/it/catalog_matches_08.rs), so do not change an 08 row's code, message or remedy. Any design-block edit renames fixtures/parse/design/*.L<line>.ldh: re-freeze with `uv run --no-cache scripts/freeze_fixtures.py syntax` and run `cargo test -p ldh-syntax`. Part 12 itself is written; fix it only where it is wrong, as a marked revision.

          Out of scope: code.
        criteria:
          - "Each of the ten rulings is stated in the part it changes, as a marked revision naming rulings ▸ Fifty-fourth round"
          - "question_refs.py, the fixture tests and the pre-commit gate pass"

      - title: "Define the typed AST and its concrete Type in ldh-ir"
        ref: tast
        desc: |
          Why: design part 12 makes the typed AST the one structure both executors read, replacing today's CST views plus side tables keyed by NodeKey (ldh-check program.rs). It lives in ldh-ir, so the interpreter and the lowering depend on a data definition rather than on the checker's internals (part 12 ▸ The pipeline).

          What: in crates/ldh-ir, the typed AST's types:
          - the concrete `Type`;
          - expressions, places, statements, declarations and a program;
          - an origin on every node: file, byte range, and which sugar produced it, if any.
          They must encode part 12 ▸ The typed AST's seven guarantees as far as Rust's types can. There is no Unknown and no literal type in `Type`. Conversions are explicit nodes. Names are resolved to slots or definitions. A binary node carries its operand type. Calls are positional and complete. Kinds carry field types, pool capacity and actor size. Add a readable printer for golden tests.

          Seams:
          - ldh-ir depends only on ldh-tables and must stay a core crate (no I/O; its lib.rs forbid list).
          - ldh-check's working type `Ty` (crates/ldh-check/src/ty.rs) stays in ldh-check. It should compose `Type` with its checking-only states (IntLit, FixedLit, Tuple, Unknown) rather than duplicate it, but changing `Ty` is the elaborator leaf's work, not this one's.
          - The origin's link back to the CST: ldh-ir cannot name ldh-syntax's NodeKind. Choose a representation from which the checker can derive today's NodeKey, and say how.

          Out of scope: producing the tree (the elaborator leaves) and consuming it (the interpreter leaves).

          Open, the agent's call: names and module layout. Whether statements and expressions share one arena or own their children. Prefer the simpler option and say why.
        criteria:
          - "ldh-ir exports the typed AST with tests that construct each node kind and print it"
          - "No Type variant is Unknown or a literal type; a test or the type system shows it"

      - title: "Build the Core tree and the desugarer in ldh-check"
        ref: core
        blockedBy: [tast]
        desc: |
          Why: design part 12 types a small core language, not the surface syntax, so each rule has one place to live. The desugarer turns the CST into Core, applying every row of part 12 ▸ The sugar table.

          What: a private module tree in crates/ldh-check holding:
          - the Core types (part 12 ▸ The core language);
          - a desugarer from ldh-syntax's CST views to Core, with an origin on every node (the origin type from the typed-AST leaf, in ldh-ir).
          Every row of the sugar table marked "rewrite" gets a golden test of its Core output. The desugarer reports what only the surface can see: D-ARG-ORDER, D-ARG-TWICE, D-ARG-COUNT, and a destructuring's component count.

          Already decided (rulings ▸ Fifty-fourth round 3 and 9):
          - These stay core: `?.`, `??`, templates, guard, every `for`, `while … max`, repeat, race and par with finally, handlers, the `if` expression, match.
          - A write through a chain becomes `if let t = a { t.b = … }`.
          - Compound assignment becomes `x = x op e`, with the place evaluated once (precondition: expressions are pure, 04:100).

          Seams: read the CST through ldh-syntax's ast views (crates/ldh-syntax/src/ast). A `Pattern`'s name is in a Path child (project/gotchas.md). Do not wire the desugarer into `ldh_check::check` yet.

          Risks: the desugarer recurses over deep expressions. ldh-check's tests/it/depth.rs and review_probes2's 256 nested calls run near the stack limit (project/gotchas.md, the stack entries). Keep recursive frames small, and run those tests against the desugarer directly.
        criteria:
          - "Every 'rewrite' row of part 12's sugar table has a golden test of its Core form, origin included"
          - "The desugarer runs over every corpus program without panicking (a test)"

      - title: "The typing entry point: check, fit, operands and place over Core expressions, with shadow mode"
        ref: elab-expr
        blockedBy: [core, probes]
        desc: |
          Why: part 12 ▸ Typing replaces about eight judging paths (inventory section 2a: check_value, check_mismatch, mismatch, mixed, compound_value, one_type_args, range bounds, the count judges) with one function, `check(e, want)`, and three judges inside it:
          - `fit`, a value meeting a place;
          - `operands`, 04 §6's rows;
          - `place`.
          Each diagnostic class is emitted by exactly one judge.

          What:
          - An elaborator from Core expressions to typed-AST expressions, implementing part 12 ▸ Typing. `want` is one of Exactly(T), Bool, Count or Nothing.
          - Literals carry their value; fixed point carries 256ths after 04 Revision 94's rounding. A literal gets a concrete type at `fit`, at `operands`, or by default.
          - An `if` arm takes `want` under check; under synth, the arms are joined into one type (rulings ▸ Fifty-fourth round 10).
          - The `Dir` conversion and tuple construction are elaboration nodes.
          - Shadow mode: ldh-check's, ldh-interp's and the corpus suites can be run with the new typing selected while the default stays the old one. The failures under the new typing are the differences. Running a core crate must not depend on reading the environment, so the selection goes through `CheckOptions` or the test-support layer. Document the command in the plan doc.

          Already decided:
          - One rule per core form; an origin chooses only wording (round 1).
          - Wide arguments are D-NARROWING (round 6).
          - No literal type reaches the typed AST (round 7).
          - Unknown appears only after a diagnostic (part 12 ▸ Typing, pending Ben's ruling: build it so; if Ben rules otherwise, the change is local to how Unknown is produced).

          Seams: the rules themselves are 03 and 04 §6. Read today's judges for their behavior, not their structure. Name resolution for locals, items and builtins may come from the old checker's `resolutions` table through origins. Member resolution needs types, so it moves into the elaborator. Statements are the next leaf; this one may elaborate expressions under a test harness only.

          Risks: the depth tests (as in the desugarer leaf). Checking time must stay linear: ldh-check's linearity probes are in the pre-release suite (`scripts/pre-release.sh`).
        criteria:
          - "Unit tests per judge cover each 04 §6 row and each want"
          - "Shadow mode runs; the plan doc names the command and today's difference count"

      - title: "Elaborate statements, declarations and whole programs into the typed AST"
        ref: elab-stmt
        blockedBy: [elab-expr]
        desc: |
          Why: the typed AST must cover a whole program before shadow mode can compare whole suites, and every position in part 12 ▸ Positions must get its `want` from the form's rule rather than from a per-statement handler.

          What: elaborate every core statement and declaration of part 12 ▸ The core language into the typed AST:
          - places and assignment;
          - calls with complete positional arguments (defaults elaborated once, at their declaration);
          - spawn and construction;
          - return;
          - conditions (Bool, rulings ▸ Fifty-fourth round 5);
          - every loop form, with its count as Count;
          - the waits;
          - race and par;
          - emit;
          - table cells (Exactly of the column type);
          - array rules;
          - raster bands;
          - test `set` and `expect`;
          - field and parameter defaults;
          - the declaration facts of part 12 ▸ The typed AST item 7.
          The checker produces the typed AST when a program has no errors. This extends `Checked`; the old fields stay.

          Seams: the core_ probes from the probes leaf should turn green under shadow mode as positions are covered. Un-ignoring them waits for the cut-over. The effects pass and the flow passes stay on the CST.
        criteria:
          - "Every row of part 12 ▸ Positions has a test under shadow mode"
          - "Under shadow mode every corpus program that checks clean yields a typed AST with no Unknown (a test)"

      - title: "The inference pre-pass: literal-only locals and event payloads"
        ref: infer
        blockedBy: [elab-stmt]
        desc: |
          Why: two inferences span more than one expression (part 12 ▸ Inference that stays). They run once over Core, before elaboration, and write their answers as annotations, so elaboration never revisits a choice (03 ▸ Inference rule 3).

          What:
          - Literal-only locals: the forward scan of 03:93 (question 230, Revisions 58, 61, 85 and 89). A compound assignment of literals is a step (rulings ▸ Fifty-fourth round 8). It writes the local's type into Core. W-WIDENED-LOCAL and D-ANNOTATION-NEEDED name the declaration.
          - Event payloads: the join of each event's emits. A literal-only payload takes the smallest type holding its literals, `u8` or `fx` by default (round 7; 04:30 as amended by the docs leaf).

          Seams: today's implementation is spread over literal_locals.rs, literal_scan.rs, literal_widen.rs and event_types.rs in ldh-check. Read them for behavior. The effects pass's binder typing (effects/binders.rs) re-derives binder types itself (project/gotchas.md). Leave it, since it moves with the effects pass later, but make sure the side tables it reads stay equal.
        criteria:
          - "The literal-local and event-type tests in ldh-check pass under shadow mode, or each difference is listed for the convergence leaf"

      - title: "Converge: classify every shadow-mode difference until none is unclassified"
        ref: converge
        blockedBy: [infer, docs]
        desc: |
          Why: the old checker's suite is the oracle but not an authority (rulings ▸ Fifty-fourth round 2). Ben: "it's possible the ldh-check tests don't capture some behavior correctly … we should look at the failures and decide whether to update the test to match the expected and desired behaviors." The cut-over waits until every difference has a decision.

          What: run ldh-check's, ldh-interp's and the corpus suites under shadow mode, and classify each failing test:
          - **New pipeline wrong:** fix the elaborator.
          - **Test captured the wrong behavior:** change it under the new typing, and give the reason in the commit, citing the ruling or design line.
          - **Sugar wording better:** per round 1, keep the old message or fix as the core rule's wording at that origin.
          - **Unclear:** queue it for Ben as a decision leaf, with options and a recommendation.

          Known cases (part 12 ▸ Origins): compound assignment's D-MIXED-TYPES against the core form's D-NARROWING, compound's remedy text, and clamp's single report. Keep a running table of the classes and counts in a dated finding.

          This leaf may take several sessions. Once the first run shows the difference families, split it by family (`job split`).
        criteria:
          - "Shadow mode passes every suite except tests listed in the finding with a classification awaiting Ben"
          - "The finding records each class, its count and the reproducing command"

      - title: "Cut over: the new typing is the checker's, the old judges are deleted"
        ref: cutover
        blockedBy: [converge]
        desc: |
          Why: until the old judges are gone, the codebase has two checkers, and the inventory's classes of defect can come back.

          What:
          - Make the new typing the default and remove the selection.
          - Derive `expr_types` and `resolutions` (ldh-check program.rs) from the typed AST by origin, so the effects pass, optional flow, exclusivity, the CFG checks, lints and fix keep working.
          - Delete the old judging paths named in part 12 ▸ What this retires, along with their now-dead helpers.
          - Un-ignore the core_ probes.
          - Record ldh-check's line count before and after (`wc -l crates/ldh-check/src/*.rs`) in the commit.

          Seams: lints and fix read diagnostics' codes and spans. Keep both stable, or change their tests with reasons, as in the convergence leaf. Run `cargo test -p ldh-interp` too: its tests run only programs the checker accepts (project/gotchas.md).
        criteria:
          - "None of the inventory's section 2a judging paths remains (grep), and the full gate passes"
          - "Every core_ probe passes un-ignored"

      - title: "ldh-interp evaluates typed-AST expressions and values"
        ref: interp-expr
        blockedBy: [converge]
        desc: |
          Why: the interpreter decides types in 27 places (inventory section 3) because the checker did not record what it inferred. The typed AST records it (design part 12 ▸ The typed AST), so the interpreter must stop re-deriving. 06 Revision 1 keeps it running the typed source, not LIR.

          What: port ldh-interp's expression evaluation (eval.rs, arith.rs, forms.rs, value.rs, fixed_lit.rs, dir_vec.rs, builtins.rs) to read typed-AST expressions.
          - Remove `Val::IntLit` and `Val::FixedLit`, and every by-value-shape type decision: typed_pair, literal_operand, store_like reading the type from the place's current value, the Dir operator list, and the cast's smallest-type guess.
          - A conversion happens only where the tree has a conversion node.
          - `to_scalar` no longer wraps silently, since an unproven fit can no longer reach it (project/gotchas.md: stores relied on that wrap).

          Seams: the typed AST is available under shadow mode before the cut-over. The statements half is the next leaf, so the same agent should take both in order.

          Risks: ldh-interp's stack is budgeted by weights in src/depth.rs (project/gotchas.md). Re-measure after changing eval or binary. fixtures/traces must still be reproduced.
        criteria:
          - "ldh-interp has no IntLit or FixedLit value and none of section 3's rows 1 to 14 or 18 (grep and tests)"
          - "cargo test -p ldh-interp passes, traces included"

      - title: "ldh-interp runs typed-AST statements, calls and lifecycle"
        ref: interp-stmt
        blockedBy: [interp-expr]
        desc: |
          Why: the second half of removing the interpreter's re-derivations (inventory section 3, rows 15 to 17 and 19 to 27).

          What: port statements, calls and lifecycle (stmts.rs, call.rs, exec.rs, lifecycle.rs, control.rs, consts.rs, model.rs) to the typed AST:
          - remove the second compound-assignment implementation (desugared away) and bind_args (calls arrive positional and complete);
          - take local storage types from the tree, not from annotation text;
          - read `repeat` and `max` counts as typed;
          - take the range binder's type from the tree;
          - take emit payloads as typed;
          - take root Actor fields, pool capacity and actor size from the declarations.
          This absorbs leaf r1IqLV.

          Seams: the drawing model and collisions (leaf qNbiK8) are not part of this. Coordinate if it is in flight.
        criteria:
          - "None of section 3's rows 15 to 17 or 19 to 27 remains, and r1IqLV's three facts are read from the typed AST"
          - "cargo test -p ldh-interp passes, traces included"

      - title: "Review the core-language pipeline and run the pre-release suite"
        ref: review
        blockedBy: [cutover, interp-stmt]
        desc: |
          Why: the plan's claim is structural: no position can skip a judge, and no executor decides a type. That needs a reader who did not build it (project/agents/review.md).

          What: an independent review of the desugarer, the elaborator, the typed AST and the interpreter port. It should try to find a position that bypasses `fit`, `operands` or `place`, a sugar row applied wrongly, an Unknown without a diagnostic, and an interpreter conversion with no node behind it. Then run `scripts/pre-release.sh`: the linearity probes guard against a quadratic elaborator.
        criteria:
          - "A fresh reviewer's findings are fixed or filed, with probes for each"
          - "scripts/pre-release.sh passes"

      - title: "Detail moving the effects, flow, exclusivity and CFG passes onto the typed AST"
        ref: later
        blockedBy: [cutover]
        labels: [decision]
        desc: |
          Why: after the cut-over, the effects pass (crates/ldh-check/src/effects, about 45 files), optional_flow.rs, exclusivity and the CFG checks still walk the CST and read side tables derived from the typed AST. That works, but it keeps a second view of the program, and effects/binders.rs re-derives binder types itself.

          What: decide, after the cut-over and with its measurements, whether and in what order to move them onto the typed AST, then write that plan. Options: move them one at a time, keep them on the CST indefinitely, or move only those that re-derive types.
        criteria:
          - "A dated plan or a backlog entry records the decision and its reasons"
```
