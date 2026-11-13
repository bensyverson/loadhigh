//! Review rv46's probes of the elaborator's place judge and remaining
//! expression forms (commit e63e52a) and the rv45 fixes (a72bee8). Each
//! probe asserted what the design or today's checker says and failed on the
//! code as reviewed (named `rv46_red_…`, or `rv46_suspected_…` where it
//! rested on a reading no ruling settled); leaf 0kQEMl fixed each and kept
//! it as a regression test under its name without the prefix. `rv46_ok_…`
//! probes record what was checked and found sound. The comparisons with
//! today's checker run without the `core-typing` feature only (see `today`).

use ldh_check::core_lang::debug::{Probe, ProbeWant, probe, probe_body};

use super::core_elab_members::DECLS;
use super::shadow::CORE_TYPING;

const MORE: &str = "proc bump8(inout x: u8) { x += 1 }
fn id8(n: u8) -> u8 { return n }
fn take(k: u8) { }
record Box3 { r: foe_kinds.Row }
var b3: Box3 = Box3(r: .SLIME)
let LIM: u8 = 9
";

fn src(line: &str) -> String {
    format!("{DECLS}{MORE}{line}\n")
}

fn parsed(line: &str) -> [ldh_syntax::Parse; 1] {
    let s = src(line);
    let parses = [ldh_syntax::check("t.ldh", &s)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    parses
}

fn elab(line: &str, want: ProbeWant) -> Probe {
    probe(&parsed(line), want, false)
}

fn into(ty: &str, value: &str) -> Probe {
    elab(&format!("var probe: {ty} = {value}"), ProbeWant::Declared)
}

fn body(line: &str) -> Probe {
    probe_body(&parsed(line))
}

/// Today's checker: each diagnostic as `CODE [text] message | remedy`, as
/// the probe prints them (no fixes). None in shadow mode
/// (tests/it/shadow.rs): there `ldh_check::check` takes every judge-owned
/// diagnostic from the elaborator, so it is no oracle for the elaborator's
/// probe, and today's checker cannot run alone in that build (its judge
/// sites are dropped at compile time, src/shadow.rs). Each comparison holds
/// without the feature.
fn today(line: &str) -> Option<Vec<String>> {
    if CORE_TYPING {
        return None;
    }
    let s = src(line);
    let p = ldh_syntax::check("t.ldh", &s);
    let all = ldh_check::check(&[p]).diagnostics;
    let shown = all.iter().filter(|d| !d.code.name().starts_with("L-"));
    Some(
        shown
            .map(|d| {
                format!(
                    "{} [{}] {} | {}",
                    d.code.name(),
                    s[d.primary.start..d.primary.end].trim(),
                    d.message,
                    d.remedy.as_deref().unwrap_or("")
                )
            })
            .collect(),
    )
}

/// Asserts `new` is what today's checker gives for `line`, where it runs
/// alone (see [`today`]).
fn as_today(new: &[String], line: &str) {
    if let Some(old) = today(line) {
        assert_eq!(new, old, "{line}");
    }
}

/// Asserts today's checker is clean on `line`, where it runs alone.
fn clean_today(line: &str) {
    if let Some(old) = today(line) {
        assert!(old.is_empty(), "{line}: {old:?}");
    }
}

fn codes(p: &Probe) -> Vec<String> {
    p.diags
        .iter()
        .map(|d| d.split(' ').next().unwrap_or("").to_owned())
        .collect()
}

/// An `if` of `n` literal values, each `v`, nested in its `else`s.
fn chain(n: usize, v: &str) -> String {
    format!(
        "{}{v}{}",
        format!("if ok {{ {v} }} else {{ ").repeat(n - 1),
        " }".repeat(n - 1)
    )
}

// ---- places (part 12 ▸ Typing, judge 3)

/// calls.rs ▸ member_call: a ring method in an expression takes its
/// receiver by `as_place`, never `place(p, Write)`, so `pop` through a
/// read-only parameter is accepted. Today: D-PARAM-READONLY
/// (ring_method.rs ▸ ring_write); the call statement `r.push(1)` is judged.
#[test]
fn rv46_ring_pop_in_an_expression_through_a_read_only_parameter() {
    let line = "proc probe(r: ring<u8, 4>) { take(r.pop() ?? 0) }";
    let old = today(line);
    if let Some(old) = &old {
        assert!(
            old.iter().any(|d| d.starts_with("D-PARAM-READONLY")),
            "{old:?}"
        );
    }
    let p = body(line);
    assert!(
        codes(&p).contains(&"D-PARAM-READONLY".to_owned()),
        "today {old:?}; new {:?} {}",
        p.diags,
        p.expr
    );
}

/// place.rs ▸ place_upto, the `recv` arm: a field written through an
/// optional reference (`wk.hp = 1`, `wk: Walker?`) is looked up on
/// `Walker?` and refused as D-UNKNOWN-NAME "Walker?.hp is not declared".
/// Today: D-OPTIONAL-UNCHECKED; a read of the same field is a defect
/// (members.rs ▸ member_of), never a confident wrong error.
#[test]
fn rv46_write_through_an_optional_reference_is_no_unknown_name() {
    let line = "proc probe() { wk.hp = 1 }";
    let p = body(line);
    assert!(
        !codes(&p).contains(&"D-UNKNOWN-NAME".to_owned()),
        "today {:?}; new {:?}",
        today(line),
        p.diags
    );
}

/// place.rs ▸ place_upto, `Seg::OptField`: `&wk?.hp` says "cannot be
/// written through" and offers `if let hp = wk?.hp { … }`, which binds a
/// copy that writes nothing back. Today: "cannot be lent to bump8 | unwrap
/// it: if let wk { bump8(&wk.hp) }".
#[test]
fn rv46_inout_argument_through_a_chain_worded_as_today() {
    let line = "proc probe() { bump8(&wk?.hp) }";
    let p = body(line);
    as_today(&p.diags, line);
}

// ---- constructions

/// constructs.rs ▸ rule: the rule's element is checked, but not its
/// length against the array's. Today: D-TYPE-MISMATCH, "expected u8[4] in
/// var probe, found u8[3]".
#[test]
fn rv46_array_rule_length_is_checked() {
    let line = "var probe: u8[4] = [for i in 0..3: 0]";
    let p = into("u8[4]", "[for i in 0..3: 0]");
    assert_eq!(
        codes(&p),
        ["D-TYPE-MISMATCH"],
        "new {:?} {}",
        p.diags,
        p.expr
    );
    as_today(&p.diags, line);
}

/// constructs.rs ▸ list: `[]` against a `ring<T, N>` is not an array
/// literal of an array type, so untyped_list refuses it with
/// D-TYPE-MISMATCH. Today: clean; 05-kernel-draw's block declares `var
/// todo: ring<Seed, 32> = []`.
#[test]
fn rv46_an_empty_ring_initializer_is_clean() {
    let line = "var probe: ring<u8, 4> = []";
    clean_today(line);
    let p = into("ring<u8, 4>", "[]");
    assert!(p.diags.is_empty(), "{:?}", p.diags);
}

/// constructs.rs ▸ untyped_list: under `Nothing` an array of literals (or
/// a typed value beside a literal) is D-ANNOTATION-NEEDED, since a literal
/// is no `Val::Typed`. Today: clean. No corpus program writes one.
#[test]
fn rv46_an_unannotated_array_of_literals_is_typed() {
    for v in ["[1, 2]", "[LIM, 1]"] {
        let line = format!("let probe = {v}");
        clean_today(&line);
        let p = elab(&line, ProbeWant::Settled);
        assert!(p.diags.is_empty(), "{v}: {:?}", p.diags);
    }
}

// ---- casts (03:21)

/// casts.rs ▸ cast_literal: an integer literal cast to a fixed-point type
/// falls to the `_` arm, is settled to its default and converted with a
/// checked cast that always fires. 03:21: a literal operand the target
/// number type does not hold is D-LITERAL-RANGE; today says so.
#[test]
fn rv46_an_integer_literal_cast_to_fx_is_judged_against_fx() {
    let line = "var probe: fx = 200 as fx";
    let p = into("fx", "200 as fx");
    assert_eq!(codes(&p), ["D-LITERAL-RANGE"], "new {}", p.expr);
    as_today(&p.diags, line);
}

/// casts.rs ▸ cast, the `Val::Pending` arm: an `if` of literals is fitted
/// to the target for `as!` too, so 300 is refused. 03:21: `as!` takes the
/// low bits as for any value; today is clean.
#[test]
fn rv46_a_wrapping_cast_of_an_if_of_literals_wraps() {
    let line = "var probe: u8 = (if ok { 1 } else { 300 }) as! u8";
    clean_today(line);
    let p = into("u8", "(if ok { 1 } else { 300 }) as! u8");
    assert!(p.diags.is_empty(), "{:?}", p.diags);
}

/// A checked `as` of an `if` of literals: each value is judged as a
/// literal operand is, so 300 is refused as `300 as u8` is (rulings ▸
/// Sixty-third round; this probe was rv46_suspected_…_is_not_refused,
/// asserting no error, and its expectation is flipped by that ruling). The
/// same for a fixed-point target: 200 is refused as `200 as fx` is (M4).
/// Today: clean for the `if`, so the plain literal's cast is the oracle.
#[test]
fn rv46_a_checked_cast_of_an_if_of_literals_is_refused_value_by_value() {
    for (ty, arm, alone) in [("u8", "300", "300 as u8"), ("fx", "200", "200 as fx")] {
        let line = format!("var probe: {ty} = {alone}");
        let p = into(ty, &format!("(if ok {{ 1 }} else {{ {arm} }}) as {ty}"));
        assert_eq!(codes(&p), ["D-LITERAL-RANGE"], "{ty}: {}", p.expr);
        as_today(&p.diags, &line);
    }
}

// ---- built-ins (04:92)

/// builtin_calls.rs ▸ rand: only a `Type::Scalar` integer target reaches
/// the bounds, so an `Index` or `fx` place settles them to `u8` and `fit`
/// gives D-TYPE-MISMATCH. 04:92 refuses only where "no literal can stand
/// in (`bool`, an enum)"; a literal stands in for both. Today: `ix =
/// rand(0, 3)` and `f = rand(1, 2)` are clean.
#[test]
fn rv46_rand_into_an_index_or_fx_place_is_no_type_mismatch() {
    for line in [
        "proc probe() { ix = rand(0, 3) }",
        "proc probe() { f = rand(1, 2) }",
    ] {
        clean_today(line);
    }
    for (ty, v) in [("foes.Index", "rand(0, 3)"), ("fx", "rand(1, 2)")] {
        let p = into(ty, v);
        assert!(
            !codes(&p).contains(&"D-TYPE-MISMATCH".to_owned()),
            "{ty} = {v}: {:?}",
            p.diags
        );
    }
}

/// builtin_calls.rs ▸ min_max: the literal beside `b` is "an operand of
/// min"; today says "an argument of min" (Revision 7 claims `min`/`max`
/// as a call is worded as today).
#[test]
fn rv46_min_literal_range_worded_as_today() {
    let line = "var probe: u8 = min(b, 300)";
    let p = into("u8", "min(b, 300)");
    as_today(&p.diags, line);
}

/// calls.rs ▸ ring_call: "in argument of q.push"; today "in q.push".
#[test]
fn rv46_push_literal_range_worded_as_today() {
    let line = "proc probe() { q.push(300) }";
    let p = body(line);
    as_today(&p.diags, line);
}

/// place.rs ▸ binding_written: a ring method statement through a
/// read-only parameter says "it writes r.push" (the place's text includes
/// the method); today "it writes r".
#[test]
fn rv46_ring_method_param_readonly_worded_as_today() {
    let line = "proc probe(r: ring<u8, 4>) { r.push(1) }";
    let p = body(line);
    as_today(&p.diags, line);
}

// ---- members

/// members.rs ▸ single_member: D-NOT-SINGLE-KIND spans `Runner.speed`;
/// today spans `Runner`.
#[test]
fn rv46_not_single_kind_spans_the_kind_as_today() {
    let line = "var probe: u8 = Runner.speed";
    let p = into("u8", "Runner.speed");
    as_today(&p.diags, line);
}

// ---- an `if` of literals folded value by value (operands_pending.rs)

/// Each value of the `if` folds on its own and reports on its own, so one
/// fault is reported once per value (twice here, 256 times for a 256-value
/// `if`). Part 12 ▸ Unknown is poison: one fault gives one error.
/// `ldh_check::check` dedups identical diagnostics; the elaborator's sink
/// does not.
#[test]
fn rv46_a_fault_beside_an_if_of_literals_is_reported_once() {
    for v in [
        "(if ok { 1 } else { 2 }) / 0",
        "(if ok { 1 } else { 2 }) << 9",
    ] {
        let p = into("u8", v);
        assert_eq!(p.diags.len(), 1, "{v}: {:?}", p.diags);
    }
}

/// An `if` of `n` literal values `base`, `base + 1`, …, nested in its
/// `else`s.
fn distinct(n: usize, base: usize) -> String {
    let mut s = (base + n - 1).to_string();
    for v in (base..base + n - 1).rev() {
        s = format!("if ok {{ {v} }} else {{ {s} }}");
    }
    s
}

/// operands_pending.rs ▸ fold_pending: past MAX_PAIRS (256) each side
/// settled to its own default and the two met as typed values. With 16 by
/// 16 values `(… 200 …) + (… 100 …)` folds to 300 in a `u16`; with 16 by 17
/// the same values were a `u8 + u8` that overflows in the interpreter, and
/// one arm of 300 made it D-MIXED-TYPES. Neither part 12 nor 04:84 (value
/// by value) nor any ruling has a limit. Past the limit the fold is now a
/// value set (operands_set.rs): the same values, computed in a type holding
/// every operand and result. This probe asserted `300u16` in the 16-by-17
/// tree too, which is the tree's form, not the meaning: the value set keeps
/// each side's conditions and computes `(… 200u16 …) + (… 100u16 …)`.
#[test]
fn rv46_past_256_pairs_an_if_of_literals_still_folds_value_by_value() {
    let l = chain(16, "200");
    let p = into("u16", &format!("({l}) + ({})", chain(16, "100")));
    assert!(
        p.diags.is_empty() && p.expr.contains("300u16"),
        "16x16 folds"
    );
    let sum = format!("({l}) + ({})", chain(17, "100"));
    let p = into("u16", &sum);
    let tail = &p.expr[p.expr.len().saturating_sub(120)..];
    assert!(
        p.diags.is_empty() && p.defects.is_empty(),
        "{:?} {:?}",
        p.diags,
        p.defects
    );
    assert!(
        p.expr.ends_with(": u16") && p.expr.contains("200u16") && !p.expr.contains("u8"),
        "16x17 in u16: {tail}"
    );
    // 300 does not fit a `u8`, as at 16 by 16; 300 - 250 does.
    assert_eq!(codes(&into("u8", &sum)), ["D-LITERAL-RANGE"]);
    let p = into("u8", &format!("({sum}) - 250"));
    assert!(
        p.diags.is_empty() && p.defects.is_empty(),
        "{:?} {:?}",
        p.diags,
        p.defects
    );
    let r = format!("if ok {{ 300 }} else {{ {} }}", chain(16, "1"));
    let p = into("u16", &format!("({}) + ({r})", chain(16, "1")));
    assert!(p.diags.is_empty(), "{:?}", codes(&p));
    // -(…) is negative, which no `u16` holds and an `i16` does.
    assert_eq!(
        codes(&into("u16", &format!("-({sum})"))),
        ["D-LITERAL-RANGE"]
    );
    assert!(into("i16", &format!("-({sum})")).diags.is_empty());
}

/// Four `if`s of 16 distinct values each (65,536 pairs as a tree) fold by
/// their distinct values: at most 460 here fits no `u8`, and a `u16` holds
/// it. One divisor of 0 past the limit is one error.
#[test]
fn rv46_value_sets_bound_the_cost_and_report_one_fault() {
    let four: Vec<String> = (0..4).map(|_| format!("({})", distinct(16, 100))).collect();
    let sum = four.join(" + ");
    let p = into("u16", &sum);
    assert!(
        p.diags.is_empty() && p.defects.is_empty(),
        "{:?} {:?}",
        p.diags,
        p.defects
    );
    assert_eq!(codes(&into("u8", &sum)), ["D-LITERAL-RANGE"]);
    let p = into(
        "u8",
        &format!("({}) / ({})", chain(16, "200"), distinct(17, 0)),
    );
    assert_eq!(codes(&p), ["D-DIVIDE-BY-ZERO"]);
}

/// An `if` of literals as an array's index is fitted to the array's
/// `Index` (D-LITERAL-RANGE "9 does not fit foes.Index (max 3) in an index
/// of foes"), while a literal index says "9 does not fit an index of foes
/// (max 3) in foes[9]": one condition, two wordings. Today: clean for the
/// `if`, so no oracle; the refusal itself follows Fifty-ninth round 4.
#[test]
fn rv46_an_if_of_literals_index_worded_as_a_literal_index() {
    let p = into("u8", "foes[if ok { 1 } else { 9 }]");
    assert_eq!(p.diags.len(), 1, "{:?}", p.diags);
    assert!(
        p.diags[0].contains("an index of foes (max 3) in foes["),
        "{:?}",
        p.diags
    );
}

// ---- read, not probed, by the review: each a checker defect the tests
// see, never a silent acceptance (part 12 ▸ Revision 6's list)

#[test]
fn rv46_unruled_forms_are_defects() {
    for (line, what) in [
        (
            "proc probe() { Walker = one }",
            "the single kind Walker itself",
        ),
        (
            "proc probe() { take(id8(&b)) }",
            "& against parameter n of id8",
        ),
        // `bump8(b)`, a value against an inout parameter, was a defect
        // here; it is D-INOUT-UNMARKED now (core_elab_inout.rs).
        // `take(bag.rand(0, 3))` was one too, "a method call"; the
        // elaborator types a stream's `rand` since leaf hNndjM, and today's
        // checker refuses it there as a proc call inside an expression
        // (core_elab_accepted.rs).
    ] {
        let p = body(line);
        assert!(p.diags.is_empty(), "{line}: {:?}", p.diags);
        assert!(
            p.defects.iter().any(|d| d.contains(what)),
            "{line}: {:?}",
            p.defects
        );
    }
}

// ---- checked and found sound

#[test]
fn rv46_ok_places_match_today() {
    for line in [
        "proc probe(f: Foe) { bump8(&f.hp) }",
        "proc probe() { bump8(&ix) }",
        "proc probe() { bump8(&row.hp) }",
        "proc probe() { bump8(&b3.r.hp) }",
        "proc probe() { bump8(&LIM) }",
        "proc probe(h: Hp) { bump8(&h.hp) }",
        "proc probe() { b3.r.hp = 1 }",
        "proc probe() { big[300] = 1 }",
        "proc probe() { bump8(&foes[9]) }",
        "fn probe() { let r: Foe = Foe(hp: 1, atk: 2)\n r.hp = 1 }",
        "fn probe() { let a: u8[2] = [1, 2]\n a[0] = 1 }",
    ] {
        let p = body(line);
        as_today(&p.diags, line);
        assert!(p.defects.is_empty(), "{line}: {:?}", p.defects);
    }
    assert_eq!(body("proc probe(w: Walker) { w.hp = 1 }").expr, "?0.hp: u8");
    assert_eq!(body("proc probe() { foes[ix] = 1 }").expr, "foes[ix]: u8");
}

#[test]
fn rv46_ok_values_match_today() {
    for (ty, v) in [
        ("u8", "300 as u8"),
        ("u8", "-1 as u8"),
        ("u8", "abs(-300)"),
        ("i8", "abs(-128)"),
        ("u8", "id8(300)"),
        ("text", "\"{wk?.hp}\""),
        ("u8", "wk?.hp ?? 300"),
        ("u8", "wk?.hp ?? w"),
        ("vel2", "(200, 1)"),
        ("u8[2]", "[1, 300]"),
        ("u8", "max(w, 1)"),
        ("u8", "min(-1, 3)"),
        ("u8", "b.x"),
        ("u8", "bx.xs[3]"),
        ("u8", "bx.xs[-1]"),
        ("bool", "act is Mood.calm"),
        ("Act", "Act.Hit(1, 2)"),
        ("i16", "floor(f)"),
        ("u8", "abs(s)"),
    ] {
        let line = format!("var probe: {ty} = {v}");
        let p = into(ty, v);
        as_today(&p.diags, &line);
        assert!(p.defects.is_empty(), "{line}: {:?}", p.defects);
    }
    for (ty, v, expr) in [
        ("i8", "-1 as i8", "-1i8: i8"),
        ("u8", "min(1, 300)", "1u8: u8"),
        ("u16", "big.len", "300u16: u16"),
        ("u8", "foe_kinds.len", "2u8: u8"),
        ("u8", "q.top() ?? 0", "(ring.top(&q) ?? 0u8): u8"),
    ] {
        assert_eq!(into(ty, v).expr, expr, "{ty} = {v}");
    }
}

/// Nested 250 deep (the parser refuses past 256 with D-NESTING-TOO-DEEP,
/// so 600 never reaches the elaborator), each form stays on the stack.
#[test]
fn rv46_ok_nested_calls_and_built_ins_within_the_stack() {
    let nest = |open: &str, inner: &str, close: &str, n: usize| {
        format!("{}{inner}{}", open.repeat(n), close.repeat(n))
    };
    for v in [
        nest("id8(", "b", ")", 250),
        nest("min(b, ", "b", ")", 250),
        nest("max(", "b", ", 1)", 250),
        nest("foes[", "1", "]", 250),
        nest("(wk?.hp ?? ", "1", ")", 120),
    ] {
        let p = into("u8", &v);
        assert!(p.diags.is_empty() && p.defects.is_empty(), "{:?}", p.diags);
    }
}
