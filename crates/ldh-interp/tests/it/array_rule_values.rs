//! Array rules as values: nesting depth and signed bounds.

use ldh_interp::RunError;

use crate::support::{input, parse_clean, run};

fn clean(src: &str) -> bool {
    let parse = ldh_syntax::check("t.ldh", src);
    parse.errors().is_empty()
        && !crate::support::check(&[parse])
            .diagnostics
            .iter()
            .any(|d| d.severity == ldh_diag::Severity::Error)
}

/// Nested rules `n` deep as a local's fill.
fn nested(n: usize) -> String {
    format!(
        "var x: u8 = 0\nscene S {{\n  var t: u8{} = {}7{}\n  x = t{}\n  loop {{ yield }}\n}}\nstart S\n",
        "[1]".repeat(n),
        (0..n)
            .map(|k| format!("[for i{k} in 0..1: "))
            .collect::<String>(),
        "]".repeat(n),
        "[0]".repeat(n),
    )
}

/// The deepest nesting of array rules the checker accepts must run or
/// stop by name, never overflow the 2 MiB test stack.
#[test]
fn the_deepest_checked_nested_rules_run() {
    let (mut lo, mut hi) = (1, 2);
    while clean(&nested(hi)) && hi < 4096 {
        (lo, hi) = (hi, hi * 2);
    }
    while hi - lo > 1 {
        let mid = (lo + hi) / 2;
        if clean(&nested(mid)) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    eprintln!("deepest clean nesting: {lo}");
    let files = parse_clean("t.ldh", &nested(lo));
    match run(&files, &input(1, &[])) {
        Ok(r) => assert_eq!(r[0].vars["x"], 7),
        Err(RunError::Unsupported(u)) => eprintln!("stopped by name: {u:?}"),
        Err(e) => panic!("{e:?}"),
    }
}

/// A rule from a nonzero signed start in a top-level `let`.
#[test]
fn signed_rule_from_a_negative_bound() {
    let src = "let T: i8[4] = [for i in -2..2: i * 3]\nvar a: i8 = 0\nvar b: i8 = 0\nscene S {\n  a = T[0]\n  b = T[3]\n  loop { yield }\n}\nstart S\n";
    let r = run(&parse_clean("t.ldh", src), &input(1, &[])).expect("the run");
    assert_eq!((r[0].vars["a"], r[0].vars["b"]), (-6, 3));
}
