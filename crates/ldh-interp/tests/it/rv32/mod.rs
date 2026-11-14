//! Review rv32's probes of commits 0d8a19e and 67ef2e5 in ldh-interp:
//! typed constants against const_values.rs's fold, literals alone
//! saturating (arith.rs ▸ saturate, eval.rs ▸ literal_saturate), a
//! fixed-point literal-only local's shift, and an untyped event binder. A
//! probe marked `#[ignore = "rv32 F<n>: …"]` asserts the correct behavior
//! and fails today; the rest pin what was checked and found sound.

use ldh_interp::{DebugCheck, OverflowOp, RunError};
use ldh_ir::TraceRecord;
use ldh_tables::Scalar;

use crate::support::{input, run};

const HEAD: &str = "game T { target: dmg, edition: 1 }\n";

/// The checker's errors for `body`, and the run's outcome when there are
/// none.
fn probe(body: &str) -> (Vec<String>, Option<Result<Vec<TraceRecord>, RunError>>) {
    let src = format!("{HEAD}{body}");
    let parse = ldh_syntax::check("t.ldh", &src);
    assert!(parse.errors().is_empty(), "{body}\n{:?}", parse.errors());
    let files = vec![parse];
    let checked = crate::support::check(&files);
    let errors: Vec<String> = checked
        .diagnostics
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| format!("{} {}", d.code.name(), d.message))
        .collect();
    if !errors.is_empty() {
        return (errors, None);
    }
    // Accepted by today's checker and refused by the elaborator: no typed
    // AST, so refused for the run (crate::support::no_typed_ast).
    if checked.runnable().is_none() {
        return (crate::support::no_typed_ast(&files), None);
    }
    (errors, Some(run(&files, &input(1, &[]))))
}

fn records(body: &str) -> Vec<TraceRecord> {
    let (errors, out) = probe(body);
    assert!(errors.is_empty(), "{errors:?}");
    out.expect("a run").unwrap_or_else(|e| panic!("{e:?}"))
}

fn var(records: &[TraceRecord], name: &str) -> i64 {
    records.last().expect("a record").vars[name]
}

/// What THE GOAL forbids: an accepted program that stops.
#[track_caller]
fn refused_or_runs(body: &str) {
    if let (_, Some(Err(e))) = probe(body) {
        panic!("accepted, then stopped: {e:?}");
    }
}

// ---- an untyped event binder ---------------------------------------------------------

/// A binder only a literal `emit` types, beside literals and by a constant
/// count: refused or run. Since the typed AST it is a `u8` (part 12 ▸ Event
/// payloads; rulings ▸ Fifty-fourth round 7), so `v * 2` of 200 is the
/// overflow debug check, a stop the language gives and no interpreter gap;
/// it ran as the exact literal 400 while the binder was untyped (leaf
/// 52Pfen).
#[test]
fn an_untyped_binder_in_arithmetic_runs_or_is_refused() {
    for e in ["v << 2", "v + 300", "v * 2", "v +| 10", "-v", "~v"] {
        let body = format!(
            "var y: u8 = 9\nscene S {{\n  on ping(v) {{\n    y = {e}\n  }}\n  emit ping(200)\n  loop {{ yield }}\n}}\nstart S\n"
        );
        match probe(&body) {
            (_, None | Some(Ok(_))) => {}
            (
                _,
                Some(Err(RunError::Debug {
                    check: DebugCheck::Overflow { .. },
                    ..
                })),
            ) if e == "v * 2" => {}
            (_, Some(Err(err))) => panic!("{e}: accepted, then stopped: {err:?}"),
        }
    }
}

// ---- an `if` of literal values -------------------------------------------------------------

/// An `if` of literal values is a literal to the shift rule (review rv30
/// F1's fix) but Unknown elsewhere: by a constant count, or alone, past the
/// place's type, it must be refused or run. (All three check clean and
/// stored the low byte: 800 as 32, 300 as 44; since leaf `6AdeSK` the
/// second, straight into its place, is D-LITERAL-RANGE.)
#[test]
fn an_if_of_literal_values_past_its_place_runs_or_is_refused() {
    for e in [
        "(if ok { 200 } else { 2 }) << 2",
        "if ok { 300 } else { 2 }",
        "(if ok { 200 } else { 2 }) + 100",
    ] {
        refused_or_runs(&format!(
            "var ok: bool = true\nvar y: u8 = 9\nscene S {{\n  y = {e}\n  loop {{ yield }}\n}}\nstart S\n"
        ));
    }
}

