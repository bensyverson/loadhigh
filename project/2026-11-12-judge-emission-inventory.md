# Where today's checker emits the codes the three judges will own (2026-11-12)

Part 12 ▸ "Typing: one entry point" gives each diagnostic class to one of three judges (`fit`, `operands`, `place`), and the statements leaf's shadow mode will drop the old checker's emissions of judge-owned codes. This inventory lists every emission site of those codes in `crates/ldh-check/src`, with the function that holds the decision and the judge that should own it. A site that keeps its code outside the judges is marked non-typing. Counts are taken as of commit `e1483fa` plus the uncommitted tree (only `.jobs/log` is dirty).

## How the sites were found

Codes are Rust enum variants of `ldh_diag::Code` (catalog.rs: `TypeMismatch = "D-TYPE-MISMATCH"`), and every emission names the variant. Run from the repo root, in zsh (quote the glob):

- Direct sites: `grep -rnE 'Code::(TypeMismatch|Narrowing|LiteralRange|InexactLiteral|OptionalResult|EmitMismatch|MixedTypes|DivideByZero|NegateUnsigned|LetReassigned|RomWrite|BuiltinReadonly|ProtocolFieldReadonly|ParamReadonly)\b' crates --include='*.rs'`, then drop `/tests/` paths. No other crate emits any of these codes: the same grep outside `crates/ldh-check/src` finds nothing.
- Bare variant names without the `Code::` prefix: `grep -rn 'LiteralRange' crates/ldh-check/src` (the only hits that are not emissions are `ArithError::LiteralRange`, `FixedLiteralRange`, and the comparison at mixed_types.rs:289).
- Enclosing function: `/private/tmp/claude-501/-Users-ben-git-loadhigh/a502f3a4-ed1d-4a0e-803f-814a21bb79af/scratchpad/Fc0ylx-encl.py file:line ...` (a 10-line script: nearest preceding `fn` line; throwaway, not filed).
- Helper callers: `grep -rnE '\b(check_mismatch|check_value|narrowing|mixed_diagnostic|literal_beside|literal_beside_fixed|literal_overflow|saturating_range|optional_result|no_row|not_an_integer|mismatch_at|vector_operand|wrong_kind|param_readonly|divides_by_zero|negate_unsigned|destructuring_count|signed_shift_count|shift_count|range|index_literal|constant_index)\(' crates/ldh-check/src`, read by hand and filtered against the `fn` definitions.
- Codes whose catalog entries no source emits: `grep -rlE 'InexactDefaultField|ShiftSignedDivide|DivideInLoop|IndexUnchecked|CounterWrap' crates --include='*.rs'` finds only catalog.rs.

Sites under `core_lang/` are the new elaborator work, not the old checker; they are listed only where they emit a judge-owned code.

## Codes considered

From catalog.rs, by judge.

