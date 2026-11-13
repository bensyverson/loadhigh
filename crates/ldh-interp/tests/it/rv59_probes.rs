//! Review rv59's interpreter probe of 182a87c: `min`/`max` of three or
//! more arguments now type in both checkers, so `ldh check` passes them
//! clean, but the interpreter runs only two (builtins.rs ▸ `("min" |
//! "max", [a, b])`).

use crate::support::{input, run};

/// S2 (suspected, low): a checked-clean `max(a, b, c)` stops the run as
/// Unsupported ("a built-in call the interpreter does not run yet").
#[test]
fn rv59_max_of_three_runs() {
    let src = "game T { target: dmg, edition: 1 }\nvar a: u8 = 3\nvar b: u8 = 9\nvar c: u8 = 0\nscene S {\n  c = max(a, b, 4)\n  loop { yield }\n}\nstart S\n";
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    let files = vec![parse];
    let got = run(&files, &input(1, &[])).map(|r| r.last().expect("a record").vars["c"]);
    assert!(matches!(got, Ok(9)), "{got:?}");
}

/// `min` of four, literals before and after the typed arguments, runs in
/// their one type (fix59).
#[test]
fn rv59_min_of_four_with_literals_runs() {
    let src = "game T { target: dmg, edition: 1 }\nvar a: u16 = 700\nvar b: u16 = 600\nvar c: u16 = 0\nscene S {\n  c = min(900, a, b, 650)\n  loop { yield }\n}\nstart S\n";
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    let files = vec![parse];
    let got = run(&files, &input(1, &[])).map(|r| r.last().expect("a record").vars["c"]);
    assert!(matches!(got, Ok(600)), "{got:?}");
}