// ---- literals alone saturating -----------------------------------------------------------

/// Literals past 32 bits, or of both signs past `i32`: no type holds both
/// (rulings ▸ Fifty-first round 9 names none), so they must be refused or
/// run. ldh-check's ty.rs ▸ arith gave Unknown (int_holding is None) and
/// reported nothing while arith.rs ▸ saturate stopped with LiteralOverflow
/// (rv32 F3); it is D-LITERAL-RANGE since leaf `6AdeSK`.
#[test]
fn saturating_literals_past_32_bits_run_or_are_refused() {
    let mut stopped = Vec::new();
    for e in [
        "5000000000 +| 1",
        "-1 +| 3000000000",
        "4294967295 +| 1",
        "-2147483648 -| 1",
        "5000000000 - 1",
    ] {
        let (errors, out) = probe(&format!(
            "var y: u32 = 9\nvar z: i32 = 9\nscene S {{\n  y = 1\n  z = 1\n  let t = {e}\n  loop {{ yield }}\n}}\nstart S\n"
        ));
        assert!(errors.len() <= 1, "{e}: {errors:?}");
        if let Some(Err(err)) = out {
            stopped.push(format!("{e}: {err:?}"));
        }
    }
    assert_eq!(stopped, Vec::<String>::new());
}

/// Literals alone saturating, nested and in arithmetic, agree with the
/// checker's types (u8 255, then u8 arithmetic; written `+%` since leaf
/// `hQIjWV`, where a plain `u8` `+` past 255 is the overflow debug check).
#[test]
fn nested_literal_saturation_runs_in_the_checkers_type() {
    let r = records(
        "var a: u8 = 9\nvar b: u8 = 9\nvar c: i16 = 9\nscene S {\n  a = (250 +| 10) +| 10\n  b = (250 +| 10) +% 10\n  c = -200 +| 100\n  loop { yield }\n}\nstart S\n",
    );
    assert_eq!((var(&r, "a"), var(&r, "b"), var(&r, "c")), (255, 9, -100));
}

// ---- a write of another kind to a literal-only local (rv29 F9) --------------------------

/// A literal-only local keeps its literals' type after a write of another
/// kind (literal_locals.rs ▸ promote_by_assignment): whatever the checker
/// accepts must run. (`var c = 0` then `c = 1.5` checks clean and stops:
/// question 213, leaf `6BdOqA`, rv29_probes ▸
/// a_fixed_point_write_to_a_literal_only_integer_local_is_a_mismatch.)
#[test]
fn a_write_of_another_kind_to_a_literal_only_local_runs_or_is_refused() {
    for (decl, write) in [
        ("var c = 0", "c = f"),
        ("var c = 1.5", "c = n"),
        ("var c = 1.5", "c = 2"),
    ] {
        refused_or_runs(&format!(
            "var f: fx = 1.5\nvar n: u8 = 3\nvar g: u8 = 0\nvar h: fx = 0\nscene S {{\n  {decl}\n  {write}\n  g = c as! u8\n  h = c as fx\n  loop {{ yield }}\n}}\nstart S\n"
        ));
    }
}

// ---- typed constants -------------------------------------------------------------------

/// A `let` typed `u8` is a `u8` (03; the checker types `Z + 10` as a `u8`
/// and, since 67ef2e5, folds `H` to 2, const_values.rs): `Z + 10` wraps to
/// 4, as it does on a `u8` var, and `(Z + 10) / 2` is 2. The interpreter
/// kept a constant as the literal its definition evaluates to, so `Z` was
/// the literal 250 and both were exact, 260 and 130 (rv32 F2); since leaf
/// `6AdeSK` consts.rs stores it in its written type. Since leaf `cl5jx3`
/// a typed `let` whose folded value overflows is refused, D-LITERAL-RANGE at
/// its initializer (question 401, provisional), so `H` and `C` no longer
/// run; `w = Z + 10`, read at run time, wrapped to 4 until leaf `hQIjWV`
/// made a `u8` overflow the interpreter's debug check (question 384 (1)):
/// now it stops there, naming `250 + 10` in `u8` and the ROM's 4.
#[test]
fn a_typed_constant_computes_in_its_type() {
    let (errors, _) = probe(
        "let Z: u8 = 250\nlet H: u8 = (Z + 10) / 2\nlet A: u8 = 156\nlet C: u16 = A + 100\nscene S0 {\n  loop { yield }\n}\nstart S0\n",
    );
    assert_eq!(
        errors,
        [
            "D-LITERAL-RANGE (Z + 10) / 2 does not fit u8 (max 255) in let H",
            "D-LITERAL-RANGE A + 100 does not fit u8 (max 255) in let C"
        ]
    );
    let (errors, out) = probe(
        "let Z: u8 = 250\nvar w: u16 = 9\nscene S0 {\n  w = Z + 10\n  loop { yield }\n}\nstart S0\n",
    );
    assert_eq!(errors, Vec::<String>::new());
    let check = DebugCheck::Overflow {
        op: OverflowOp::Add,
        ty: Scalar::U8,
        a: 250,
        b: 10,
        wrapped: 4,
    };
    assert_eq!(out, Some(Err(RunError::Debug { tick: 0, check })));
}

