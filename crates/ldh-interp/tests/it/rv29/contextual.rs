//! Probes of `Val::Contextual` (contextual.rs): a literal shifted by a
//! typed count, kept as the operations written until its context's type
//! arrives (04 ▸ 6, Shifts, Revision 78).

use super::{outcome, records, var};

/// `lets` untyped locals, each the one before plus `terms` literal ones,
/// the first `1 << c`; the last stored in a `u16`.
fn let_chain(lets: usize, terms: usize) -> String {
    let mut body = String::from("  let a0 = 1 << c\n");
    for i in 1..=lets {
        body.push_str(&format!(
            "  let a{i} = a{}{}\n",
            i - 1,
            " + 1".repeat(terms)
        ));
    }
    format!(
        "var c: u8 = 8\nvar y: u16 = 0\nscene S {{\n{body}  y = a{lets}\n  loop {{ yield }}\n}}\nstart S\n"
    )
}

/// rv29 F1: an untyped `let` keeps the contextual value itself (stmts.rs ▸
/// local_value returns it as it is), so each read of the local types it
/// anew: `k` is 0 read into a `u8` and 16 into a `u16`. An assignment to an
/// untyped local settles it to the exact value (value.rs ▸ store_like, leaf
/// r1IqLV), so the same value assigned instead of declared reads 16 in
/// both. One local has one value: the declaration must agree with the
/// assignment.
#[test]
#[ignore = "rv29 F1: an untyped `let` keeps a Contextual, typed anew at each read"]
fn an_untyped_let_of_a_shifted_literal_reads_as_its_assignment_does() {
    let src = "var c: u8 = 8
var y: u8 = 0
var w: u16 = 0
var y2: u8 = 0
var w2: u16 = 0
scene S {
  let k = (1 << c) >> 4
  y = k
  w = k
  var j = 0
  j = (1 << c) >> 4
  y2 = j
  w2 = j
  loop { yield }
}
start S
";
    let r = records(src, 1, &[]);
    let got = [var(&r, "y"), var(&r, "w"), var(&r, "y2"), var(&r, "w2")];
    assert_eq!(got, [[16], [16], [16], [16]]);
}

/// rv29 F2: the same `let`, chained, grows the tree with no bound: 30
/// locals of 1,000 terms each build a contextual value 30,001 operations
/// deep, which `at_type`, `clone` and `drop` walk recursively, unguarded
/// by depth.rs. ABORTS the test binary with a stack overflow today.
#[test]
#[ignore = "rv29 F2: ABORTS (stack overflow): a let chain builds an unbounded Contextual tree"]
fn a_chain_of_untyped_lets_on_a_shifted_literal_runs() {
    let r = records(&let_chain(30, 1000), 1, &[]);
    assert_eq!(var(&r, "y"), [256 + 30_000]);
}

/// Each operation on a contextual value clones its whole tree
/// (Contextual::of), so a chain is quadratic: 6 locals of 1,000 terms take
/// 18 M node clones. Bounded by a second here, generously.
#[test]
#[ignore = "pre-release: times a quadratic Contextual chain"]
fn prerelease_a_let_chain_on_a_shifted_literal_is_not_quadratic() {
    // A thread with room for F2's recursion, so only the time is measured.
    let took = std::thread::Builder::new()
        .stack_size(256 << 20)
        .spawn(|| {
            let start = std::time::Instant::now();
            let r = records(&let_chain(6, 1000), 1, &[]);
            assert_eq!(var(&r, "y"), [256 + 6_000]);
            start.elapsed()
        })
        .expect("a thread")
        .join()
        .expect("the run");
    assert!(took.as_secs_f64() < 1.0, "{took:?}");
}

