//! Review rv238's F1 probes of 29cce1c9 ("Lowers a union variant's tag…,
//! and an `if` whose branches all end"), the half this leaf fixes.
//!
//! F1: a `guard let`'s (or `let … else`'s) `else` that cannot fall through
//! is legal — the checker says so ("the else block … reaches its end; it
//! must leave") — and the interpreter runs it and never enters what follows.
//! 29cce1c9's `if_stmt` fix closed the path only at the `if` itself: the
//! dead code it still lowered after an all-leaving `if` re-opened the
//! block, and a `match`, an infinite `loop`, a `repeat` or a `for` each
//! left the path open where the interpreter leaves it closed. Both the
//! lowerer and the interpreter must agree; the lowerer answered `internal
//! lowering error: a guard let's else that falls through`, a legal
//! program's compiler defect.
//!
//! The probes here are the reviewer's four shapes plus the shapes 08's
//! D-ELSE-MUST-LEAVE counts as leaving too (Revisions 1201, 1202 and 1260),
//! through each of the three checks that read the `else`: `guard_never`
//! (a `P?` of a protocol no kind conforms to), `guard_variant` (a union's
//! tag) and `guard_ref` (an optional reference).

use crate::support::lower_text;

const NEVER: &str = "game P { target: dmg, edition: 1 }\nrecord Cell { x: i8, y: i8 }\nprotocol Q { cell: Cell }\nvar seen: u8 = 0\nvar k: u8 = 2\n";

/// The program lowers, or the probe says why not.
fn lowered(name: &str, text: &str) -> ldh_ir::lir::Program {
    match lower_text(name, text) {
        Ok(p) => p,
        Err(e) => panic!("{name}: a legal program is refused: {e}"),
    }
}

/// The fixed shape: an `if`/`else` that both `return` as the `else`'s last
/// statement is closed (29cce1c9). The control: it passes.
#[test]
fn a_guard_else_ending_in_an_all_leaving_if_lowers() {
    lowered(
        "rv238-guard-if",
        &format!(
            "{NEVER}proc poke(p: Q?) {{\n  guard let s = p else {{\n    if seen == 0 {{ return }} else {{ return }}\n  }}\n  s.cell = Cell(x: 1, y: 2)\n  seen = 2\n}}\nscene S {{\n  poke(none)\n  loop {{ yield }}\n}}\nstart S\n"
        ),
    );
}

/// 29cce1c9 kept lowering what follows an all-leaving `if` as dead code,
/// and that dead block was left open: the guard's `else` then read as
/// falling through (`spawn_values.rs ▸ guard_never`), though the
/// interpreter never runs `seen = 9` and treats the continuation as dead.
/// The `if` is all-leaving; only the trailing dead statement made the
/// shape fail.
#[test]
fn a_guard_else_whose_all_leaving_if_is_followed_by_dead_code_lowers() {
    lowered(
        "rv238-guard-if-dead",
        &format!(
            "{NEVER}proc poke(p: Q?) {{\n  guard let s = p else {{\n    if seen == 0 {{ return }} else {{ return }}\n    seen = 9\n  }}\n  s.cell = Cell(x: 1, y: 2)\n  seen = 2\n}}\nscene S {{\n  poke(none)\n  loop {{ yield }}\n}}\nstart S\n"
        ),
    );
}

/// A `match` is exhaustive by the checker's rule and every arm leaves, so
/// the `else` never falls through — the interpreter runs one arm and stops
/// the proc. `matches.rs` entered its join unconditionally, so the guard
/// saw it open.
#[test]
fn a_guard_else_ending_in_an_all_leaving_match_lowers() {
    lowered(
        "rv238-guard-match",
        &format!(
            "{NEVER}proc poke(p: Q?) {{\n  guard let s = p else {{\n    match k {{\n      0 => {{ seen = 1; return }}\n      _ => {{ return }}\n    }}\n  }}\n  s.cell = Cell(x: 1, y: 2)\n  seen = 2\n}}\nscene S {{\n  poke(none)\n  loop {{ yield }}\n}}\nstart S\n"
        ),
    );
}