/// The same seam the other way: `S2` is declared `u16`, so `S2 + 10` is a
/// `u16` sum, 265 (the checker types it `u16`); the interpreter kept the
/// `u8` 255 its definition `250 +| 10` evaluates to and wrapped the sum in
/// `u8`, 9 (rv32 F2). An untyped `let` of the same is a `u8` in both, and
/// its sum wraps to 9, written `+%` since leaf `hQIjWV` (a plain `+` past
/// 255 is the overflow debug check).
#[test]
fn a_constant_declared_wider_than_its_value_computes_in_its_declared_type() {
    let r = records(
        "let S1 = 250 +| 10\nlet S2: u16 = 250 +| 10\nvar a: u16 = 0\nvar b: u16 = 0\nscene S0 {\n  a = S1 +% 10\n  b = S2 + 10\n  loop { yield }\n}\nstart S0\n",
    );
    assert_eq!((var(&r, "a"), var(&r, "b")), (9, 265));
}

/// Sound: `~` on a literal agrees with ldh-check's fold (rv32 F1 was the
/// fold's), a signed constant's `>>` keeps its sign, and the same arithmetic
/// on `u8` vars wraps in `u8`, as const_values.rs folds a typed constant
/// (written `+%` since leaf `hQIjWV`, where a plain `+` past 255 is the
/// overflow debug check).
#[test]
fn complements_and_u8_var_arithmetic_run_as_the_checker_types_them() {
    let r = records(
        "let M: i8 = ~0\nlet N: u8 = ~(-4)\nlet Q: i8 = -128\nvar m: i8 = 9\nvar n: u8 = 9\nvar q: i8 = 0\nscene S0 {\n  m = M\n  n = N\n  q = Q >> 7\n  loop { yield }\n}\nstart S0\n",
    );
    assert_eq!((var(&r, "m"), var(&r, "n"), var(&r, "q")), (-1, 3, -1));
    let r = records(
        "var a: u8 = 156\nvar z: u8 = 250\nvar c: u16 = 9\nvar h: u8 = 9\nvar w: u16 = 9\nscene S0 {\n  c = a +% 100\n  h = (z +% 10) / 2\n  w = z +% 10\n  loop { yield }\n}\nstart S0\n",
    );
    assert_eq!((var(&r, "c"), var(&r, "h"), var(&r, "w")), (0, 2, 4));
}

/// `~` on a literal flips within its place's type (rulings ▸ Fifty-second
/// round 8): `~0` is 255 in a `u8` constant, local and global, 65,535 in a
/// `u16`, and 255 through a cast to `u8`, as the checker folds it.
#[test]
fn a_complemented_literal_flips_within_its_places_type() {
    let r = records(
        "let M: u8 = ~0\nvar a: u8 = 9\nvar b: u8 = 9\nvar c: u16 = 9\nvar d: u8 = 9\nvar e: u16 = 9\nscene S0 {\n  a = M\n  let l: u8 = ~0\n  b = l\n  c = ~0\n  d = ~0 as u8\n  e = (M as u16) + 1\n  loop { yield }\n}\nstart S0\n",
    );
    let got: Vec<i64> = ["a", "b", "c", "d", "e"]
        .iter()
        .map(|n| var(&r, n))
        .collect();
    assert_eq!(got, [255, 255, 65535, 255, 256]);
}

/// Saturating literals are a constant shift count to the checker (rv32's
/// SUSPECTED; it was D-ANNOTATION-NEEDED), so the shift is exact: 8.
#[test]
fn a_saturating_literal_count_shifts_exactly() {
    let r =
        records("var y: u8 = 9\nscene S0 {\n  y = 1 << (0 +| 3)\n  loop { yield }\n}\nstart S0\n");
    assert_eq!(var(&r, "y"), 8);
}