- fit: D-TYPE-MISMATCH, D-NARROWING, D-LITERAL-RANGE, W-INEXACT-LITERAL (question 213's remedy is built in `Checker::rounded`, mismatch.rs:186, which only decorates a D-TYPE-MISMATCH or D-LITERAL-RANGE and emits nothing itself), D-OPTIONAL-RESULT, D-EMIT-MISMATCH.
- operands: D-MIXED-TYPES, D-TYPE-MISMATCH and D-LITERAL-RANGE where an operator is the cause (question 368's rows, shift counts, vector rows), D-DIVIDE-BY-ZERO, D-NEGATE-UNSIGNED. No code names the `Dir` conversion or `~`/`!` apart from these: `~`'s refusal is D-TYPE-MISMATCH (binary.rs `not_an_integer`), `!` has none, and `Dir` rows go through `no_row`.
- place: D-LET-REASSIGNED, D-ROM-WRITE, D-BUILTIN-READONLY, D-PROTOCOL-FIELD-READONLY, D-PARAM-READONLY (all writability), and D-TYPE-MISMATCH for an `inout` argument. Doubtful, included and judged below: D-INOUT-IN-TASK, D-TEMPLATE-HOLE-NOT-ADDRESSABLE, D-UNION-EQUALITY, D-WAIT-ZERO, D-COUNT-RANGE.
- Not emitted anywhere (catalog only): W-SHIFT-SIGNED-DIVIDE, L-DIVIDE-IN-LOOP, L-INEXACT-DEFAULT-FIELD. Not judge-owned and left out: D-OPTIONAL-VALUE (check.rs:337, a declaration's type shape), D-TYPE-AS-VALUE, D-RNG-SEED-ZERO, D-LET-NOT-CONSTANT.

## D-TYPE-MISMATCH: 21 direct sites (20 in the old checker, in 17 files; 1 in the new desugarer)

| file:line | function | condition | judge | note |
|---|---|---|---|---|
| mismatch.rs:135 | `check_mismatch` | a value of type `got` where a place expects `want` (the hub; callers in the next table) | fit | |
| table.rs:84 | `typed_cell` | a table cell's literal or constant name is the wrong type for its column | fit | |
| wait_counts.rs:110 | `wait_stmt` | `wait` count is a fixed-point value (rounding remedy) | fit | want `Unsigned` |
| wait_counts.rs:126 | `wait_stmt` | `wait` count is any other non-integer type | fit | want `Unsigned` |
| tiles.rs:213 | `array_as_map` | a top-level `let` array of maps passed as `tile_at`/`settile`/`props_at`'s map | fit | doubtful: an argument meeting a parameter, but built by hand because `check_mismatch` leaves arrays unjudged and the `let` is untyped |
| literal_widen.rs:270 | `inout_mismatch` | `&p` is not exactly the `inout` parameter's type | place | part 12 gives `&p` to `place(p)`; called from `ref_argument` (literal_widen.rs:238) |
| loop_binders.rs:134 | `range_bounds_not_integers` | a range bound is known but not an integer | operands | part 12: a range's bounds go through `operands`; called from `range_bounds` (binary.rs:366) |
| binary.rs:255 | `not_an_integer` | operand of a bitwise operator or `~` is not an integer | operands | callers below |
| constant_ops.rs:236 | `signed_shift_count` | a shift count of signed type that is not constant | operands | shift-count rule; caller `shift_count` (constant_ops.rs:160) |
| constant_ops.rs:299 | `shift_operand_nodes_refused` | a shift's count is a known non-integer type | operands | shift-count rule |
| operator_rows.rs:137 | `no_row` | `a op b` has no 04 §6 row (question 368) | operands | callers below |
| operator_rows.rs:171 | `unequal_types` | `==`/`!=` on two types with no row | operands | called from `no_row` (operator_rows.rs:107) |
| literal_compared.rs:36 | `row_beside_literal` | a table row compared with an integer literal | operands | caller `compared_operands` (binary.rs:283) |
| arith_refusals.rs:179 | `mismatch_at` | helper: D-TYPE-MISMATCH at an operand beside a vector | operands | callers below |
| union_eq.rs:129 | `compared_mismatch` | a union compared with a value of another type | operands | doubtful: shares `union_equality` with D-UNION-EQUALITY; called at union_eq.rs:84 |
| implicit.rs:388 | `is_of_another_type` | `x is Q.v` where `Q` is not `x`'s type | non-typing | an `is` pattern's qualifier lookup; part 12 types the subject with `Nothing` and "looks the variant up in its type"; callers implicit.rs:360, 374. (**Corrected 2026-11-12, review rv47 S3:** the elaborator gives the same diagnostic, constructs.rs ▸ `is_of_another_type`, and shadow mode takes D-TYPE-MISMATCH from the elaborator, so this site is now guarded as a judge's site, `shadow::judge_site`, to keep one source.) |
| qualified_pattern.rs:135 | `qualified_of_another_type` | a `match` pattern's qualifier names another enum or union | non-typing | pattern lookup, as above; caller patterns.rs:40 |
| tuples.rs:162 | `destructuring_count` | a `let (a, b) = (1, 2, 3)` pattern and tuple differ in component count | non-typing | pattern shape; doubtful, since it says "D-TYPE-MISMATCH" about component counts; callers tuples.rs:131, desugar/binding.rs:64, 95 |
| palette_colors.rs:64 | `palette_colors` | a palette color name that is a declaration of another kind | non-typing | declaration shape |
| asset_names.rs:120 | `wrong_kind` | `play`, `music`, `on hit` name a declaration of the wrong kind | non-typing | name-kind check; doubtful, could be fit if those statements become positions; callers asset_names.rs:62 (`sound_name`), 147 (`hit_kind`) |
| core_lang/desugar/binding.rs:183 | `destructuring_count` (desugarer's copy) | same as tuples.rs:162 | non-typing | new code, not old; shadow mode must not drop it |

Callers of the helpers (the decision lives here):

| helper | caller file:line | function | judge |
|---|---|---|---|
| `check_mismatch` | write.rs:359 | `check_value` | fit |
| | args.rs:149 | `checked_argument` | fit |
| | returns.rs:30 | `return_value` | fit |
| | variant_args.rs:59 | `variant_args` | fit |
| | tiles.rs:243 | `settile_tile` | fit |
| | wait_forms.rs:62 | `shown_text` | fit |
| | typed_index.rs:296 | `integer_index` | fit (index wants `Integer`) |
| | typed_index.rs:317 | `foreign_index` | fit |
| | tuples.rs:108 | `tuple_operand` | operands (a tuple beside an operator) |
| | binary.rs:297 | `compared_operands` | operands (a comparison's sides) |
| `not_an_integer` | binary.rs:240 | `integer_operands` | operands |
| | constant_ops.rs:285 | `shift_operand_nodes_refused` | operands |
| | expr.rs:165 | `unary` (`~`) | operands |
| `no_row` | binary.rs:345 | `binary_no_row` (from `mixed`, binary.rs:305) | operands |
| | mixed_types.rs:246 | `compound_no_row` (compound assignment) | operands |
| `mismatch_at` (arith_refusals) | arith_refusals.rs:61, 67 | `scalar_before_vector` | operands |
| | arith_refusals.rs:135 | `vector_operand` (callers binary.rs:417 `operands_refused`, mixed_types.rs:452 `compound_value`) | operands |

## D-NARROWING: 1 direct site

| file:line | function | condition | judge |
|---|---|---|---|
| narrowing.rs:24 | `narrowing` | a wider number stored in a narrower place | fit |

Callers: write.rs:350 and write.rs:356, both in `check_value` (an `Int` into a narrower `Int`; a `Px` into an `Fx`). Arguments, locals, fields, defaults and returns reach it through `check_value`'s callers (table below).

`check_value` (write.rs:285) is the other hub: it emits D-LITERAL-RANGE, W-INEXACT-LITERAL and D-OPTIONAL-RESULT (via `optional_result`) itself, and D-NARROWING and D-TYPE-MISMATCH through `narrowing` and `check_mismatch`. All 16 call sites are `fit`:

| caller file:line | function | position |
|---|---|---|
| write.rs:63 | `assign` | assignment's right side |
| check.rs:395, 411 | `stmt` | annotated `let`, `var` |
| items.rs:125, 346, 360, 374 | `item`, `param_defaults`, `record_defaults`, `owner_body` | top-level `let`, parameter default, field defaults |
| args.rs:146 | `checked_argument` | argument |
| builtins.rs:366 | `rand_type` | `rand` argument given a want |
| ring_method.rs:253 | `pushed_variant` | ring push |
| raster.rs:59 | `band_values` | raster band |
| tuples.rs:88 | `tuple_expecting` | tuple component |
| chain_misuse.rs:152 | `list_items` | array element |
| optional_chain.rs:325 | `coalesce` | `??` right side |
| literal_fit.rs:77 | `check_arms` | each arm of an `if` value |
| test_set.rs:27 | `test_set` | a test's `set` |

## D-LITERAL-RANGE: 16 direct sites (part 12 says 17)

| file:line | function | condition | judge | note |
|---|---|---|---|---|
| write.rs:297 | `check_value` (closure `range`, calls at 332, 338, 343) | a literal `fx`/`px` value out of range in a place | fit | (**2026-11-12, review rv47 F3:** shadow mode did not drop this one, which pushed with `report_at`; it goes through `shadow::judge_site` now.) |
| write.rs:322 | `check_value` | an integer literal out of range in an integer place | fit | |
| typed_index.rs:171, 184 | `range` | a literal outside `arr.Index` (two wordings: empty array, otherwise) | fit | doubtful: callers are `index_literal_reported` (typed_index.rs:106, from `check_mismatch` and `index_literal`, i.e. a place) and `constant_index` (typed_index.rs:278, an index expression, want `Integer`); the second is not a place |
| wait_counts.rs:70 | `wait_stmt` | `wait` count past `u32` | fit | want `Unsigned`; doubtful: a count bound, not a type fit |
| wait_counts.rs:87 | `wait_stmt` | negative `wait` count | fit | want `Unsigned` |
| every_zero.rs:44 | `check` | `every N` count past `u32` | non-typing | a handler header's count, a declaration check beside D-WAIT-ZERO; doubtful |
| const_values.rs:396 | `constant_overflow` | an untyped constant's folded value overflows its type | operands | literal folding; called from `item` (items.rs:122) |
| literal_fit.rs:101 | `cast` | a checked cast of a literal the target does not hold | fit | doubtful: part 12 judges the literal "against the target of a cast"; no judge names casts |
| literal_fit.rs:164 | `compared_value` | a literal compared with a type that cannot hold it | operands | comparison sides; callers `compared_literal` (literal_fit.rs:127, 130), operand_ifs.rs:178 |
| binary.rs:431 | `literal_beside` | a literal operand its typed partner does not hold | operands | callers below |
| arith_refusals.rs:84 | `literal_overflow` | literal arithmetic past 64 bits | operands | folding; callers below |
| arith_refusals.rs:105 | `saturating_range` | two saturating literals no 32-bit type holds | operands | folding; callers binary.rs:327 (`mixed`) |
| arith_refusals.rs:148 | `literal_beside_fixed` | a fixed-point literal its partner does not hold | operands | callers below |
| constant_ops.rs:171 | `shift_count` | a negative literal shift count | operands | shift-count rule |
| constant_ops.rs:193 | `shift_count` | a shift count at or past the operand's width | operands | shift-count rule |

The brief's count of 17 includes mixed_types.rs:289, `d.code != Code::LiteralRange`, which reads the code and emits nothing.

Callers of the helpers (all operands):

| helper | caller file:line | function |
|---|---|---|
| `literal_beside` | binary.rs:400 | `operands_refused` |
| | mixed_types.rs:427 | `compound_value` |
| | operand_ifs.rs:120 | `operand_arms` |
| | one_type_args.rs:75 | `one_type_args` (`min`/`max`/`rand` arguments) |
| `literal_beside_fixed` | binary.rs:407 | `operands_refused` |
| | mixed_types.rs:430 | `compound_value` |
| | operand_ifs.rs:128 | `operand_arms` |
| | fixed_operands.rs:59 | `fixed_literal_operand` (callers `fixed_literal_operands` fixed_operands.rs:34, 35, itself called from `mixed` at binary.rs:314; mixed_types.rs:436 `compound_value`; operand_ifs.rs:180 `pair_literal`; literal_fit.rs:153 `compared_value`; one_type_args.rs:80) |
| `literal_overflow` | binary.rs:323 | `mixed` |
| | constant_ops.rs:132 | `checked_shift` |
| | expr.rs:147 | `unary` (negating `i64::MIN`) |

## W-INEXACT-LITERAL: 1 direct site

| file:line | function | condition | judge |
|---|---|---|---|
| write.rs:371 | `inexact` | a fixed-point literal that rounds inexactly in an `fx`/`px` place | fit |

Sole caller: write.rs:341, inside `check_value`. A fixed-point literal beside a typed operand has no such warning today (it is D-LITERAL-RANGE only), and neither does a table cell or `emit` payload.

## D-OPTIONAL-RESULT: 2 direct sites, 14 call sites of the helper

| file:line | function | condition | judge | note |
|---|---|---|---|---|
| chain_misuse.rs:176 | `optional_result` | a chain's optional value used as a value (stored, passed, returned, operand, condition, index, cast, printed, iterated, unary) | fit | the helper; callers below |
| chain_misuse.rs:264 | `lent_through_chain` | `&a?.b` passed as an `inout` argument | place | doubtful: the code is fit's by part 12, but the decision is about `&p` |

Callers of `optional_result` (each is the place that decides), judge in brackets: write.rs:303 `check_value` (fit); args.rs:135 `checked_argument` (fit); returns.rs:27 `return_value` (fit); chain_misuse.rs:152 via `check_value` (fit); chain_misuse.rs:156 `list_items` (fit); chain_misuse.rs:339 `stored_untyped` (fit); loop_binders.rs:33 `for_stmt` (non-typing: iterating, want `Nothing`); typed_index.rs:208 `index_expr` (fit, want `Integer`); holes.rs:101 `template` (non-typing: a hole, want `Nothing`); literal_fit.rs:90 `cast` (non-typing: an `as` operand, want `Nothing`); chain_misuse.rs:206 `condition`, 217 `typed_condition` (non-typing: want `Bool`; no judge owns conditions); chain_misuse.rs:356 `optional_operand`, 369 `optional_operand_nodes` (operands); expr.rs:138 `unary` (operands); literal_widen.rs:229 via `lent_through_chain` (place).

## D-EMIT-MISMATCH: 2 direct sites

| file:line | function | condition | judge | note |
|---|---|---|---|---|
| events.rs:252 | `emit` | an `emit` passes a different number of values than an earlier one | fit | doubtful: a count, not a type; decided by `admit` (events.rs:270) |
| events.rs:384 | `emit_mismatch` | an `emit` value of another type than the payload fixed by an earlier emit (second wording) | fit | decided by `admit`/`fits` (events.rs:270, 327), which call `mismatch` and `holds_int` |

## D-MIXED-TYPES: 2 direct sites, 4 callers of the helper

| file:line | function | condition | judge |
|---|---|---|---|
| mixed_types.rs:213 | `mixed_diagnostic` | helper: two operands that do not meet in one type | operands |
| mixed_types.rs:410 | `compound_value` | `x op= e` whose operands meet in another type than the place's (second wording) | operands |

Callers of `mixed_diagnostic`: mixed_types.rs:199 `mixed_types` (from `operands_refused`, binary.rs:393), mixed_types.rs:382 `compound_value`, operand_ifs.rs:225 `arms_mixed`, one_type_args.rs:66 `one_type_args`. The fan-in to `mixed_types`/`operands_refused` is `mixed` (binary.rs:331), `range_bounds` (binary.rs:372), and `operand_arms` (operand_ifs.rs:134).

## D-DIVIDE-BY-ZERO: 1 direct site

| file:line | function | condition | judge |
|---|---|---|---|
| constant_ops.rs:81 | `divides_by_zero` | a divisor that is a constant zero | operands |

Callers: binary.rs:318 `mixed`; constant_ops.rs:324 `compound_constant` (`x /= 0`, `x %= 0`).

## D-NEGATE-UNSIGNED: 1 direct site

| file:line | function | condition | judge |
|---|---|---|---|
| binary.rs:29 | `negate_unsigned` | unary minus on an unsigned integer, an index or a row | operands |

Sole caller: expr.rs:155 `unary`.

## Place codes (writability), all direct sites

| code | file:line | function | condition | judge | note |
|---|---|---|---|---|---|
| D-LET-REASSIGNED | write.rs:115 | `place` | a write to a `let` or binder local | place | |
| | write.rs:138 | `place` | a write to a top-level `let` | place | |
| D-ROM-WRITE | write.rs:142 | `place` | a write through a table name | place | |
| | write.rs:243 | `walk_segments` | a write to a row's field | place | |
| | table.rs:157 | `row_local_write` | a write through a local holding a row | place | caller write.rs:105 |
| D-PROTOCOL-FIELD-READONLY | write.rs:258 | `walk_segments` | a write to a `let` field through a protocol | place | |
| D-PARAM-READONLY | ring_method.rs:297 | `param_readonly` | a write to a read-only parameter | place | callers write.rs:120 (`place`), ring_method.rs:284 (`ring_write`) |
| D-BUILTIN-READONLY | write.rs:184 | `place` | a write to a runtime-set built-in | place | |
| | parts.rs:213 | `sprite_place` | a write to a sprite's `pending` | place | caller write.rs:163 |
| | parts.rs:335 | `map_place` | a write to a `double` map's `pending` | place | caller write.rs:171 |

`Checker::place(p, write)` (write.rs:87) is already one entry point for a place's type and writability, and an `inout` argument reaches it with `write = true` (literal_widen.rs:227). Other codes near it:

| code | file:line | function | judge | note |
|---|---|---|---|---|
| D-INOUT-IN-TASK | items.rs:271 | `callable` | non-typing | declaration shape (a `task` taking `inout`); doubtful, "writability of `&p`" in part 12 does not cover it |
| D-TEMPLATE-HOLE-NOT-ADDRESSABLE | stored_templates.rs:180 | `stored` | non-typing | a hole's address, not a place's type |
| D-UNION-EQUALITY | union_eq.rs:97 | `union_equality` | operands | doubtful: an operator-row refusal in spirit (`==` on a union), but question 368's rows do not name it |
| D-WAIT-ZERO | wait_counts.rs:33 and every_zero.rs:37 | `waits_zero`, `check` | non-typing | a constant count of 0, not a type or a range; doubtful |
| D-COUNT-RANGE | counts.rs:61 | `check` | non-typing | the retired "per-statement count judges" may include it; doubtful |

## Totals

Direct emission sites by code (old checker unless marked):

| code | sites | files |
|---|---|---|
| D-TYPE-MISMATCH | 20, plus 1 in `core_lang` | 17, plus 1 |
| D-NARROWING | 1 | 1 |
| D-LITERAL-RANGE | 16 | 9 |
| W-INEXACT-LITERAL | 1 | 1 |
| D-OPTIONAL-RESULT | 2 | 1 |
| D-EMIT-MISMATCH | 2 | 1 |
| D-MIXED-TYPES | 2 | 1 |
| D-DIVIDE-BY-ZERO | 1 | 1 |
| D-NEGATE-UNSIGNED | 1 | 1 |
| D-LET-REASSIGNED | 2 | 1 |
| D-ROM-WRITE | 3 | 2 |
| D-PROTOCOL-FIELD-READONLY | 1 | 1 |
| D-PARAM-READONLY | 1 | 1 |
| D-BUILTIN-READONLY | 3 | 2 |
| total | 56 old, plus 1 new | |

By judge, direct sites (a site's judge is the judge that should emit it, so the same code appears under more than one judge):

| judge | D-TYPE-MISMATCH | D-LITERAL-RANGE | other | total |
|---|---|---|---|---|
| fit | 5 | 6 (write 2, typed_index 2, wait 2) +1 cast = 7 | NARROWING 1, INEXACT 1, OPTIONAL-RESULT 1, EMIT-MISMATCH 2 | 17 |
| operands | 9 | 8 (const_values 1, literal_fit:164 1, binary 1, arith 3, constant_ops 2) | MIXED 2, DIV-ZERO 1, NEGATE 1 | 21 |
| place | 1 | 0 | OPTIONAL-RESULT 1, writability 10 | 12 |
| non-typing | 6 (1 of them new code) | 1 (every_zero) | none | 7 |

(Row sums: fit 5+7+5 = 17; operands 9+8+4 = 21; place 1+11 = 12; non-typing 6+1 = 7; 57 in all, the 56 old sites plus the new desugarer site.)

Helper fan-in, call sites that carry the decision: `check_value` 16; `check_mismatch` 10 (8 fit, 2 operands); `optional_result` 14; `literal_beside` 4; `literal_beside_fixed` 4 (plus 1 through `fixed_literal_operand`); `not_an_integer` 3; `no_row` 2; `mixed_diagnostic` 4; `narrowing` 2; `divides_by_zero` 2; `literal_overflow` 3.

## Doubtful, for the integrator

1. **The codes are not owned by one judge; the sites are.** D-TYPE-MISMATCH is emitted by all three (fit 5, operands 9, place 1) and by non-typing checks (6). D-LITERAL-RANGE is emitted by fit and by operands (and one non-typing). Part 12's "each diagnostic class is emitted by exactly one judge" holds only if "class" means site, and shadow mode must filter by site, not by code.
2. **D-LITERAL-RANGE "into a place" is fit's, but 9 of 16 sites are not into a place:** a literal beside a typed partner (`literal_beside`, `literal_beside_fixed`, `compared_value`, `fixed_literal_operand`), folding (`literal_overflow`, `saturating_range`, `constant_overflow`), and shift counts. I assigned all of these to operands. Part 12 should say so.
3. **Casts:** literal_fit.rs:101 refuses a checked cast of a literal the target cannot hold (D-LITERAL-RANGE, place "a cast"). Part 12 names the cast as a place where a literal is judged but gives no judge for it; I assigned fit.
4. **Counts:** `wait n` out of range (wait_counts.rs:70, 87) is fit by the `Unsigned` want, but `every N` (every_zero.rs:44), D-WAIT-ZERO and D-COUNT-RANGE are handler- or statement-shape checks that today share `count_past_u32`; they stay non-typing unless the statements leaf folds them in.
5. **D-OPTIONAL-RESULT has a place-flavored site:** `lent_through_chain` (chain_misuse.rs:264, `&a?.b` as `inout`). Its code is fit's by part 12; the decision belongs to `place`. Either `place` calls a shared emitter or part 12 moves this wording.
6. **Index literals:** typed_index.rs `range` is reached from a place (fit) and from `constant_index` for `a[5]` (want `Integer`, not a place). Both emit D-LITERAL-RANGE with the same wording today.
7. **Pattern and name-kind checks keep D-TYPE-MISMATCH** (implicit.rs, qualified_pattern.rs, tuples.rs and the desugarer's copy, palette_colors.rs, asset_names.rs). If the integrator wants D-TYPE-MISMATCH to belong to the judges only, these need a different code or an explicit exemption in shadow mode. The desugarer's copy (core_lang/desugar/binding.rs:183) is new code that shadow mode must not drop.
8. **tiles.rs `array_as_map`** is an argument meeting a parameter type, but the `let` is untyped today, so the type fit would see is Unknown unless the elaborator types it.
9. **D-UNION-EQUALITY** and the `==` mismatch in union_eq.rs are one function with two codes, one of which (D-UNION-EQUALITY) no part 12 judge names.
10. **D-EMIT-MISMATCH's count refusal** (events.rs:252) is an arity check against earlier emits, not a type meeting a place; `admit` also derives the payload type, which part 12 moves to "Inference that stays".
11. **Wording keyed by origin** (part 12 ▸ What this retires): `check_mismatch` and `check_value` take a `place` string (`local n`, `argument n of step`, `return of f`), and `rounded` builds question 213's remedy from `got` and `e`. The judge needs the same origin strings and `rounded`'s text to keep the golden diagnostics identical.
12. **Corrections to part 12's counts:** D-LITERAL-RANGE has 16 direct emission sites in 9 files, not 17. D-TYPE-MISMATCH has 20 direct sites in 17 files in the old checker, as part 12 says ("about 20 in 17"); the desugarer adds a 21st.