/// A scene's `loop` never exits without a `break`, so the guard's `else`
/// cannot fall through, though `while_stmt` entered the loop's exit block
/// anyway.
#[test]
fn a_guard_else_ending_in_an_infinite_loop_lowers() {
    lowered(
        "rv238-guard-loop",
        &format!(
            "{NEVER}var r: Q? = none\nscene S {{\n  guard let s = r else {{\n    loop {{ yield }}\n  }}\n  seen = 2\n  loop {{ yield }}\n}}\nstart S\n"
        ),
    );
}

/// `repeat 1 { return }` makes exactly one pass and returns, so the `else`
/// leaves, though `repeat_stmt` entered the block after it anyway.
#[test]
fn a_guard_else_ending_in_a_repeat_that_always_leaves_lowers() {
    lowered(
        "rv238-guard-repeat",
        &format!(
            "{NEVER}proc poke(p: Q?) {{\n  guard let s = p else {{\n    repeat 1 {{ return }}\n  }}\n  s.cell = Cell(x: 1, y: 2)\n  seen = 2\n}}\nscene S {{\n  poke(none)\n  loop {{ yield }}\n}}\nstart S\n"
        ),
    );
}

/// The reviewer's four shapes again through a union's `guard let`, whose
/// else `matches.rs ▸ guard_variant` closes rather than `guard_never`.
#[test]
fn a_union_guard_else_whose_all_leaving_if_is_followed_by_dead_code_lowers() {
    lowered(
        "rv238-guard-union-dead",
        &format!(
            "{NEVER}union U {{ A(x: u8 = 4), B }}\nvar u: U = U.B\nproc poke() {{\n  guard let .A(q) = u else {{\n    if seen == 0 {{ return }} else {{ return }}\n    seen = 9\n  }}\n  seen = 2\n}}\nscene S {{\n  poke()\n  loop {{ yield }}\n}}\nstart S\n"
        ),
    );
}

/// The dead-code shape through an optional reference's guard
/// (`spawn_values.rs ▸ guard_ref`), which a `Q?` of a protocol no kind
/// conforms to does not reach. That check never refused a fall-through
/// `else` — it jumped on to the bound block — so this probe was green
/// before the fix too; it keeps the `else`'s dead tail from becoming a
/// jump to what follows the guard.
#[test]
fn a_reference_guard_else_whose_all_leaving_if_is_followed_by_dead_code_lowers() {
    lowered(
        "rv238-guard-ref-dead",
        &format!(
            "{NEVER}actor B 8x8 sprite dot {{ }}\nvar b: B? = none\nproc poke() {{\n  guard let s = b else {{\n    if seen == 0 {{ return }} else {{ return }}\n    seen = 9\n  }}\n  seen = 2\n}}\nscene S {{\n  poke()\n  loop {{ yield }}\n}}\nstart S\n"
        ),
    );
}

/// A `match` whose every arm leaves, through the union's guard.
#[test]
fn a_union_guard_else_ending_in_an_all_leaving_match_lowers() {
    lowered(
        "rv238-guard-union-match",
        &format!(
            "{NEVER}union U {{ A(x: u8 = 4), B }}\nvar u: U = U.B\nproc poke() {{\n  guard let .A(q) = u else {{\n    match k {{\n      0 => {{ seen = 1; return }}\n      _ => {{ return }}\n    }}\n  }}\n  seen = 2\n}}\nscene S {{\n  poke()\n  loop {{ yield }}\n}}\nstart S\n"
        ),
    );
}

