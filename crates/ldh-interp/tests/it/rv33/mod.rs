//! Review rv33's probes of commit 93a7f13 in ldh-interp: `~` on a literal
//! flipping within its place's type (forms.rs ▸ flipped_operand and the
//! store's wrap) against ldh-check's complement.rs and its constant fold,
//! typed constants (consts.rs), and an `if` of mixed values typed by
//! literal_fit.rs ▸ arms_type. A probe marked `#[ignore = "rv33 F<n>: …"]`
//! asserts the correct behavior and fails today; the rest pin what was
//! checked and found sound.

use ldh_interp::RunError;
use ldh_ir::TraceRecord;

use crate::support::{input, run};

const HEAD: &str = "game T { target: dmg, edition: 1 }\n\
var y: u8 = 255\nvar z: u8 = 0\nvar w: u16 = 0\nvar s: i8 = -1\nvar ok: bool = true\n";

/// The checker's errors for `body`, and the run's outcome when there are
/// none.
fn probe(body: &str) -> (Vec<String>, Option<Result<Vec<TraceRecord>, RunError>>) {
    let src = format!("{HEAD}{body}");
    let parse = ldh_syntax::check("t.ldh", &src);
    assert!(parse.errors().is_empty(), "{body}\n{:?}", parse.errors());
    let files = vec![parse];
    let errors: Vec<String> = crate::support::check(&files)
        .diagnostics
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| format!("{} {}", d.code.name(), d.message))
        .collect();
    if !errors.is_empty() {
        return (errors, None);
    }
    (errors, Some(run(&files, &input(1, &[]))))
}

/// `stmts` run once in a scene; the last record's `name`.
#[track_caller]
fn after(stmts: &str, name: &str) -> i64 {
    let body = format!("scene S {{\n{stmts}\n  loop {{ yield }}\n}}\nstart S\n");
    let (errors, out) = probe(&body);
    assert!(errors.is_empty(), "{stmts}: {errors:?}");
    let records = out
        .expect("a run")
        .unwrap_or_else(|e| panic!("{stmts}: {e:?}"));
    records.last().expect("a record").vars[name]
}

/// What THE GOAL forbids: an accepted program that stops.
#[track_caller]
fn refused_or_runs(stmts: &str) {
    let body = format!("scene S {{\n{stmts}\n  loop {{ yield }}\n}}\nstart S\n");
    if let (_, Some(Err(e))) = probe(&body) {
        panic!("accepted, then stopped: {stmts}: {e:?}");
    }
}

// ---- `~` on a literal: the checker's flip against the interpreter's ----------

/// Sound: each value the checker types for `~` on a literal into an integer
/// place is the value the interpreter stores (by the store's wrap, or the
/// cast's recorded type).
#[test]
fn a_complemented_literal_stores_what_the_checker_types() {
    for (stmt, name, want) in [
        ("z = ~0", "z", 255),
        ("z = (~0)", "z", 255),
        ("z = ~(0)", "z", 255),
        ("z = -~0", "z", 1),
        ("z = ~(-4)", "z", 3),
        ("w = ~0", "w", 65535),
        ("w = ~300", "w", 65235),
        ("s = ~0", "s", -1),
        ("w = ~0 as u8", "w", 255),
        ("w = (~0) as u8", "w", 255),
        ("w = (~0 as u8) as u16 + 1", "w", 256),
        ("z = if ok { ~0 } else { 3 }", "z", 255),
        ("z = if ok { y } else { ~0 }", "z", 255),
    ] {
        assert_eq!(after(&format!("  {stmt}"), name), want, "{stmt}");
    }
}

/// Sound: a typed constant of a complemented literal is the flipped value
/// in both. (An untyped one, `let K = ~0` then `z = K`, is accepted and
/// stores 255, as `let L = 300` then `z = L` stores 44: question 380 (a),
/// planned in leaf POnmeh, not built.)
#[test]
fn a_complemented_constant_agrees_with_the_fold() {
    let body = "let M: u8 = ~0\nlet Q: u16 = (~0)\nscene S {\n  w = M as u16 + 1\n  z = M\n  loop { yield }\n}\nstart S\n";
    let (errors, out) = probe(body);
    assert!(errors.is_empty(), "{errors:?}");
    let r = out.expect("a run").expect("runs");
    assert_eq!(r.last().unwrap().vars["w"], 256);
    assert_eq!(r.last().unwrap().vars["z"], 255);
}

