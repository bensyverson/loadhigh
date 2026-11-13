//! Review rv63's interpreter probes of df39c0e: n-ary `max`, `min` and
//! `clamp` with literals beside an `fx` and a `px` argument. Each red
//! probe is ignored with its finding's number.

use crate::support::input;

/// `ok` after `stmts` run once in a scene, run past the checker's
/// verdict: today's checker refuses these (rv63 F2), the elaborator, the
/// typing entry point to come, accepts them.
fn ok_past_the_checker(stmts: &str) -> Result<i64, String> {
    let src = format!(
        "game T {{ target: dmg, edition: 1 }}\nvar ok: bool = false\nvar p: px = 0.0\nvar f: fx = 0.0\n\
         scene S {{\n{stmts}\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let parse = ldh_syntax::check("t.ldh", &src);
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    let files = [parse];
    let checked = ldh_check::check(&files);
    match ldh_interp::trace(&checked.program, &input(1, &[])) {
        Ok(r) => Ok(r.last().expect("a record").vars["ok"]),
        Err(e) => Err(format!("{e:?}")),
    }
}

/// 04 ▸ 6: max, min and clamp take one type for every argument, literals
/// adapting, and "fx with px is px". builtins.rs ▸ in_typed_type converts
/// each literal to the first typed argument's type instead, so with `f`
/// (fx) first a literal only px holds stops the run ("a fixed-point
/// literal its type cannot hold"), where the design's value is 200.5.
#[test]
fn rv63_f2_max_of_fx_and_px_takes_the_px_literal() {
    let mut bad = Vec::new();
    for (stmt, want) in [
        ("p = max(f, 200.5, p)", "p == 200.5"),
        ("p = max(200.5, f, p)", "p == 200.5"),
        ("p = max(f, p, 200.5)", "p == 200.5"),
        ("p = min(f, -200.5, p)", "p == -200.5"),
        ("p = clamp(f, 200.5, p + 300.0)", "p == 200.5"),
        // The fixer's additions: two literals before the px, the px
        // between two fx.
        ("p = clamp(200, 1.5, p + 300.0)", "p == 200.0"),
        ("p = min(f, -200.5, f, p)", "p == -200.5"),
        ("p = max(f, p - 300.0, -300.25, f)", "p == 0.0"),
    ] {
        match ok_past_the_checker(&format!("  {stmt}\n  ok = {want}")) {
            Ok(1) => {}
            other => bad.push(format!("{stmt}: {other:?}")),
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// Control: with the px argument first the literal takes px and runs.
#[test]
fn rv63_f2_control_px_first_runs() {
    assert_eq!(
        ok_past_the_checker("  p = max(p, 200.5, f)\n  ok = p == 200.5"),
        Ok(1)
    );
}
