//! Review rv64a's interpreter probes of 63f77c7: n-ary `max`, `min` and
//! `clamp` with integer literals beside an `fx` or a `px` argument. Each
//! red probe is ignored with its finding's number.

use crate::support::input;

/// Today's checker's errors and the run's `ok` after `stmts` run once in a
/// scene.
fn run(stmts: &str) -> (Vec<String>, Result<i64, String>) {
    let src = format!(
        "game T {{ target: dmg, edition: 1 }}\nvar ok: bool = false\nvar p: px = 0.0\nvar f: fx = 0.0\n\
         scene S {{\n{stmts}\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let parse = ldh_syntax::check("t.ldh", &src);
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    let files = [parse];
    let checked = ldh_check::check(&files);
    let errors = checked
        .diagnostics
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| format!("{} {}", d.code.name(), d.message))
        .collect();
    let ran = match ldh_interp::trace(&checked.program, &input(1, &[])) {
        Ok(r) => Ok(r.last().expect("a record").vars["ok"]),
        Err(e) => Err(format!("{e:?}")),
    };
    (errors, ran)
}

/// rv64a F2 (ldh-check's rv64a_probes): today's checker accepted an
/// integer literal that the call's fixed-point type cannot hold, and the
/// run stopped at the call with Unsupported ("a literal its type cannot
/// hold, which the checker refuses (D-LITERAL-RANGE)"). The checker now
/// refuses each with that one error, and the run handed the refused
/// program still stops cleanly rather than panicking.
#[test]
fn rv64a_f2_min_max_clamp_with_a_literal_fixed_point_cannot_hold_is_refused() {
    let mut bad = Vec::new();
    for stmt in [
        "f = max(f, 200)",
        "f = clamp(f, 200, f)",
        "p = max(p, 40000)",
        "p = max(f, 40000, p)",
    ] {
        let (errors, ran) = run(&format!("  {stmt}\n  ok = true"));
        let refused = matches!(errors.as_slice(), [e] if e.starts_with("D-LITERAL-RANGE"));
        if !refused || ran == Ok(1) {
            bad.push(format!("{stmt}: errors {errors:?}, ran {ran:?}"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
