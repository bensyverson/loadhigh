//! Leaf Ai2TN7: fixed-point literals alone compute exactly (04 ▸ 6, the
//! literal row; review rv38 F1), and a field default that kills its own
//! actor ends the defaults while the spawner goes on (04 ▸ 3; rulings ▸
//! Fifty-third round 4; review rv38 F3). rv38's own probes are in
//! `rv38/`; these pin the choices the fix made.

use ldh_interp::RunError;
use ldh_ir::TraceRecord;

use crate::support::{input, run};

const VARS: &str = "game T { target: dmg, edition: 1 }\n\
var f: fx = 0.0\nvar p: px = 0.0\nvar ok: bool = false\nvar a8: u8 = 0\n";

/// The value of `name` after the scene runs `stmts` (`;;` between lines),
/// asserting the program checks clean.
fn value(top: &str, stmts: &str, name: &str) -> Result<i64, String> {
    let body = format!("  {}", stmts.replace(";;", "\n  "));
    let src = format!("{VARS}{top}\nscene S {{\n{body}\n  loop {{ yield }}\n}}\nstart S\n");
    let parse = ldh_syntax::check("t.ldh", &src);
    assert!(parse.errors().is_empty(), "{stmts}\n{:?}", parse.errors());
    let files = vec![parse];
    let errors: Vec<&str> = ldh_check::check(&files)
        .diagnostics
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| d.code.name())
        .collect();
    assert!(
        errors.is_empty(),
        "{stmts}: the checker's errors {errors:?}"
    );
    run(&files, &input(1, &[]))
        .map(|r: Vec<TraceRecord>| r.last().expect("a record").vars[name])
        .map_err(|e: RunError| format!("{e:?}"))
}

/// Each written literal is its nearest 256th first (04 ▸ 6, literals:
/// what `ldh fix` rewrites it to), and the operation on those values is
/// exact; the result rounds to the nearest 256th, ties away from zero, only
/// where a place or a typed partner gives it a type.
#[test]
fn literal_products_and_quotients_are_exact_until_a_type_meets_them() {
    for (stmts, name, want) in [
        // 1.5 · 1.5 is 2.25 exactly.
        ("f = 1.5 * 1.5", "f", 576),
        // 1/3 is 85.33 256ths, nearest 85.
        ("f = 1.0 / 3.0", "f", 85),
        // Exact in between: (1/3) · 3 is 1, where an fx 1/3 times 3 is 255.
        ("f = 1.0 / 3.0 * 3.0", "f", 256),
        ("ok = 1.0 / 3.0 * 3.0 == 1.0", "ok", 1),
        // 0.5/256 is a tie, away from zero either side.
        ("p = 0.5 * 0.00390625", "p", 1),
        ("p = -0.5 * 0.00390625", "p", -1),
        // Past fx in between, back inside it at the end.
        ("f = 100.0 * 4.0 / 8.0", "f", 12800),
        // 0.1 is 26 256ths as written (W-INEXACT-LITERAL), so twice it is 52.
        ("f = 0.1 + 0.1", "f", 52),
        // A typed partner takes the exact value in its type.
        ("f = 1.0;;f = f + (1.0 / 3.0 * 3.0)", "f", 512),
        ("p = 1.0;;p = p * (-100.0 - 100.0)", "p", -51200),
        // A compound assignment and a built-in take it the same way.
        ("f = 1.0;;f += 200.0 - 199.0", "f", 512),
        ("p = min(p, -100.0 - 100.0)", "p", -51200),
        // An untyped literal comparison, both orders.
        ("ok = 0.0 - 128.0 < -127.5", "ok", 1),
        ("ok = 200.0 >= 100.0 + 100.0", "ok", 1),
    ] {
        assert_eq!(value("", stmts, name), Ok(want), "{stmts}");
    }
}

