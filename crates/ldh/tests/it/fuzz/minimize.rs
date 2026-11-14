use ldh_fuzz::minimize;

fn words(s: &str) -> Vec<String> {
    let (tokens, _) = ldh_syntax::lex(s);
    tokens
        .iter()
        .filter(|t| !t.kind.is_trivia())
        .map(|t| s[t.start..t.start + t.len].to_owned())
        .collect()
}

#[test]
fn a_planted_failure_shrinks_to_its_lines() {
    let src: String = (0..40)
        .map(|i| match i {
            13 => "let bug = 1\n".to_owned(),
            29 => "let bad = 2\n".to_owned(),
            _ => format!("let x{i} = {i}\n"),
        })
        .collect();
    let fails = |s: &str| s.contains("let bug = 1\n") && s.contains("let bad = 2\n");
    let out = minimize(&src, 10_000, fails);
    assert_eq!(out, "let bug = 1\nlet bad = 2\n");
}

#[test]
fn then_to_its_tokens() {
    let src = "var a: u8 = 1\nfn f() -> u8 {\n  return max(a, 200) + 3\n}\n";
    // Fails while the program still names `max` and then `200`, in order.
    let fails = |s: &str| {
        let w = words(s);
        let at = w.iter().position(|t| t == "max");
        at.is_some_and(|i| w[i..].iter().any(|t| t == "200"))
    };
    let out = minimize(src, 10_000, fails);
    assert_eq!(words(&out), ["max", "200"], "{out:?}");
}

#[test]
fn a_program_that_does_not_fail_comes_back_unchanged() {
    let src = "let a = 1\nlet b = 2\n";
    assert_eq!(minimize(src, 100, |_| false), src);
}

#[test]
fn it_keeps_to_its_budget() {
    let src: String = (0..64).map(|i| format!("let x{i} = {i}\n")).collect();
    let mut calls = 0;
    let out = minimize(&src, 25, |s| {
        calls += 1;
        s.contains("x63")
    });
    assert!(calls <= 25, "{calls} calls");
    assert!(out.contains("x63") && out.len() <= src.len());
}
