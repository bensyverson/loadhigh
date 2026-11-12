//! A number or a `bool` has no methods: `n.foo(m)` is D-UNKNOWN-NAME,
//! named with its type as a member read is (`u8.foo`; review rv36 S2: it
//! checked clean and the interpreter stopped on "a method call").

fn errors(src: &str) -> Vec<String> {
    let p = ldh_syntax::check("t.ldh", src);
    assert!(p.errors().is_empty(), "{src}\n{:?}", p.errors());
    ldh_check::check(&[p])
        .diagnostics
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| format!("{} {}", d.code.name(), d.message))
        .collect()
}

#[test]
fn a_method_called_on_a_number_or_a_bool_is_unknown() {
    let src = "var n: u8 = 0\nvar f: fx = 0\nvar b: bool = false\n\
               proc go() {\n  let a = n.foo(1)\n  f.bar()\n  var k: u16 = 1\n  k.baz(k)\n  b.qux()\n}\n";
    assert_eq!(
        errors(src),
        [
            "D-UNKNOWN-NAME u8.foo is not declared",
            "D-UNKNOWN-NAME fx.bar is not declared",
            "D-UNKNOWN-NAME u16.baz is not declared",
            "D-UNKNOWN-NAME bool.qux is not declared",
        ]
    );
}

#[test]
fn a_ring_method_is_still_a_method() {
    let src = "var r: ring<u8, 4> = []\nproc go() {\n  r.push(1)\n  let s = r.size()\n}\n";
    assert_eq!(errors(src), Vec::<String>::new());
}
