//! What the fix of review rv31 F8 (leaf iszpwA) built beyond the
//! reviewer's probe: `c ?.up : .down`'s rewrite, and the chains with a
//! space before `?.` that stay chains.

use ldh_diag::Diagnostic;

fn errors(src: &str) -> Vec<Diagnostic> {
    ldh_syntax::check("t.ldh", src).errors().to_vec()
}

fn body(stmt: &str) -> String {
    format!("proc p() {{\n  {stmt}\n}}\n")
}

/// `src` with every fix applied, latest first.
fn fixed(src: &str) -> String {
    let mut edits: Vec<_> = errors(src).into_iter().flat_map(|d| d.fixes).collect();
    edits.sort_by_key(|e| std::cmp::Reverse(e.span.start));
    let mut out = src.to_owned();
    for e in edits {
        out.replace_range(e.span.start..e.span.end, &e.replacement);
    }
    out
}

#[test]
fn a_c_conditional_before_an_implicit_member_is_rewritten_with_its_dot() {
    assert_eq!(
        fixed(&body("x = flag ?.up : .down")),
        body("x = if flag { .up } else { .down }")
    );
    assert_eq!(
        fixed(&body("x = a ?.up : b ?.left : .down")),
        body("x = if a { .up } else if b { .left } else { .down }")
    );
}

#[test]
fn a_spaced_chain_with_no_colon_after_it_stays_a_chain() {
    for src in [
        "x = b ?.hp",
        "f(a: b ?.hp, c: 1)",
        "f(a: b ?.hp)",
        "x = b ?.hp ?? 0",
        "x = [for i in 0..b?.n: i]",
    ] {
        assert!(errors(&body(src)).is_empty(), "{src}");
    }
    assert!(errors("proc p() {\n  x = b ?.hp\n  let y: u8 = 1\n}\n").is_empty());
}