/// rv29 F2, in one expression: a left-nested chain of 1,000 terms (the
/// checker allows 1,024) on one shifted literal builds a contextual tree
/// 1,000 deep, and its recursive walk (contextual.rs ▸ at_type, exact, the
/// derived `clone` and `drop`; no depth.rs charge) overflows the 2 MiB test
/// thread: ABORTS the test binary today (700 terms ran, 2026-11-11). Before
/// leaf TYlzXN each step folded to one `IntLit`, and eval.rs ▸ left_chain
/// runs such a chain in a loop for this very reason (review rv25 F1).
#[test]
#[ignore = "rv29 F2: ABORTS (stack overflow): a 1,000-term chain on a shifted literal"]
fn the_checkers_longest_chain_on_a_shifted_literal_runs() {
    let src = format!(
        "var c: u8 = 8\nvar y: u16 = 0\nscene S {{\n  y = (1 << c){}\n  loop {{ yield }}\n}}\nstart S\n",
        " + 1".repeat(1000)
    );
    let r = records(&src, 1, &[]);
    assert_eq!(var(&r, "y"), [256 + 1000]);
}

/// rv29 F2 where the stack is already deep: 63 nested `emit`s, one short
/// of the run-time bound, then a 700-term chain on a shifted literal. The
/// depth guard leaves room for the frames it charges, not for this walk.
#[test]
#[ignore = "rv29 F2: ABORTS (stack overflow): a 700-term chain under 63 emits"]
fn a_700_term_chain_on_a_shifted_literal_under_63_emits_runs() {
    let mut handlers = String::new();
    for i in 0..63 {
        handlers.push_str(&format!("  on e{i} {{\n    emit e{}\n  }}\n", i + 1));
    }
    let chain = " + 1".repeat(700);
    let src = format!(
        "var c: u8 = 8\nvar y: u16 = 0\nscene S {{\n  on press a {{\n    emit e0\n  }}\n{handlers}  on e63 {{\n    y = (1 << c){chain}\n  }}\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let r = records(&src, 2, &[(1, &[ldh_ir::Button::A])]);
    assert_eq!(var(&r, "y"), [0, 956]);
}

/// Sound: 300 terms run, and give the chain's value in the place's type.
#[test]
fn a_chain_of_300_terms_on_a_shifted_literal_runs() {
    let src = format!(
        "var c: u8 = 8\nvar y: u8 = 0\nscene S {{\n  y = (1 << c){}\n  loop {{ yield }}\n}}\nstart S\n",
        " + 1".repeat(300)
    );
    let r = records(&src, 1, &[]);
    assert_eq!(var(&r, "y"), [300 - 256]);
}

#[test]
#[ignore = "rv29 F3: an emit's payload is not stored as its binder's type; a Contextual escapes"]
fn an_events_binder_holds_its_payload_in_the_binders_type() {
    let src = "var c: u8 = 8
var y: u8 = 0
var e: u8 = 9
var ew: u16 = 9
scene S {
  on ping(n) {
    e = n
    ew = n
  }
  emit ping(y)
  emit ping((1 << c) >> 4)
  loop { yield }
}
start S
";
    let r = records(src, 1, &[]);
    assert_eq!((var(&r, "e"), var(&r, "ew")), (vec![0], vec![0]));
}

/// The same with a plain literal, which F3's cause predates: the binder is
/// a `u8`, so `n + 251` is a `u8` sum, which wraps to 0 (04 ▸ 6: a literal
/// takes the other operand's type, and `+` has no widening row), not the
/// exact 256.
#[test]
#[ignore = "rv29 F3: an emit's literal payload stays a literal, not the binder's type"]
fn an_events_literal_payload_takes_the_binders_type() {
    let src = "var y: u8 = 0
var d: u16 = 9
scene S {
  on ping(n) {
    d = n + 251
  }
  emit ping(y)
  emit ping(5)
  loop { yield }
}
start S
";
    let r = records(src, 1, &[]);
    assert_eq!(var(&r, "d"), [0]);
}

/// rv29 F4: a built-in's arguments are settled to their exact values
/// (builtins.rs ▸ builtin_apply) before `max` finds their common type, so
/// beside a `u8` `y` the shifted literal is 256 >> 4 = 16, where 04 ▸ 6
/// (Shifts, Revision 78: "beside a typed operand … it takes that operand's
/// type"; `max` is "in their common type") gives 0 >> 4 = 0.
#[test]
#[ignore = "rv29 F4: a built-in settles a shifted literal before it meets the other argument's type"]
fn max_of_a_shifted_literal_and_a_typed_value_is_in_the_typed_values_type() {
    let src = "var c: u8 = 8
var y: u8 = 0
var m: u8 = 9
var n: u8 = 9
scene S {
  m = max((1 << c) >> 4, y)
  n = min(y + 1, (1 << c) >> 4)
  loop { yield }
}
start S
";
    let r = records(src, 1, &[]);
    assert_eq!((var(&r, "m"), var(&r, "n")), (vec![0], vec![0]));
}

/// rv29 F4, a range: `for` settles each bound to its exact value
/// (lifecycle.rs, `.settled`) before the other bound's type meets it, so
/// `y..((1 << c) >> 4)` with a `u8` `y` of 0 runs 16 times, where in
/// `y`'s type, as Revision 78 has a shifted literal beside a typed operand,
/// the bound is 0 and the loop runs none.
#[test]
#[ignore = "rv29 F4: a range bound settles a shifted literal before it meets the other bound's type"]
fn a_range_bound_of_a_shifted_literal_takes_the_other_bounds_type() {
    let src = "var c: u8 = 8
var y: u8 = 0
var n: u8 = 0
scene S {
  for i in y..((1 << c) >> 4) {
    n += 1
  }
  loop { yield }
}
start S
";
    let r = records(src, 1, &[]);
    assert_eq!(var(&r, "n"), [0]);
}

/// Sound: the places 04 names give a shifted literal their type: a store,
/// a `fn` argument, a `v2`'s components, an `if` expression's arms, a
/// wrapping `as!`; and the places that have none
/// use its exact value: an index, a `wait` count, a `repeat` count.
#[test]
fn a_shifted_literal_takes_each_places_type_or_its_exact_value() {
    let src = "var c: u8 = 8
var ok: bool = true
var p: v2 = (0, 0)
var t: u8[20]
var x: u8 = 9
var f: u8 = 9
var i: u8 = 9
var u: u16 = 9
var k: u8 = 9
var r: u8 = 0
fn id(v: u8) -> u8 {
  return v
}
scene S {
  t[16] = 7
  f = id((1 << c) >> 4)
  p = ((1 << c) >> 4, 1)
  i = if ok { (1 << c) >> 4 } else { 1 }
  u = ((1 << c) >> 4) as! u16
  k = ((1 << c) >> 4) as! u8
  x = t[(1 << c) >> 4]
  repeat (1 << c) >> 4 {
    r += 1
  }
  loop { yield }
}
start S
";
    let rs = records(src, 1, &[]);
    let v = |n: &str| var(&rs, n)[0];
    assert_eq!(
        (v("f"), v("i"), v("u"), v("k"), v("x"), v("r")),
        (0, 0, 16, 0, 7, 16)
    );
}

/// Sound (and 04's own row): a comparison of a shifted literal with a plain
/// integer literal compares exact values, since no type comes; with a typed
/// operand it takes that operand's type.
#[test]
fn a_shifted_literal_compares_exactly_with_a_literal_and_typed_with_a_value() {
    let src = "var c: u8 = 8
var y: u8 = 0
var e: bool = false
var g: bool = false
var h: bool = true
scene S {
  e = ((1 << c) >> 4) == 16
  g = (1 << c) == y
  h = ((1 << c) >> 4) == y + 16
  loop { yield }
}
start S
";
    let r = records(src, 1, &[]);
    assert_eq!(
        (var(&r, "e"), var(&r, "g"), var(&r, "h")),
        (vec![1], vec![1], vec![0])
    );
}

/// rv29 F5 (low): against a fixed-point literal a shifted literal is typed
/// `fx` (arith.rs ▸ typed_pair), where 1 << 8 is 256.0, past `fx`'s range,
/// and wraps to 0, so `(1 << c) < 0.5` is true; against the integer
/// literal 1 it is compared exactly and is false. contextual.rs ▸ exact
/// says a comparison with a literal uses the exact value: 256 < 0.5 is
/// false. (A plain `256 < 0.5` behaves the same; the checker's literal
/// range check covers it there, and cannot here.)
#[test]
#[ignore = "rv29 F5: a shifted literal beside a fixed-point literal wraps in fx"]
fn a_shifted_literal_compares_exactly_with_a_fixed_point_literal() {
    let src = "var c: u8 = 8
var lt: bool = true
var li: bool = true
scene S {
  lt = (1 << c) < 0.5
  li = (1 << c) < 1
  loop { yield }
}
start S
";
    let r = records(src, 1, &[]);
    assert_eq!((var(&r, "lt"), var(&r, "li")), (vec![0], vec![0]));
}

/// What Revision 78 changed for a literal shifted right by a typed count,
/// pinned as built: into a `u8` at `c` = 1, `300 >> c` is 300 as a `u8`
/// (44) shifted, 22, where it was the exact 150, which fits; into an `i8`,
/// `200 >> c` is -56 >> 1 = -28, where it was 100. The literal is out of
/// its context's range, which for a plain literal is D-LITERAL-RANGE; the
/// checker types the shift Unknown and says nothing (see the report).
#[test]
fn a_literal_shifted_right_past_its_contexts_range_wraps_first() {
    let src = "var c: u8 = 1
var q: u8 = 0
var j: i8 = 0
scene S {
  q = 300 >> c
  j = 200 >> c
  loop { yield }
}
start S
";
    let r = records(src, 1, &[]);
    assert_eq!((var(&r, "q"), var(&r, "j")), (vec![22], vec![-28]));
}

/// Sound, and the brief had it backward: `as` is the checked cast and
/// `as!` the wrapping one (ldh-syntax ast/expr.rs ▸ CastKind; 04 ▸ 6,
/// "checked in the interpreter unless `as!`"). `(1 << c) as u8` checks the
/// exact 256 and stops with a narrowing debug check; `(1 << c) as! u8`
/// gives it the target's type, 0.
#[test]
fn checked_and_wrapping_casts_of_a_shifted_literal() {
    let wraps = "var c: u8 = 8
var b: u8 = 9
scene S {
  b = (1 << c) as! u8
  loop { yield }
}
start S
";
    assert_eq!(var(&records(wraps, 1, &[]), "b"), [0]);
    let checked = "var c: u8 = 8
var a: u8 = 9
scene S {
  a = (1 << c) as u8
  loop { yield }
}
start S
";
    let out = outcome(checked, 1, &[]);
    assert!(
        matches!(out, Err(ldh_interp::RunError::Debug { .. })),
        "{out:?}"
    );
}

/// rv29 F6: where the check passes, `as` and `as!` must agree, since
/// `as!` is `as` without the check (04 ▸ 6, the cast rows). On
/// `(1 << c) >> 4` at `c` = 8, `as u8` settles the exact 16 and checks it
/// (eval.rs ▸ cast: `v.settled`), while `as! u8` computes it in `u8`, 0.
#[test]
#[ignore = "rv29 F6: `as` and `as!` of one shifted literal differ though the check passes"]
fn as_and_as_bang_agree_on_a_shifted_literal_that_passes_the_check() {
    let src = "var c: u8 = 8
var a: u8 = 9
var b: u8 = 9
scene S {
  a = ((1 << c) >> 4) as u8
  b = ((1 << c) >> 4) as! u8
  loop { yield }
}
start S
";
    let r = records(src, 1, &[]);
    assert_eq!(var(&r, "a"), var(&r, "b"));
}
