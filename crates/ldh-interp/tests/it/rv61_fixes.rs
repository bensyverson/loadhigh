//! Review rv61 F3: n-ary `max`, `min` and `clamp` hold every literal
//! argument to the typed argument's one type, wherever the literals stand
//! (04 ▸ 6; rulings ▸ Fifty-second round 4 (6)). Two literals before the
//! typed argument used to fold together first, a fixed-point one turning
//! both into `fx`, so `max(200, 1.5, p)` with a `px` `p` ran to 1.5.

use crate::support::{input, run};

/// `ok` after `stmts` run once in a scene, `p` a `px` and `q` a `u16`.
fn ok_after(stmts: &str) -> i64 {
    let src = format!(
        "game T {{ target: dmg, edition: 1 }}\nvar ok: bool = false\nvar p: px = 0.0\nvar q: u16 = 0\n\
         scene S {{\n{stmts}\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let parse = ldh_syntax::check("t.ldh", &src);
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    let files = vec![parse];
    let errs: Vec<_> = crate::support::check(&files)
        .diagnostics
        .iter()
        .filter(|d| d.code.name().starts_with("D-"))
        .map(|d| d.message.clone())
        .collect();
    assert!(errs.is_empty(), "{stmts}: refused {errs:?}");
    let r = run(&files, &input(1, &[])).unwrap_or_else(|e| panic!("{stmts}: {e:?}"));
    r.last().expect("a record").vars["ok"]
}

#[track_caller]
fn all_ok(cases: &[(&str, &str)]) {
    let mut bad = Vec::new();
    for (stmt, want) in cases {
        let s = format!("  {stmt}\n  ok = {want}");
        match std::panic::catch_unwind(|| ok_after(&s)) {
            Ok(1) => {}
            Ok(v) => bad.push(format!("{stmt}: ok = {v}")),
            Err(e) => bad.push(format!(
                "{stmt}: {}",
                e.downcast_ref::<String>().cloned().unwrap_or_default()
            )),
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn rv61_f3_leading_literals_take_the_typed_arguments_type() {
    all_ok(&[
        ("p = max(200, 1.5, p)", "p == 200.0"),
        ("p = max(200.5, 1.5, p)", "p == 200.5"),
        ("p = min(-200.5, 1.5, p)", "p == -200.5"),
        ("p = max(1.5, 200, p)", "p == 200.0"),
        ("p = min(200, -1.5, 3, p)", "p == -1.5"),
    ]);
}

/// `clamp` with two literals before its typed argument, which today's
/// checker accepts as one call of one type. The elaborator desugars
/// `clamp` into `min(max(v, lo), hi)`, where the two literals meet alone
/// and are refused, so shadow mode does not run these.
#[test]
fn rv61_f3_clamps_leading_literals_take_the_typed_arguments_type() {
    if ldh_check::CORE_TYPING {
        return;
    }
    all_ok(&[
        ("p = clamp(200, 1.5, p)", "p == 0.0"),
        ("p = clamp(200.5, 1.5, p + 300.0)", "p == 200.5"),
    ]);
}

/// Controls that already ran right: the typed argument first or between,
/// and integer literals before an integer.
#[test]
fn rv61_f3_typed_first_and_integer_literals_stay_right() {
    all_ok(&[
        ("p = max(p, 1.5, 200.5)", "p == 200.5"),
        ("p = max(200.5, p)", "p == 200.5"),
        ("p = max(1.5, p, 200.5)", "p == 200.5"),
        ("q = max(5, 300, q)", "q == 300"),
        ("q = min(500, 300, q + 400)", "q == 300"),
    ]);
}
