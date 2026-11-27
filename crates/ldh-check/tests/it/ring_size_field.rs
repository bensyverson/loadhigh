//! A ring's size is the call `r.size()` (03 ▸ ring), not a field: `r.size`,
//! and any other member a ring lacks, is D-UNKNOWN-NAME naming the call,
//! where it was D-CHECKER-GAP (leaf `qrYSke`).

fn full(src: &str) -> Vec<ldh_diag::Diagnostic> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}\n{src}", parse.errors());
    ldh_check::check(&[parse]).diagnostics
}

fn shown(src: &str) -> Vec<String> {
    full(src)
        .iter()
        .map(|d| {
            format!(
                "{} :{}:{} {} | {}",
                d.code.name(),
                d.primary.line,
                d.primary.col,
                d.message,
                d.remedy.as_deref().unwrap_or("")
            )
        })
        .collect()
}

/// A scene whose frame runs `body`, over a ring `undo` and a `u8` `n`.
fn game(body: &str) -> String {
    format!(
        "var undo: ring<u8, 4>\nvar n: u8 = 0\nscene S {{\n  every frame {{\n    {body}\n  }}\n}}\nstart S\n"
    )
}

#[track_caller]
fn one(src: &str) -> String {
    let got = shown(src);
    assert_eq!(got.len(), 1, "{got:#?}\n{src}");
    got.into_iter().next().unwrap()
}

const REMEDY: &str = "a ring's size is a call: write undo.size()";

#[test]
fn a_ring_size_read_as_a_field_names_the_call() {
    assert_eq!(
        one(&game("n = undo.size")),
        format!("D-UNKNOWN-NAME :5:14 undo.size is not declared; nearest: undo.size() | {REMEDY}")
    );
}

#[test]
fn the_refusal_stands_in_a_condition_a_let_an_argument_and_a_statement() {
    for body in [
        "if undo.size > 2 {\n      n = 1\n    }",
        "let k = undo.size\n    n = k",
        "n = n + undo.size",
        "undo.push(undo.size)",
    ] {
        let got = shown(&game(body));
        assert!(
            got.iter()
                .any(|d| d.starts_with("D-UNKNOWN-NAME") && d.contains("undo.size()")),
            "{body}: {got:#?}"
        );
        assert!(
            got.iter().all(|d| !d.starts_with("D-CHECKER-GAP")),
            "{body}: {got:#?}"
        );
    }
}

#[test]
fn a_ring_in_a_record_or_a_parameter_is_refused_the_same() {
    let src = "record R { h: ring<u8, 4> }\nfn f(r: R, g: ring<u8, 4>) -> u8 {\n  return r.h.size + g.size\n}\n";
    let got = shown(src);
    let n = got
        .iter()
        .filter(|d| d.starts_with("D-UNKNOWN-NAME"))
        .count();
    assert_eq!(n, 2, "{got:#?}");
    assert!(got.iter().any(|d| d.contains("r.h.size()")), "{got:#?}");
    assert!(got.iter().any(|d| d.contains("g.size()")), "{got:#?}");
}

#[test]
fn another_ring_method_read_as_a_field_names_its_call() {
    let got = one(&game("n = undo.top"));
    assert!(
        got.starts_with("D-UNKNOWN-NAME :5:14 undo.top is not declared; nearest: undo.top()"),
        "{got}"
    );
    assert!(got.ends_with("write undo.top()"), "{got}");
}

#[test]
fn a_member_no_ring_has_lists_the_ring_methods() {
    let got = one(&game("n = undo.length"));
    assert!(
        got.starts_with("D-UNKNOWN-NAME :5:14 undo.length is not declared"),
        "{got}"
    );
    assert!(
        got.ends_with("a ring has push, pop, top, size and clear, each a call"),
        "{got}"
    );
}

#[test]
fn the_calls_still_check() {
    assert!(shown(&game("n = undo.size()")).is_empty());
    assert!(shown(&game("undo.push(1)\n    undo.clear()")).is_empty());
}

#[test]
fn assigning_to_a_ring_size_is_not_a_checker_gap() {
    let got = shown(&game("undo.size = 3"));
    assert!(!got.is_empty(), "{got:#?}");
    assert!(
        got.iter().all(|d| !d.starts_with("D-CHECKER-GAP")),
        "{got:#?}"
    );
}

#[test]
fn an_array_s_own_unknown_member_is_unchanged() {
    let got = shown("var xs: u8[4]\nfn f() -> u8 {\n  return xs.size\n}\n");
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(got[0].contains("xs.size is not declared"), "{got:#?}");
    assert!(!got[0].contains("()"), "{got:#?}");
}
