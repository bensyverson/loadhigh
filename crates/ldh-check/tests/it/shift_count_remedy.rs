//! The remedy for a signed shift count is one line of text that checks once
//! written: a comment between the operator and the count is dropped, and a
//! parenthesized count keeps its one pair of parentheses.

fn remedy(src: &str) -> String {
    let p = ldh_syntax::check("t.ldh", src);
    assert!(p.errors().is_empty(), "{src}\n{:?}", p.errors());
    let got = ldh_check::check(&[p]).diagnostics;
    assert_eq!(got.len(), 1, "{got:#?}");
    got[0].remedy.clone().unwrap_or_default()
}

#[test]
fn a_comment_before_the_count_is_not_copied_into_the_remedy() {
    let r = remedy("proc p(w: u8, n: i8) {\n  let a: u8 = w << // why\n    n\n}\n");
    assert!(r.starts_with("w << (n as u8)"), "{r}");
    assert!(!r.contains("//"), "{r}");
}

#[test]
fn a_parenthesized_count_keeps_its_one_pair_of_parentheses() {
    let r = remedy("proc p(w: u8, m: i8) {\n  let a: u8 = w << (m)\n}\n");
    assert!(r.starts_with("w << ((m) as u8)"), "{r}");
}