/// A scene's `loop` that never exits, through the union's guard (a proc
/// may not wait in one).
#[test]
fn a_union_guard_else_ending_in_an_infinite_loop_lowers() {
    lowered(
        "rv238-guard-union-loop",
        &format!(
            "{NEVER}union U {{ A(x: u8 = 4), B }}\nvar u: U = U.B\nscene S {{\n  guard let .A(q) = u else {{\n    loop {{ yield }}\n  }}\n  seen = 2\n  loop {{ yield }}\n}}\nstart S\n"
        ),
    );
}

/// `repeat 1 { return }` makes one pass and returns, through the union's
/// guard.
#[test]
fn a_union_guard_else_ending_in_a_repeat_that_always_leaves_lowers() {
    lowered(
        "rv238-guard-union-repeat",
        &format!(
            "{NEVER}union U {{ A(x: u8 = 4), B }}\nvar u: U = U.B\nproc poke() {{\n  guard let .A(q) = u else {{\n    repeat 1 {{ return }}\n  }}\n  seen = 2\n}}\nscene S {{\n  poke()\n  loop {{ yield }}\n}}\nstart S\n"
        ),
    );
}

// ---- The other shapes 08's rule counts as leaving (Revisions 1201, 1202, 1260) ----

/// A `for` over a range that surely runs a pass, every pass of which
/// leaves, leaves (08 Revision 1202). Its exit was entered anyway, as
/// `repeat`'s was.
#[test]
fn a_guard_else_ending_in_a_for_that_always_leaves_lowers() {
    lowered(
        "rv238-guard-for",
        &format!(
            "{NEVER}proc poke(p: Q?) {{\n  guard let s = p else {{\n    for i in 0..3 {{ return }}\n  }}\n  s.cell = Cell(x: 1, y: 2)\n  seen = 2\n}}\nscene S {{\n  poke(none)\n  loop {{ yield }}\n}}\nstart S\n"
        ),
    );
}

/// A call of a callable that cannot return ends the path (08 Revision
/// 1260), so the `else` leaves where the call was placed.
#[test]
fn a_guard_else_ending_in_a_call_that_cannot_return_lowers() {
    lowered(
        "rv238-guard-call",
        &format!(
            "{NEVER}proc away() {{ goto S }}\nproc poke(p: Q?) {{\n  guard let s = p else {{\n    away()\n  }}\n  s.cell = Cell(x: 1, y: 2)\n  seen = 2\n}}\nscene S {{\n  poke(none)\n  loop {{ yield }}\n}}\nstart S\n"
        ),
    );
}

/// A `par` every branch of which leaves leaves (08 Revision 69: "a `par`
/// with one that does").
#[test]
fn a_guard_else_ending_in_an_all_leaving_par_lowers() {
    lowered(
        "rv238-guard-par",
        &format!(
            "{NEVER}proc poke(p: Q?) {{\n  guard let s = p else {{\n    par {{ return }} with {{ return }}\n  }}\n  s.cell = Cell(x: 1, y: 2)\n  seen = 2\n}}\nscene S {{\n  poke(none)\n  loop {{ yield }}\n}}\nstart S\n"
        ),
    );
}

/// A `race` every branch of which leaves leaves.
#[test]
fn a_guard_else_ending_in_an_all_leaving_race_lowers() {
    lowered(
        "rv238-guard-race",
        &format!(
            "{NEVER}proc poke(p: Q?) {{\n  guard let s = p else {{\n    race {{ return }} with {{ return }}\n  }}\n  s.cell = Cell(x: 1, y: 2)\n  seen = 2\n}}\nscene S {{\n  poke(none)\n  loop {{ yield }}\n}}\nstart S\n"
        ),
    );
}

// ---- The wide-text half of review rv238 (F2, F3), from leaf `hvnr6v` ----
//
// F2: a wide record's text field is built by `text_store.rs ▸ text_parts_wide`,
// whose zip dropped a value's leaves past the wide run's 129 copy bytes before
// any copy site saw them; F3: the spawn arm keyed on the field's slot, which
// depends on whether the program stores any template.

const NARROW: &str = "a saved text's glyphs into a narrower text place (05 ▸ Save/SRAM)";