/// Sound: casts nested to the parser's limit around `~0` (forms.rs ▸
/// cast_expr gained a local and flipped_operand, on the eval recursion)
/// run without overflowing the stack.
#[test]
fn casts_of_a_complement_nested_to_the_parsers_limit_run() {
    let make = |n: usize| format!("  z = {}~0{}", "(".repeat(n), " as u8)".repeat(n));
    let parses = |n: usize| {
        let src = format!(
            "{HEAD}scene S {{\n{}\n  loop {{ yield }}\n}}\nstart S\n",
            make(n)
        );
        ldh_syntax::check("t.ldh", &src).errors().is_empty()
    };
    let mut n = 1;
    while parses(n * 2) && n < 2048 {
        n *= 2;
    }
    let (mut lo, mut hi) = (n, n * 2);
    while hi - lo > 1 {
        let mid = (lo + hi) / 2;
        if parses(mid) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    refused_or_runs(&make(lo));
}

/// The integrator's decision (04 §6, Revision 84): `~` on a literal beside a
/// typed integer partner flips within the partner's type, in the run as in
/// the checker, and in a typed constant's fold.
#[test]
fn a_complement_beside_a_typed_partner_flips_in_its_type() {
    for (stmt, name, want) in [
        ("z = y & ~1", "z", 254),
        ("z = ~1 & y", "z", 254),
        ("z = y | (~1)", "z", 255),
        ("z = y ^ ~0", "z", 0),
        ("w = w | ~0x0F", "w", 65520),
        ("s = s & ~3", "s", -4),
        ("ok = y == ~0", "ok", 1),
        ("ok = ~0 > y", "ok", 0),
    ] {
        assert_eq!(after(&format!("  {stmt}"), name), want, "{stmt}");
    }
    // Exact, `Y ^ ~254` is -256, an `i16`, and a negative shift count.
    let body = "let Y: u8 = 1\nlet C = Y ^ ~254\nscene S {\n  z = C\n  w = (2 as u16) << C\n  loop { yield }\n}\nstart S\n";
    let (errors, out) = probe(body);
    assert!(errors.is_empty(), "{errors:?}");
    let r = out.expect("a run").expect("runs");
    assert_eq!(r.last().unwrap().vars["z"], 0);
    assert_eq!(r.last().unwrap().vars["w"], 2);
}

// ---- an `if` of a literal and a value of another type ------------------------

/// literal_fit.rs ▸ arms_type types an `if` whose arms are a literal and a
/// value of a type other than the place's as Unknown, and so does
/// chain_misuse::branches for two typed arms that differ: the place never
/// judges it. A `bool` arm into a `u8` is accepted (pre-existing in
/// branches; arms_type, rv32's fix, covers only literal-or-place-typed
/// arms), and the interpreter stores the bool as a number.
#[test]

fn an_if_of_a_bool_and_a_literal_into_a_u8_is_refused() {
    let stmt = "  z = if ok { true } else { 3 }";
    refused_or_runs(stmt);
    let body = format!("scene S {{\n{stmt}\n  loop {{ yield }}\n}}\nstart S\n");
    let (errors, _) = probe(&body);
    assert!(
        !errors.is_empty(),
        "accepted: the run stores {}",
        after(stmt, "z")
    );
}

/// The same hole without a stop: `s: i8 = -1` reaches `z: u8` as 255 with no
/// D-NARROWING, which `z = s` draws.
#[test]

fn an_if_of_a_literal_and_an_i8_into_a_u8_is_refused() {
    let stmt = "  z = if !ok { 3 } else { s }";
    let body = format!("scene S {{\n{stmt}\n  loop {{ yield }}\n}}\nstart S\n");
    let (errors, _) = probe(&body);
    assert!(
        !errors.is_empty(),
        "accepted: the run stores {}",
        after(stmt, "z")
    );
}