/// A result no type in the place can hold stops as any literal its type
/// cannot hold does, never wrapped. Under the elaborator the checker
/// refuses it first: a literal is judged where it meets its type, and
/// -129.0 meets `fx` (04:82; part 12 ▸ Literals); today's checker lets it
/// through to the run until the cut-over (`ldh_check::CORE_TYPING`).
#[test]
fn an_exact_literal_result_past_its_place_stops_never_wraps() {
    let stmts = "f = 0.0 - 128.0 - 1.0";
    if ldh_check::CORE_TYPING {
        let src = format!("{VARS}\nscene S {{\n  {stmts}\n  loop {{ yield }}\n}}\nstart S\n");
        let files = vec![ldh_syntax::check("t.ldh", &src)];
        let codes: Vec<&str> = ldh_check::check(&files)
            .diagnostics
            .iter()
            .map(|d| d.code.name())
            .collect();
        assert_eq!(codes, ["D-LITERAL-RANGE"]);
        return;
    }
    // Today's checker accepts it; the elaborator refuses it, so it has no
    // typed AST and is not run (it stopped as an unchecked literal did;
    // leaf 52Pfen).
    let src = format!("{VARS}\nscene S {{\n  {stmts}\n  loop {{ yield }}\n}}\nstart S\n");
    let errors = crate::support::no_typed_ast(&[ldh_syntax::check("t.ldh", &src)]);
    assert!(errors[0].starts_with("D-LITERAL-RANGE"), "{errors:?}");
}

const SPAWNS: &str = "game T { target: dmg, edition: 1 }
var after: u8 = 0
var seen: u8 = 0
var zero: u8 = 0
pool zs: Z[1]
proc zap(z: Z) -> u8 {
  kill z
  return 1
}
proc note() -> u8 {
  seen += 1
  return 3
}
actor Z 8x8 {
  w: u8 = note()
  x: u8 = zap(self)
  y: u8 = note()
  loop { yield }
}
scene S {
  SCENE
  loop { yield }
}
start S
";

fn spawned(scene: &str) -> Result<Vec<TraceRecord>, RunError> {
    let src = SPAWNS.replace("SCENE", scene);
    let parse = ldh_syntax::check("t.ldh", &src);
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    let files = vec![parse];
    run(&files, &input(3, &[]))
}

/// The default that killed its own actor ends the defaults: the fields
/// below it are never evaluated (a killed owner runs nothing more this
/// tick, 04 ▸ 3), the spawn completes, the reference it returns reads as
/// killed, and the spawner's trail goes on. Phase 5 frees the slot, so a
/// later spawn in the one-slot pool finds it free.
#[test]
#[ignore = "red probe: no typed AST until the elaborator narrows an optional reference by flow (its defect: flow narrowing is not elaborated); the interpreter runs only the typed AST (leaf 52Pfen)"]
fn a_default_that_kills_its_own_actor_ends_the_defaults_and_the_spawner_goes_on() {
    let r = spawned("let z = spawn Z in zs\n  if z == none {\n    after = 9\n  } else if z.alive {\n    after = 8\n  } else {\n    after = 1\n  }")
        .unwrap_or_else(|e| panic!("{e:?}"));
    let after: Vec<i64> = r.iter().map(|x| x.vars["after"]).collect();
    let seen: Vec<i64> = r.iter().map(|x| x.vars["seen"]).collect();
    assert_eq!(after, [1, 1, 1]);
    assert_eq!(seen, [1, 1, 1], "only the default above the kill ran");
    let r = spawned("spawn Z in zs\n  yield\n  spawn Z in zs\n  after = 2")
        .unwrap_or_else(|e| panic!("{e:?}"));
    let after: Vec<i64> = r.iter().map(|x| x.vars["after"]).collect();
    let seen: Vec<i64> = r.iter().map(|x| x.vars["seen"]).collect();
    assert_eq!(after, [0, 2, 2]);
    assert_eq!(seen, [1, 2, 2]);
    // The spawn's arguments are the spawner's, evaluated as usual: one
    // that divides by zero is the debug check.
    let r = spawned("spawn Z(y: 1 / zero) in zs\n  after = 3");
    assert!(
        matches!(&r, Err(e) if format!("{e:?}").contains("DivisionByZero")),
        "{:?}",
        r.map(|r| r.len())
    );
}
