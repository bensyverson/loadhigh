//! The suggestions of the diagnostics audit ▸ Part 1 §7, Spellings and
//! syntax: each is left by plain `ldh fix`, applied by `--all`, and the
//! game then checks without its code.

use ldh_diag::Code;

use crate::support::suggested;

fn with(head: &str) -> String {
    format!("var n: u8 = 0\n{head} p() {{\n  n = 1\n}}\nscene Main {{\n  p()\n  wait 1\n}}\n")
}

#[test]
fn func_is_written_proc() {
    assert_eq!(suggested(Code::Syntax, &with("func")), with("proc"));
}

#[test]
fn def_and_function_are_written_proc() {
    assert_eq!(suggested(Code::Syntax, &with("def")), with("proc"));
    assert_eq!(suggested(Code::Syntax, &with("function")), with("proc"));
}
