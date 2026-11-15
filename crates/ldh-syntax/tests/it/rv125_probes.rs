//! Review rv125's probes of D-VAR-IN-CONDITION's recovery and fix
//! (crates/ldh-syntax/src/parser/var_slip.rs).

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::check;

fn errors(src: &str) -> Vec<Diagnostic> {
    check("t.ldh", src).errors().to_vec()
}

fn body(stmts: &str) -> String {
    format!("proc p(b: B?, d: B) {{\n  {stmts}\n}}\n")
}

fn lines(src: &str) -> Vec<(Code, u32)> {
    errors(src)
        .iter()
        .map(|d| (d.code, d.primary.line))
        .collect()
}

/// The while's block is still parsed after the slip: an error inside it
/// is reported, as one after an `if var`'s block is.
#[test]
#[ignore = "rv125 red probe: after while var the parser skips the loop's block, so an error inside it is not reported (as before the slip, with D-RESERVED-NAME)"]
fn an_error_inside_the_slipped_while_s_block_is_still_reported() {
    for stmt in [
        "while var b {\n    let x = = 1\n  }",
        "while var t = b max 4 {\n    let x = = 1\n  }",
    ] {
        let src = body(stmt);
        assert_eq!(
            lines(&src),
            [(Code::VarInCondition, 2), (Code::Syntax, 3)],
            "{stmt}"
        );
    }
}

/// Control for the probe above: an `if var`'s and a `guard var`'s block
/// are parsed.
#[test]
fn an_error_inside_the_slipped_if_s_block_is_reported() {
    for stmt in [
        "if var b {\n    let x = = 1\n  }",
        "guard var b else {\n    let x = = 1\n  }",
    ] {
        let src = body(stmt);
        assert_eq!(
            lines(&src),
            [(Code::VarInCondition, 2), (Code::Syntax, 3)],
            "{stmt}"
        );
    }
}

/// A write nested in a `for`, a closure-like handler block or a nested
/// `if` withholds the fix as a direct one does.
#[test]
fn a_nested_write_withholds_the_fix() {
    for stmt in [
        "if var t = b {\n    for i in 0..3 {\n      t = d\n    }\n  }",
        "if var t = b {\n    if true { t.hp += 1 }\n  }",
        "guard var t = b else { return }\n  while true {\n    t = d\n  }",
        "if var t = b {\n    go(&t)\n  }",
        "if var t = b {\n    go(n: &t.hp)\n  }",
    ] {
        let src = body(stmt);
        let errs = errors(&src);
        assert_eq!(errs.len(), 1, "{stmt}: {errs:#?}");
        assert!(errs[0].fixes.is_empty(), "{stmt}: {errs:#?}");
    }
}

/// Two slips in one condition: each reported, each with its own fix.
#[test]
fn two_slips_in_one_condition_are_each_reported_once() {
    let src = body("if var a = b, var c = b { }");
    let errs = errors(&src);
    assert_eq!(
        errs.iter().map(|d| d.code).collect::<Vec<_>>(),
        [Code::VarInCondition, Code::VarInCondition],
        "{errs:#?}"
    );
    for d in &errs {
        assert_eq!(&src[d.primary.start..d.primary.end], "var");
        assert_eq!(d.fixes.len(), 1, "{d:#?}");
    }
}

/// A clause continued on the next line after a comma is still the slip.
#[test]
fn a_slip_after_a_comma_and_a_line_break_is_the_slip() {
    let src = body("if let a = b,\n     var c = b { }");
    let errs = errors(&src);
    assert_eq!(
        errs.iter()
            .map(|d| (d.code, d.primary.line))
            .collect::<Vec<_>>(),
        [(Code::VarInCondition, 3)],
        "{errs:#?}"
    );
}

/// Valid code around `if` and `var` gives no error at all.
#[test]
fn valid_code_near_if_and_var_is_untouched() {
    for stmt in [
        "if d.hp > 0 { var y: u8 = 1 }",
        "if d.hp > 0 {\n    var y: u8 = 1\n  }\n  var z: u8 = 2",
        "let v: u8 = if d.hp > 0 { 1 } else { 2 }",
        "var varx: u8 = 0\n  if varx > 0, varx < 3 { }",
        "while d.hp > 0 max 4 {\n    var y: u8 = 1\n  }",
    ] {
        let src = body(stmt);
        let errs = errors(&src);
        assert!(errs.is_empty(), "{stmt}: {errs:#?}");
    }
}
