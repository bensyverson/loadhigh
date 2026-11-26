//! Leaf qMT4Z1: `show_at(line)` is a test observable beside `scroll_x_at`
//! (07 ▸ Tests, Revision 1557): a `u8` line in, a `bool` out, read only in
//! a `test` block (D-TEST-ONLY). Until this leaf it was reserved and no
//! callable.

use ldh_diag::Diagnostic;

fn all(src: &str) -> Vec<Diagnostic> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    let parses = [parse];
    ldh_check::check(&parses).diagnostics
}

fn codes(src: &str) -> Vec<String> {
    all(src)
        .iter()
        .map(|d| format!("{}: {}", d.code.name(), d.message))
        .collect()
}

const HEAD: &str = "scene S {\n  loop { yield }\n}\nstart S\n";

#[test]
fn show_at_in_a_test_is_a_clean_bool_read() {
    let src = format!(
        "{HEAD}test T \"reads\" in S {{\n  tick 1\n  expect !show_at(100)\n  expect show_at(0)\n  \
         let s: bool = show_at(3 + 4)\n  expect s\n}}\n"
    );
    assert_eq!(codes(&src), Vec::<String>::new(), "{src}");
}

#[test]
fn show_at_outside_a_test_is_test_only() {
    let src = "proc p() {\n  let s: bool = show_at(3)\n}\n";
    let got = codes(src);
    assert!(
        got.contains(&"D-TEST-ONLY: show_at is read only in a test block".to_owned()),
        "{got:?}"
    );
}

#[test]
fn show_at_gives_a_bool_not_a_byte() {
    let src = format!("{HEAD}test T \"t\" in S {{\n  let s: u8 = show_at(3)\n}}\n");
    let got = codes(&src);
    assert!(
        got.iter().any(|c| c.starts_with("D-TYPE-MISMATCH")),
        "{got:?}"
    );
}

#[test]
fn show_at_takes_a_line_not_a_bool() {
    let src = format!("{HEAD}test T \"t\" in S {{\n  expect show_at(true)\n}}\n");
    let got = codes(&src);
    assert!(
        got.iter().any(|c| c.starts_with("D-TYPE-MISMATCH")),
        "{got:?}"
    );
}

#[test]
fn show_at_takes_exactly_one_argument() {
    let src = format!("{HEAD}test T \"t\" in S {{\n  expect show_at(1, 2)\n}}\n");
    let got = codes(&src);
    assert!(!got.is_empty(), "{src}");
    assert!(
        got.iter().all(|c| !c.starts_with("D-UNKNOWN-NAME")),
        "{got:?}"
    );
}