/// The program lowers, or the probe says why not.
fn lowered_value(name: &str, text: &str) -> ldh_ir::lir::Program {
    match lower_text(name, text) {
        Ok(p) => p,
        Err(e) => panic!("{name}: a legal program is refused: {e}"),
    }
}

/// A program with `n` holes of type `u16`, each naming a local (so a stored
/// template copies it): `n * 2` copy bytes.
fn template(n: usize) -> String {
    "{x:1}".repeat(n)
}

/// A saved record's text field is a wide text place: descriptor, count and
/// 128 glyph numbers, 130 leaves. 64 `u16` holes are 128 copy bytes, which
/// fit its 129; 65 are 130, which do not. The direct store of 65 refuses by
/// name (417bf7fa's net). The construction of the same record must refuse
/// too: `text_parts_wide` zips the narrow value (131 leaves) into the wide
/// staging (130) and drops the 65th hole's high byte, and the copy site then
/// sees 130 into 130 and copies the truncated value.
#[test]
fn a_template_wider_than_a_wide_texts_run_is_refused_inside_a_record_too() {
    const HEAD: &str = "game P { target: dmg, edition: 1, sram: 8192 }\nrecord N { name: text, hp: u8 }\nvar party: N[2] saved\n";
    // The direct store is refused by name: the value's 131 leaves do not fit
    // the place's 130.
    let direct = lower_text(
        "rv238-field-65",
        &format!(
            "{HEAD}scene S {{\n  let x: u16 = 300\n  party[0].name = \"{}\"\n  loop {{ yield }}\n}}\nstart S\n",
            template(65)
        ),
    )
    .expect_err("a template past the wide run is refused at the field");
    assert!(
        direct.to_string().contains(NARROW),
        "the direct store's refusal: {direct}"
    );
    // The construction must refuse by the same name.
    match lower_text(
        "rv238-cons-65",
        &format!(
            "{HEAD}scene S {{\n  let x: u16 = 300\n  party[0] = N(name: \"{}\", hp: 1)\n  loop {{ yield }}\n}}\nstart S\n",
            template(65)
        ),
    ) {
        Err(e) => assert!(
            e.to_string().contains(NARROW),
            "the construction's refusal: {e}"
        ),
        Ok(p) => {
            let last = p
                .text_descs
                .iter()
                .flatten()
                .filter_map(|d| match d {
                    ldh_ir::lir::DescPiece::CopyU16 { offset, .. } => Some(*offset),
                    _ => None,
                })
                .max();
            panic!(
                "a record built with a template wider than the wide run lowered; \
                 its last copy starts at offset {last:?} and is 2 bytes wide, so \
                 its second byte is never copied into the wide staging"
            );
        }
    }
}

/// The control: 64 holes fit (128 copy bytes), so both stores lower.
#[test]
fn a_template_that_fits_a_wide_texts_run_lowers_through_both() {
    const HEAD: &str = "game P { target: dmg, edition: 1, sram: 8192 }\nrecord N { name: text, hp: u8 }\nvar party: N[2] saved\n";
    lowered_value(
        "rv238-field-64",
        &format!(
            "{HEAD}scene S {{\n  let x: u16 = 300\n  party[0].name = \"{}\"\n  loop {{ yield }}\n}}\nstart S\n",
            template(64)
        ),
    );
    lowered_value(
        "rv238-cons-64",
        &format!(
            "{HEAD}scene S {{\n  let x: u16 = 300\n  party[0] = N(name: \"{}\", hp: 1)\n  loop {{ yield }}\n}}\nstart S\n",
            template(64)
        ),
    );
}

