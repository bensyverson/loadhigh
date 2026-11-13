# Shadow mode's differences, classified (2026-11-12)

> **Converged (2026-11-13, leaf `X2YWKn`, at `0aeb4c4` plus the rv30 remedy):** one difference is left, and it waits on the interpreter port, not on Ben. `cargo test --workspace --no-fail-fast --features ldh-check/core-typing > target/x2ywkn-shadow-run.txt 2>&1`, then `grep -E "^test .* FAILED|has overflowed"`: exactly one failing test, ldh-interp `rv35::a_compound_literal_through_a_let_is_refused_and_into_a_literal_local_is_its_plain_form` (family B6: `k += N` is a step, so the checker accepts it, and the interpreter types `k` the old way until leaves `52Pfen` and `YiU7Z2` port it). The other one, ldh-check `rv30_probes::the_remedy_names_the_places_type_when_the_shift_goes_straight_into_it`, was B3 in a non-judge code: D-ANNOTATION-NEEDED is no judge's, so shadow mode took today's remedy, `(1 as u8) << n` into an `fx`; today's checker now names `fx` or `px` for a fixed-point place too (literal_shift.rs ▸ `ShiftPlace`; 04 §6 Revision 130), and the test asserts it in both modes. No class D item is open.

Leaf `Uvu80N`, first pass. Shadow mode runs the elaborator beside today's checker and takes every judge-owned diagnostic from the elaborator (design part 12 ▸ Typing; `crates/ldh-check/src/shadow.rs`; the plan's step 3). Each failing test under it is a difference. This finding sorts every one into the leaf's four classes and groups the classes into families, each a candidate work leaf.

## The run

- **Commit:** `b2f4b9d` (local HEAD, after fix50; gap68 and embed not merged).
- **Command:** `cargo test --workspace --features ldh-check/core-typing --no-fail-fast > target/uvu80n-shadow-run.txt 2>&1`, grouped with `python3 -I -B scripts/shadow_diffs.py target/uvu80n-shadow-run.txt`.
- **Result:** 169 failing tests: 162 in ldh-check, 6 in ldh-interp, 1 in ldh-help. That is the count measured at `403299b`, unchanged.
- **Probes** were run with `cargo run -q -p ldh --features ldh-check/core-typing -- check <file>` and again without the feature. The files are scratch under `target/uvu80n-probes/`, not kept.

The authorities were design parts 03, 04, 08 and 12 and the rulings log, with later rounds overruling earlier ones. Today's checker served as an oracle only.

## Counts

| class | meaning | tests |
|---|---|---|
| **A** | the new pipeline is wrong: the elaborator must change | 47 |
| **B** | the test captured the wrong behavior: it must change under the new typing | 65 |
| **C** | sugar wording: same fault, different message, span or remedy | 18 |
| **D** | unclear: needs Ben | 1 |
| **gap68** | belongs to leaf `Gq9lnJ`'s remainder (gap68: sprite parts and asset `pending`, `settile`/`tile_at` through the map's tileset, table names as values); not classified deeply | 38 |
| | **total** | **169** |

In every C item, **today's wording should win**, kept as the core rule's wording at that origin (rulings ▸ Fifty-fourth round 1). So C items change the elaborator, not the test. The one exception is the code a compound assignment reports, which is question D1 below.

## Families

Each row is a candidate leaf. Sizes: **S** is under a day for one agent with tests; **M** is about a day.

| family | class | tests | likely files | size | decision? |
|---|---|---|---|---|---|
| **A1. Typed constants fold in their type.** A typed top-level `let` whose value overflows is D-LITERAL-RANGE. A constant zero divisor (`let Z: u8 = ~255`, `let ZX: fx = 0`, a constant folded from `0.0`) is D-DIVIDE-BY-ZERO. | A | 13 | `elab/operands_fold.rs`, `exact.rs`, `untyped_globals.rs`, `operands_report.rs` (divide by zero); reuse `const_values.rs` | M | Overflow rests on [question 401](design/11-open-questions.md), which is still open and built provisionally as (a); the zero divisor rests on rulings ▸ Fiftieth round 8 |
| **A2. An untyped top-level fixed-point constant is not judged at its declaration.** Today `let H = 128.0` and `let C = A + 1000` (with `A = 0.0`) draw "does not fit fx … in a value no context types" at the `let`. Such a constant is its literal at each use (04:82; rulings ▸ Fifty-sixth round 2). | A | 7 | `core_lang/desugar` (constant inlining; Revision 4 left a constant folded from `0.0` as a name), `elab/untyped_globals.rs` | S | none |
| **A3. Chained values (optional-chaining P3, rulings ▸ Fifty-second round 16).** These need: D-OPTIONAL-RESULT at every consumer (a condition, `!`, `&&`/`||`, a range bound, `as`, an index, a hole, `min`/`max`/`clamp`/`rand`, an array literal, a call argument such as `abs(b?.vx)`, which today gives D-TYPE-MISMATCH); an `if` with a chained arm that is optional and legal under `??`; `match b?.hp { 3 => … }` matching the value; and one report for `(b?.xs)[0]`. | A | 8 | `elab/chains.rs`, `fit.rs`, `if_expr.rs`, `patterns.rs`, `builtin_calls.rs`, `stmt_forms.rs` | M | none |
| **A4. Poison after a refusal (one fault, one error; rulings ▸ Fifty-eighth round).** A no-result call after D-NO-RESULT should read Unknown. A body of a second `fn f` should not be typed against the first `f`'s signature. | A | 3 | `elab/calls.rs`, `program_decls.rs` | S | none |
| **A5. Frames, animations and `TileProps` in `fit`.** These are refused today and silent here: `let n: u8 = stand`, `self.anim = walk1` (a frame into `Anim?`). Also, "expected TileProps, found TileProps": two `TileProps` types, like the two-`Dir` bug gap67 fixed. | A | 5 | `elab/fit_typed.rs`, `asset_members.rs`, `members.rs` | S | none (hand to gap68 if it is in scope) |
| **A6. Shifts.** `0 << 70` is refused, but 04 §6 ▸ Shifts (Revision 71) refuses only a left shift of two literals whose exact value is past 64 bits. A literal shifted by a signed count needs both D-ANNOTATION-NEEDED and the count's D-TYPE-MISMATCH (rulings ▸ Fifty-first round 7); only the first is given. | A | 3 | `elab/operands_shift.rs` | S | none |
| **A7. `min`/`max` with three or more arguments go unjudged.** `max(n, s, w)` checks clean (probe); it should be D-MIXED-TYPES, as today's checker reports it. | A | 1 | `elab/builtin_calls.rs`, `operands.rs` | S | none |
| **A8. Single rules, one test each.** A range of two literal bounds (03 ▸ Arrays: `0..256` is a `u8`). A payload variant named bare (part 12 Revision 6's defect). `abs` of an `Index` (03:22). A table indexed by another table's `Row`. `.calm` against `u8` (D-TYPE-MISMATCH, not "u8.calm is not declared"). A `use std.platformer { TILE_SHIFT }` constant read bare. A literal fitted to a known place type after D-LET-REASSIGNED. | A | 7 | `operands_range.rs`, `constructs.rs`, `builtin_calls.rs`, `tables.rs`, `contextual.rs`, `std_names.rs`, `stmts.rs` | S each | none |
| **B1. A `none` arm in `match` is refused (rulings ▸ Sixty-first round 1).** These are flow tests that used `none => …` to narrow. Rewrite them with `if let` or `guard let` so they still test flow. Two side points: D-NEVER-NONE on a `none` arm now doubles the refusal (drop that case at the cut-over), and the pattern's remedy reads "convert it (as), or change the declaration", which should say to drop the arm and unwrap with `if let`. | B | 16 | tests: `flow_typing`, `optional_flow`, `round49_flow`, `round51_chain_types`, `rv21_fixes`, `rv26_*`, `rv28_fixes`, `rv31_probes`; remedy in `elab/patterns.rs` | M | none |
| **B2. The probes compare against `ldh_check::check`.** That function *is* the elaborator under shadow mode, so the comparison no longer measures anything. The shared `DECLS` also hold `var one: Walker = none` and `var hp: Hp = none`, which 03:41 refuses: today's checker misses them and the elaborator reports them. | B | 22 | `tests/it/rv45_probes.rs`, `rv46_probes.rs`, `core_elab_members.rs` | S | none: gate `today()` on `not(feature = "core-typing")` or freeze its expectations, and fix the `DECLS` |
| **B3. An integer value never goes into `fx` or `px` implicitly (rulings ▸ Fifty-ninth round 2).** Affected: `(a * 16, 8)` into a `v2`, `let p: px = k`, `pos += (k, 0)`, `f = (1 as u8) << n`, and the s4 corpus's `blocks` (`i16` into `px`) and `shmup` (`u8` into `px`). The s4 programs need `as px`. Their third finding, `pal = … none`, waits on decision `sh8Cjg`. | B | 5 | tests and `fixtures/parse/s4/{blocks,shmup}.ldh` | S | none |
| **B4. A compound assignment widens a narrower integer (rulings ▸ Sixty-fourth round 1; 04 Revision 107).** `w += n` and `w += n * 2` are clean now. | B | 5 | `hard_line.rs`, `rv34_probes.rs`, `rv36/mod.rs` | S | none |
| **B5. `if` expressions (rulings ▸ Fifty-fourth round 10; part 12 Revision 7).** A mixed `if` operand is D-MIXED-TYPES at the `if`, not D-LITERAL-RANGE at the partner. `fx` with `px` arms is `px`. An `if` of literals by a constant shift folds value by value. `check` pushes `want` into each arm, so two arms give two reports. Side point: the new remedy for a mixed `if` is prose ("write a cast in one value, so both are one type: n as u16"). Per 08 it should be written code, `if c { n as u16 } else { k }`, marked interpreter-checked where the cast narrows. | B | 7 | `rv32_probes.rs`, `rv37/mod.rs`, `rv40/mod.rs`; remedy in `elab/if_expr.rs` | S | none |
| **B6. Inference that stays (part 12; rulings ▸ Fifty-fourth round 7 and 8).** A literal-only local has one type at every use. A literal-only payload is typed. `let K = w0` is a `u16`. `k += N` (with `N` = 300) is a step, so `k` is a `u16`. In ldh-interp, the interpreter still types `k` the old way until the port (plan step 5). | B | 5 | `event_binders.rs`, `rv17_probes.rs`, `rv20_fixes.rs`; ldh-interp `rv35` | S | none |
| **B7. A literal is judged where it meets its type.** `0.0 - 128.0 - 1.0` into `fx` and `(200.0) as fx` are refused by the checker, not stopped at run time (04:82, 03:21). An inexact `127.99` or `127.998` gets W-INEXACT-LITERAL as an operand or an `emit` value. | B | 4 | `events.rs`, `rv40/mod.rs`; ldh-interp `exact_literals.rs`, `rv30` | S | none |
| **B8. A signed `wait` count is its own fault.** `wait Z` with `Z: i8 = 0` gets both D-WAIT-ZERO and D-TYPE-MISMATCH (rulings ▸ Fiftieth round 7; part 12 ▸ Positions: `wait n` is `Unsigned`). `round51_shifts` already follows this rule for shifts. | B | 1 | `rv29_probes.rs` | S | none |
| **C1. Compound assignment's wording (part 12 ▸ Origins, the known cases).** For `f += p`, `vel += pos` and `n += 0.5`, today's message and remedy (`write f += p as fx (interpreter-checked)`, `add a vel2 to vel, or make vel a v2`, `write n += round(f) as u8, or n += f as u8 to floor`) beat the new ones, which write `clamp(f += p, …)`, `(n as fx) += 0.5` and a `v2`-local recipe, none of them code a reader can write. | C | 8 | `elab/operands_pair.rs`, `fit_typed.rs`, `report.rs` (keyed on `Hidden::CompoundOperator`) | S | **D1** (which code) |
| **C2. A parenthesized operand's span.** The elaborator's span drops the parentheses. That breaks the remedy text (`n << ( ((m + 1) as u8)`), the messages (`0 - 1` for `(0 - 1)`), the remedy grouping (`(n as u16) + 1 + w`) and one *fix*: `-(n + n as i16)` is a different program. Today's wording wins: the span covers the parentheses. | C | 6 | `core_lang/desugar` (origins of a parenthesized expression), `elab/report.rs` | S | none |
| **C3. Other wordings, today's winning.** A union compared with another type ("expected Mood in a comparison with m"). A row local's ROM-write remedy. A nested array rule named by its own type. `clamp`'s report naming `v`, not `clamp(v, lo, hi)`: the known `clamp` case, where the single report already holds and only the operand's name differs. | C | 4 | `operands_report.rs`, `place.rs`, `array_rule.rs`, `builtin_calls.rs` | S | none |

## Questions for Ben (class D)

**D1. Which code does a compound assignment report at its store?** This decides family C1 and 04 §6's text. `f += p` (an `fx` `f`, a `px` `p`) is `f = f + p`, a `px` stored into an `fx`. Today's checker says D-MIXED-TYPES ("f += p gives px, and f is an fx"). The core form says D-NARROWING. `vel += pos` is today's D-MIXED-TYPES against the core form's D-TYPE-MISMATCH (a `v2` stored into a `vel2`). 04 §6 Revision 85 names D-MIXED-TYPES for the second.

- (a) **The core form's code, with the compound wording.** D-NARROWING for `f += p` and D-TYPE-MISMATCH for `vel += pos`, each with today's message and remedy at the compound origin. 04 §6 and the help pages change to name the core code.
- (b) **Keep D-MIXED-TYPES at a compound origin.** This lets the origin choose the code.

*Recommendation: (a).* Rulings ▸ Fifty-fourth round 1 and part 12 ▸ Origins say an origin supplies the span and the words, never the rule. The reader still gets today's message and fix.

> **Ruled and built (2026-11-13, rulings ▸ Sixty-seventh round 2; leaf `D79VGY`):** (a). Both checkers report D-NARROWING for `f += p` and D-TYPE-MISMATCH for `vel += pos` in the compound wording (08 and 04 §6 ▸ Revision 110), and the elaborator's compound D-MIXED-TYPES remedies convert the right side as today's do (`n -= w as u8 (interpreter-checked)`, `n += round(f) as u8, or …`). Family C1's tests pass with and without the feature (crates/ldh-check/tests/it/compound_core_code.rs).

**D2. Is unary minus on a vector legal?** In `ldh-interp rv35`, `vel = -vel` (a `vel2`) runs today, and today's checker accepts it. The elaborator refuses it: "expected a number in operand of -, found vel2". 04 §6 gives unary `-` no vector row, and no ruling names it.

- (a) **Legal, componentwise.** Add a row to 04 §6: `-v` is `(-v.x, -v.y)` in the vector's type, checked like `-` on each component. Then the elaborator's `operands_unary.rs` accepts it.
- (b) **Refused.** The remedy writes `vel * -1` or `(0, 0) - vel`.

> **Ruled and built (2026-11-13, rulings ▸ Sixty-seventh round 3; leaf `D79VGY`):** (a); 04 §6 ▸ Revision 111 adds the row, and the elaborator types `-v` as `v`'s vector type. `ldh-interp rv35::wrapping_saturating_extremes_ranges_vectors_and_fixed_point` passes under the feature. The other `rv35` test failing there, `a_compound_literal_through_a_let_…`, is family B6, not D2.

*Recommendation: (a).* It is the bounce idiom, both executors already do it, and 04 §6 defines `-` componentwise for two vectors.

Already queued elsewhere, not repeated here: decision `sh8Cjg` (`pal = … none` in the s4 `shmup`), [question 401](design/11-open-questions.md) (family A1's overflow).

## Every failing test

The crate is ldh-check unless named. Line references are to the design parts and the rulings log.

| test | class | family | reason |
|---|---|---|---|
| event_binders::an_event_never_emitted_with_a_typed_value_leaves_its_binders_unknown | B | B6 | A literal-only payload is typed `u8` (rulings ▸ Fifty-fourth round 7; part 12 Revision 11), so `let b: bool = u` is refused |
| events::literals_an_fx_or_px_holds_agree | B | B7 | `emit Big(127.99)` into an `fx` payload is inexact: W-INEXACT-LITERAL (part 12: `fit` owns it) |
| fixed_into_integer::a_compound_assignment_of_a_fixed_literal_writes_an_integer | C | C1 | New remedy `(n as fx) += 0.5` is no code; today's wins |
| fixed_into_integer::a_compound_assignment_of_an_fx_names_both_conversions | C | C1 | The same; today's `n += round(f) as u8, or n += f as u8 to floor` wins |
| fixed_into_integer::a_compound_assignment_of_an_fx_operation_parenthesizes_the_floor | C | C1 | The same |
| flow_typing::a_binder_after_a_none_arm_is_the_reference | B | B1 | A `none` arm is refused (rulings ▸ Sixty-first round 1); rewrite with `guard let` |
| flow_typing::after_a_match_whose_none_arm_falls_through_the_name_is_unnarrowed | B | B1 | The same |
| forty_fourth_round::props_at_is_tileprops_of_bool_fields | A | A5 | "expected TileProps, found TileProps": two `TileProps` types |
| forty_sixth_names::a_call_with_no_result_as_an_argument_an_operand_or_a_condition_is_no_result | A | A4 | A second error after D-NO-RESULT; the call should be Unknown (rulings ▸ Fifty-eighth round) |
| forty_sixth_names::the_built_in_dir_and_tile_props_and_a_neighbor_name_check_clean | A | A5 | Two `TileProps` types |
| forty_sixth_types::an_actors_anim_is_an_animation_of_its_kinds_sprite | A | A5 | `self.anim = walk1`, a frame into `Anim(hero)?`, is accepted |
| gaps1::a_return_that_fits_or_is_unknown_stays_legal | B | B3 | `(a * 16, 8)`: a `u8` into a `px` component (rulings ▸ Fifty-ninth round 2) |
| gaps2::an_imported_constant_has_its_type | A | A8 | `use std.platformer { TILE_SHIFT }` read bare is not typed (gap67's std names cover `m.CONST`, not an import list) |
| gaps3::settiles_tile_is_of_the_maps_tileset | gap68 | | `settile` through the map's tileset |
| gaps3::tile_at_is_the_maps_tile_kind | gap68 | | `tile_at` through the map's tileset |
| gaps3::tile_at_types_and_counts_its_arguments | gap68 | | `tile_at` |
| gaps4::a_frame_is_typed_by_its_sprite | A | A5 | `let n: u8 = stand` is accepted |
| gaps4::an_animation_is_typed_by_its_sprite | A | A5 | `let n: u8 = walk` is accepted |
| gaps5::a_range_binder_passes_where_its_type_fits | A | A8 | 03 ▸ Arrays: two literal bounds give the smallest type holding every value, so `0..256` is a `u8`; the elaborator makes it a `u16` |
| hard_line::a_compound_assignment_of_another_integer_type_is_mixed | B | B4 | `w += n` widens (rulings ▸ Sixty-fourth round 1) |
| hard_line::a_compound_operand_is_cast_on_its_leaves_in_the_remedy | C | C2 | The remedy drops the written parentheses; today's `((n as u16) + 1) + w` wins |
| hard_line::a_compound_assignment_whose_result_is_not_the_places_type_is_mixed | C | C1 | `f += p`: the known case; today's wording wins, code per D1 |
| hard_line::a_typed_constant_whose_folded_value_overflows_is_out_of_range | A | A1 | `let B: u8 = A + A` folds past `u8` (question 401, provisional (a)) |
| fixtures::the_s4_corpus_checks_clean | B | B3 | `blocks` and `shmup` store integers in `px` (rulings ▸ Fifty-ninth round 2), so the corpus needs `as px`; `shmup`'s `pal` `none` waits on `sh8Cjg` |
| literals::a_complement_in_a_typed_constant_flips_within_its_type | A | A1 | A typed constant `~` folding to 0 is a zero divisor (rulings ▸ Fiftieth round 8) |
| literals::saturating_literals_fold_in_their_type | A | A1 | `let Z: u8 = M - 255` is a constant zero divisor |
| optional_flow::alive_a_handler_binding_and_a_match_that_falls_through | B | B1 | `none` arm (rulings ▸ Sixty-first round 1) |
| part_remedies::a_number_set_to_a_part_is_offered_the_conversion | gap68 | | Sprite parts |
| round49_flow::a_match_binder_keeps_a_kind_nothing_kills | B | B1 | `none` arm |
| round49_flow::a_none_arm_after_a_wait_that_cannot_kill_never_matches | B | B1 | `none` arm; D-NEVER-NONE now doubles it |
| round49_flow::a_none_arm_on_a_narrowed_local_never_matches | B | B1 | The same |
| round49_flow::a_none_arm_where_the_value_may_be_none_is_legal | B | B1 | `none` arm |
| round50_constants::a_shift_of_two_literals_within_64_bits_is_clean | A | A6 | `0 << 70` is exactly 0; 04 §6 ▸ Shifts (Revision 71) refuses only an exact value past 64 bits |
| round51_chain_types::a_pool_subscript_binds_and_tests_as_an_optional | B | B1 | `match bs[2] { none => … }` |
| round51_chain_types::the_consumers_of_a_chained_value_are_clean | B | B1 | `match b?.hp { none => … }` |
| round51_shifts::a_literal_shifted_by_a_signed_count_draws_both_rules | A | A6 | The signed count's D-TYPE-MISMATCH is missing beside D-ANNOTATION-NEEDED (rulings ▸ Fifty-first round 7) |
| rv11_probes::a_bare_payload_variant_of_another_type_reports_the_mismatch_alone | A | A8 | `var m: Mode = Act.Move` is accepted (part 12 Revision 6 defect) |
| rv14_fixes::a_union_compared_with_another_type_is_a_type_mismatch | C | C3 | Today's "expected Mood in a comparison with m, found Act (Act.Idle)" names the variant; it wins |
| rv17_probes::a_top_level_let_in_an_emit_has_one_type_in_both_passes | B | B6 | `let K = w0` is a `u16` by its value (03; rulings ▸ Fifty-sixth round 2), so the `emit`s disagree |
| rv18_fixes::kinds_of_two_tilesets_compared_name_both | gap68 | | `tile_at` through the map's tileset |
| rv18_fixes::the_tileset_with_every_kind_types_the_map | gap68 | | `settile` |
| rv18_probes::a_literal_index_out_of_range_in_a_field_default_and_a_var | A | A8 | After D-LET-REASSIGNED, `i = 7` against `foes.Index` (a known type) is not range-checked |
| rv18_probes::a_tile_kind_is_no_integer | gap68 | | `tile_at` |
| rv18_probes::an_index_in_min_max_and_arithmetic | A | A8 | `abs(i)` with an `Index` is refused; an `Index` counts as its integer (03:22, part 12 `fit`) |
| rv18_probes::another_tilesets_kind_in_a_compare | gap68 | | `tile_at` |
| rv18_probes::another_tilesets_kind_to_settile | gap68 | | `settile` |
| rv18_probes::tile_at_from_pixel_and_wide_coordinates | gap68 | | `tile_at` |
| rv19_fixes::a_fn_declared_twice_is_refused_once | A | A4 | The second `f`'s body is typed against the first's return type |
| rv20_fixes::a_no_result_proc_as_an_operand_or_condition_is_no_result_alone | A | A4 | A second error after D-NO-RESULT |
| rv20_fixes::a_second_typed_assignment_joins_the_first | B | B6 | A literal-only local has one type at every use (part 12 ▸ Inference that stays; Revision 11 lists it) |
| rv20_fixes::pin_a_value_reading_another_name_is_no_step | B | B6 | The same; and never a silent Unknown (rulings ▸ Fifty-eighth round) |
| rv20_probes::idiomatic_literal_locals_check_clean | B | B3 | `pos += (k, 0)`: a `u8` local into a `px` component (rulings ▸ Fifty-ninth round 2) |
| rv21_fixes::a_name_tested_by_while_wait_or_match | B | B1 | `none` arm |
| rv21_fixes::pin_match_arm_binders_check_clean | B | B1 | `none` arm |
| rv22_refusals::a_checked_cast_of_a_literal_its_type_does_not_hold_is_out_of_range | C | C2 | `0 - 1` for the written `(0 - 1)`; today's wins |
| rv26_fixes::a_binder_narrowed_before_a_break_does_not_reach_a_later_binder | B | B1 | `none` arm |
| rv26_fixes::a_later_binder_tested_before_use_is_clean | B | B1 | `none` arm |
| rv26_probes::a_later_binder_of_the_same_name_is_not_narrowed | B | B1 | `none` arm |
| rv26_types::a_row_locals_rom_write_names_the_copy | C | C3 | Today's "write var r: Foe where r is declared …" is more specific; it wins |
| rv26_types::a_subscript_of_another_arrays_index_or_tables_row_is_a_mismatch | A | A8 | `bosses[r]` with another table's `Row` is accepted (arrays are refused correctly) |
| rv28_fixes::a_none_arm_on_an_optional_stays_legal | B | B1 | `none` arm on a `Dir?` |
| rv28_fixes::a_shift_count_of_a_signed_type_is_a_mismatch_in_every_form | A | A6 | As `round51_shifts` |
| rv28_probes::a_named_constant_zero_divisor_or_wide_count_is_refused | A | A1 | `x %= Z` with `let Z: u8 = 0` |
| rv29_fixes::a_typed_constant_is_judged_in_its_type_at_each_operation | A | A1 | A typed constant's fold overflows its type |
| rv29_probes::a_named_or_written_zero_wait_is_one_diagnostic_wherever_it_stands | B | B8 | `wait Z`, `Z: i8`: the signed count is its own fault (rulings ▸ Fiftieth round 7) |
| rv29_probes::a_typed_constant_that_wraps_to_zero_is_refused_at_its_let_only | A | A1 | Typed constant overflow |
| rv29_probes::a_wrapping_typed_constant_is_out_of_range_at_its_let_only | A | A1 | Typed constant overflow |
| rv29_probes::each_spelling_of_a_named_constant_is_followed | A | A1 | `f / ZX` with `let ZX: fx = 0` |
| rv29_probes::the_signed_count_remedy_for_a_binary_count_checks_once_written | C | C2 | The remedy's span drops parentheses; today's wins |
| rv30_probes::the_remedy_names_the_places_type_when_the_shift_goes_straight_into_it | B | B3 | `f = (1 as u8) << n`: a `u8` into `fx` (rulings ▸ Fifty-ninth round 2) |
| rv31_fixes::a_parenthesized_chain_says_where_it_ends | A | A3 | D-OPTIONAL-RESULT repeats D-OPTIONAL-UNCHECKED (one fault, one error) |
| rv31_fixes::an_if_expression_with_a_chained_branch_is_optional | A | A3 | `(if f { b?.hp } else { 0 }) ?? 1` is refused; the `if` is optional |
| rv31_fixes::each_condition_refuses_a_chained_value | A | A3 | A chained `bool?` condition is accepted |
| rv31_fixes::each_new_consumer_names_its_use | A | A3 | Consumers are not D-OPTIONAL-RESULT (P3) |
| rv31_probes::rv31_f3_a_chained_bool_as_a_condition_is_refused | A | A3 | `if b?.alive` is accepted |
| rv31_probes::rv31_pool_idioms_stay_clean | B | B1 | `match bs[0] { none => … }` |
| rv31_probes::rv31_the_ruled_consumers_of_a_chained_value_are_clean | A | A3 | `match b?.hp { 3 => … }` is refused |
| rv32_probes::a_complement_of_a_typed_constant_folds_in_its_type | A | A1 | Typed constant zero divisor |
| rv32_probes::a_typed_let_of_a_complement_that_is_zero_is_a_constant_zero | A | A1 | The same |
| rv32_probes::a_u8_sum_in_a_u16_let_is_out_of_range_in_u8 | A | A1 | Typed constant overflow |
| rv32_probes::an_if_of_literals_past_its_place_is_out_of_range | B | B5 | `(if ok { 200 } else { 2 }) << 2` folds value by value (part 12 Revision 7), so 800 into `u8` is refused, as `200 << 2` is today |
| rv32_probes::signed_count_remedies_check_once_written | C | C2 | `w << ( (m as u8)`: the span drops parentheses |
| rv33_probes::a_chained_value_into_a_call_a_return_or_a_store_is_refused | A | A3 | `abs(b?.vx)` is D-TYPE-MISMATCH, not D-OPTIONAL-RESULT (P3) |
| rv33_probes::a_chained_value_through_a_built_in_a_list_or_a_loop_is_refused | A | A3 | `rand(b?.hp)` and `[b?.hp, 1]` are silent |
| rv34_fixes::a_lossless_remedy_casts_the_leaves_of_a_nested_operand | C | C2 | Remedy grouping; today's wins |
| rv34_probes::f1_compound_remedy_without_spaces | B | B4 | `w+=n` widens |
| rv34_probes::f2_compound_place_type_remedy_is_unparenthesized | C | C1 | The narrowing remedy `clamp(f += p + p, …)` is no code |
| rv34_probes::f4_one_type_remedy_covers_every_argument | A | A7 | `max(n, s, w)` is clean |
| rv34_probes::sound_remedies_followed_check_clean | B | B4 | `w += n` widens |
| rv36::f3_pins_the_compound_forms_that_are_refused_and_the_widening_that_is_legal | C | C1 | `vel += pos`: code per D1, today's wording |
| rv36::f5_a_compound_remedy_casts_the_leaves_of_a_nested_operand | B | B4 | `w += n * 2` widens (04 Revision 107) |
| rv36::f4_pins_dir_under_times_and_the_vector_with_scalar_rule | C | C1 | `vel += pos` |
| rv36::f5_pins_the_plain_remedy_on_the_leaves | B | B4 | `w += n` widens |
| rv36::f7_pins_that_the_scalar_cast_checks_clean | C | C1 | `vel += pos`'s remedy |
| rv37::every_suggestion_applied_checks_clean | B | B5 | `n = if b { f } else { f }`: `want` is pushed into each arm (part 12 ▸ An if expression), so two reports |
| rv40::f3_a_compared_literal_beside_an_if_is_range_checked | B | B5 | A mixed `if` operand is D-MIXED-TYPES at the `if` (rulings ▸ Fifty-fourth round 10) |
| rv40::f3_a_fixed_literal_beside_an_if_is_range_checked | B | B5 | `fx` and `px` arms meet in `px` (part 12 Revision 7), so `+ 200.0` fits |
| rv40::f3_an_integer_literal_beside_an_if_is_reported_at_the_literal | B | B5 | Rulings ▸ Fifty-fourth round 10 |
| rv40::f4_a_compound_if_remedy_names_the_narrowing_value | B | B5 | The fault moves to the `if`; the new remedy is prose and should be code (08) |
| rv40::f4_the_if_operand_remedy_applied_checks_clean | B | B5 | The same |
| rv40::sound_no_false_refusals | B | B7 | W-INEXACT-LITERAL for `f + 127.998` is a warning, not a refusal; the test should count errors |
| rv43_probes::rv43_a_fixed_zero_folded_into_a_constant_still_divides_by_zero | A | A1 | `let B = A * 3` from `A = 0.0` is a zero divisor (Revision 4 left it a name) |
| rv44_fixed_constants::a_fixed_constant_argument_out_of_fx_range_is_refused | A | A2 | The `let` is judged with no context |
| rv44_fixed_constants::a_fixed_constant_out_of_px_range_is_refused | A | A2 | The same |
| rv44_fixed_constants::a_negative_one_literal_fixed_constant_out_of_fx_range_is_refused | A | A2 | The same |
| rv44_fixed_constants::fixed_constants_in_range_are_accepted | A | A2 | `take(C)` into `px` should be clean |
| rv44_fixed_constants::rv44_red_a_fixed_constant_out_of_fx_range_is_accepted | A | A2 | Refuse at the use, not the `let` |
| rv44_fixed_constants::rv44_red_a_one_literal_fixed_constant_out_of_fx_range_is_accepted | A | A2 | The same |
| rv45_probes::rv45_ok_inexact_literal_in_a_fold_warns_as_today | B | B2 | `today()` is the elaborator under the feature; `DECLS` hold `var one: Walker = none` |
| rv45_probes::rv45_red_dir_plus_scalar_at_the_dir_as_04_88_and_today | B | B2 | The same |
| rv45_probes::rv45_red_literal_shifted_by_typed_constant | B | B2 | The same |
| rv45_probes::rv45_red_negative_shift_count_span_is_the_count | B | B2 | The same |
| rv45_probes::rv45_red_parenthesized_operand_span_as_today | B | B2 | The same |
| rv45_probes::rv45_red_px_partner_literal_range_remedy_says_use_px | B | B2 | The same |
| rv45_probes::rv45_red_row_beside_literal_keeps_todays_remedy | B | B2 | The same |
| rv45_probes::rv45_survey_against_today | B | B2 | The same (186 rows, each the `DECLS` line) |
| rv46_probes::rv46_a_checked_cast_of_an_if_of_literals_is_refused_value_by_value | B | B2 | The same, plus `var hp: Hp = none` |
| rv46_probes::rv46_a_wrapping_cast_of_an_if_of_literals_wraps | B | B2 | The same |
| rv46_probes::rv46_an_empty_ring_initializer_is_clean | B | B2 | The same |
| rv46_probes::rv46_an_integer_literal_cast_to_fx_is_judged_against_fx | B | B2 | The same |
| rv46_probes::rv46_an_unannotated_array_of_literals_is_typed | B | B2 | The same |
| rv46_probes::rv46_array_rule_length_is_checked | B | B2 | The same |
| rv46_probes::rv46_inout_argument_through_a_chain_worded_as_today | B | B2 | The same |
| rv46_probes::rv46_min_literal_range_worded_as_today | B | B2 | The same |
| rv46_probes::rv46_not_single_kind_spans_the_kind_as_today | B | B2 | The same |
| rv46_probes::rv46_ok_places_match_today | B | B2 | The same |
| rv46_probes::rv46_ok_values_match_today | B | B2 | The same |
| rv46_probes::rv46_rand_into_an_index_or_fx_place_is_no_type_mismatch | B | B2 | The same |
| rv46_probes::rv46_push_literal_range_worded_as_today | B | B2 | The same |
| rv46_probes::rv46_ring_method_param_readonly_worded_as_today | B | B2 | The same |
| rv4_fixes::a_variant_payload_by_position_out_of_order_is_refused | A | A8 | `.calm` against `u8` should be D-TYPE-MISMATCH, not "u8.calm is not declared" |
| rv5_fixes::a_write_to_a_double_maps_pending_is_read_only | gap68 | | An asset's `pending` (a map's; check that it is in gap68's scope) |
| rv5_probes::pending_passed_inout_is_read_only | gap68 | | `lead.pending` |
| rv6_fixes::a_table_copied_into_an_array_var_of_another_length_is_a_mismatch | gap68 | | A table read as a value |
| rv6_fixes::a_table_of_another_row_count_is_a_mismatch_naming_its_rows | gap68 | | A table read as a value |
| rv6_probes::a_nested_rule_mismatch_names_the_rules_own_type | C | C3 | Reported at element 0, not on the whole rule; today's (names `u8[2][3]`) wins |
| rv7_fixes::the_readonly_remedy_names_the_place_to_read | gap68 | | `lead.pending` |
| thirty_ninth_round::a_call_of_a_fn_returning_a_parts_enum_is_not_a_number | gap68 | | Sprite parts |
| thirty_ninth_round::a_frame_named_like_the_enum_does_not_hide_it_as_a_type | gap68 | | Sprite parts |
| thirty_ninth_round::a_kept_look_does_not_fit_another_part | gap68 | | Sprite parts |
| thirty_ninth_round::a_frame_named_like_the_enum_wins_in_a_value_position | gap68 | | Sprite parts |
| thirty_ninth_round::a_local_of_a_parts_enum_refuses_a_number | gap68 | | Sprite parts |
| thirty_ninth_round::a_local_of_a_parts_enum_is_not_a_number | gap68 | | Sprite parts |
| thirty_ninth_round::a_number_as_a_parts_enum_has_that_type | gap68 | | Sprite parts |
| thirty_ninth_round::a_number_set_to_a_part_is_offered_the_conversion | gap68 | | Sprite parts |
| thirty_ninth_round::a_parameter_of_a_parts_enum_refuses_a_number_and_an_unknown_variant | gap68 | | Sprite parts |
| thirty_ninth_round::a_part_named_with_a_capital_is_a_type_too | gap68 | | Sprite parts |
| thirty_ninth_round::a_qualified_parts_variant_has_its_enums_type | gap68 | | Sprite parts |
| thirty_ninth_round::a_proc_may_return_a_parts_enum | gap68 | | Sprite parts |
| thirty_ninth_round::a_top_level_var_of_a_parts_enum_is_not_a_number_when_read | gap68 | | Sprite parts |
| thirty_ninth_round::a_top_level_var_of_a_parts_enum_refuses_a_number | gap68 | | Sprite parts |
| thirty_ninth_round::a_var_declared_before_its_sprite_still_has_the_parts_enum | gap68 | | Sprite parts |
| thirty_ninth_round::a_record_field_of_a_parts_enum_refuses_a_number | gap68 | | Sprite parts |
| thirty_ninth_round::an_actor_field_may_be_a_parts_enum | gap68 | | Sprite parts |
| thirty_seventh_round::a_number_is_not_a_variant | gap68 | | Sprite parts |
| thirty_seventh_round::a_part_is_typed_by_its_enum | gap68 | | Sprite parts |
| thirty_seventh_round::pending_is_read_only | gap68 | | `lead.pending` |
| thirty_seventh_round::pending_is_typed_bool | gap68 | | `lead.pending` |
| twenty_ninth_round::a_tables_rows_are_its_row_record | gap68 | | A table indexed as a value (`foes[0].hp`) |
| twenty_fourth_round::widenings_upcasts_and_unknowns_are_not_mismatches | B | B3 | `let p: px = k`: a `u8` into `px` (rulings ▸ Fifty-ninth round 2) |
| twenty_ninth_round_effects::clamp_takes_one_type_and_abs_its_operands | C | C3 | The known `clamp` case: one report either way; today's names `v`, and wins |
| verify_probes::negate_a_parenthesized_sum_wraps_it_whole | C | C2 | The fix writes `-(a + b as i16)`, a different program; today's `-((a + b) as i16)` wins |
| ldh-help examples_check::every_code_page_example_gives_its_code_or_checks_clean | gap68 | | The D-BUILTIN-READONLY page's `lead.pending = false` |
| ldh-interp exact_literals::an_exact_literal_result_past_its_place_stops_never_wraps | B | B7 | `0.0 - 128.0 - 1.0` folds to −129.0, which `fx` refuses at check time (04:82; part 12 ▸ Literals) |
| ldh-interp rv30::the_parenthesized_fixed_remedy_stops_typed | B | B7 | `(200.0) as fx`: a literal cast is judged against its target (03:21; part 12 Revision 8) |
| ldh-interp rv32::a_typed_constant_computes_in_its_type | A | A1 | Typed constant overflow at the `let` |
| ldh-interp rv35::a_compound_literal_through_a_let_is_refused_and_into_a_literal_local_is_its_plain_form | B | B6 | `k += N` is a step (rulings ▸ Fifty-fourth round 8), so the checker accepts it; the interpreter types `k` the old way until the port |
| ldh-interp rv35::wrapping_saturating_extremes_ranges_vectors_and_fixed_point | D | D2 | `vel = -vel`: unary minus on a vector |
| ldh-interp rv38::literal_only_locals_negate_and_abs_in_their_type_at_every_width | A | A2 | `let H = 128.0` is refused at its declaration with no context |

## Next

- Split `Uvu80N` by family (`job split`).
- A1 to A8 are elaborator leaves, and A5 may go to gap68.
- B1 to B8 are test edits, each commit citing its ruling.
- C1 to C3 change the elaborator's wording.
- D1 and D2 wait on Ben.
- Rerun this classification after gap68 and embed merge, since their 38 rows should leave the list.