/// A `saved` text's own start is a copy site's: its value is laid out at the
/// program's widest template's copies (130 with 65 holes), which is one more
/// leaf than the wide place's 130, so the store refuses by name as a record
/// field's does (05 ▸ Save/SRAM, Revision 1364: the guard's reach is the
/// value's and the place's leaf counts). It never lowers truncated.
#[test]
fn a_saved_texts_own_start_past_the_wide_run_is_refused_by_name() {
    const HEAD: &str = "game P { target: dmg, edition: 1, sram: 8192 }\nvar s: text = \"HI\" saved\nvar t: text = \"\"\n";
    let e = lower_text(
        "rv238-saved-65",
        &format!(
            "{HEAD}scene S {{\n  let x: u16 = 300\n  t = \"{}\"\n  loop {{ yield }}\n}}\nstart S\n",
            template(65)
        ),
    )
    .expect_err("a saved text's start past the wide run is refused");
    assert!(e.to_string().contains(NARROW), "the start's refusal: {e}");
    // 64 holes are 128 copy bytes: the start's 129 leaves fit the wide 130,
    // and its head is copied as any narrow value's is.
    lowered_value(
        "rv238-saved-64",
        &format!(
            "{HEAD}scene S {{\n  let x: u16 = 300\n  t = \"{}\"\n  loop {{ yield }}\n}}\nstart S\n",
            template(64)
        ),
    );
}

/// A wide text passed as a spawn argument is refused by the width's name —
/// 417bf7fa's new arm says so when the field's slot is one leaf. With any
/// stored template in the program the field's slot is 1 + copies leaves
/// (`text_store.rs ▸ copy_bytes`), the new arm's `Some` no longer matches, and
/// the value falls to `(_, None)`'s "this spawn argument", which does not say
/// why. The refusal's wording is the design's (05 ▸ Save/SRAM, Revision
/// 1364: "with the wording a narrow text field's store already gave").
#[test]
fn a_wide_text_spawn_argument_with_a_template_in_the_program_says_why() {
    let e = lower_text(
        "rv238-spawn-templated",
        "game P { target: dmg, edition: 1, sram: 8192 }\nvar saved_name: text = \"HERO\" saved\nvar n: u8 = 0\nvar t: text = \"\"\nactor P 8x8 {\n  name: text = \"\"\n}\nscene S {\n  let m: u8 = n\n  t = \"{m}\"\n  spawn P(name: saved_name)\n  loop { yield }\n}\nstart S\n",
    )
    .expect_err("a wide text spawn argument is refused");
    assert!(
        e.to_string().contains(NARROW),
        "the refusal names the width: {e}"
    );
}

/// The control: without a stored template the field's slot is one leaf, and
/// the arm names the width already.
#[test]
fn a_wide_text_spawn_argument_with_no_template_says_why() {
    let e = lower_text(
        "rv238-spawn-plain",
        "game P { target: dmg, edition: 1, sram: 8192 }\nvar saved_name: text = \"HERO\" saved\nactor P 8x8 {\n  name: text = \"\"\n}\nscene S {\n  spawn P(name: saved_name)\n  loop { yield }\n}\nstart S\n",
    )
    .expect_err("a wide text spawn argument is refused");
    assert!(
        e.to_string().contains(NARROW),
        "the refusal names the width: {e}"
    );
}

/// The arm's other side: a text spawn argument is not built at either width
/// (patterns.md Errata 415), so with a stored template a *narrow* argument
/// must refuse by name too — before, the field's slot grew past one leaf, the
/// arm did not match, and the record arm copied it.
#[test]
fn a_narrow_text_spawn_argument_with_a_template_in_the_program_refuses_by_name() {
    let e = lower_text(
        "rv238-spawn-narrow-templated",
        "game P { target: dmg, edition: 1, sram: 8192 }\nvar n: u8 = 0\nvar t: text = \"\"\nactor P 8x8 {\n  name: text = \"\"\n}\nscene S {\n  let m: u8 = n\n  t = \"{m}\"\n  spawn P(name: \"HI\")\n  loop { yield }\n}\nstart S\n",
    )
    .expect_err("a narrow text spawn argument is not built");
    assert!(
        e.to_string().contains("a text spawn argument"),
        "the refusal names the argument: {e}"
    );
}
