//! Review of 92fa7e3 (rev92): syntax probes.

use ldh_diag::Diagnostic;
use ldh_syntax::check;

fn errors(src: &str) -> Vec<Diagnostic> {
    check("t.ldh", src).errors().to_vec()
}

fn fixed(src: &str) -> String {
    let mut edits: Vec<_> = errors(src).into_iter().flat_map(|d| d.fixes).collect();
    edits.sort_by_key(|e| std::cmp::Reverse(e.span.start));
    let mut out = src.to_owned();
    for e in edits {
        out.replace_range(e.span.start..e.span.end, &e.replacement);
    }
    out
}

fn show(ds: &[Diagnostic]) -> Vec<String> {
    ds.iter()
        .map(|d| {
            format!(
                "{}:{}: {}: {} fixes={:?}",
                d.primary.line,
                d.primary.col,
                d.code.name(),
                d.message,
                d.fixes
                    .iter()
                    .map(|f| (f.span.start, f.span.end, f.replacement.clone()))
                    .collect::<Vec<_>>()
            )
        })
        .collect()
}

const UNION: &str = "union Action { Fight(target: u8), Fire, Heal(target: u8), Run }\n";

/// F5: where no range stands, `...` still carries the fix to `..=`, and the
/// fixed text does not parse either (`g(..=)`). A fix must yield text that
/// parses, or be withheld.
#[test]
fn rev92_range_spelling_fix_where_no_range_stands_yields_text_that_parses() {
    let src = "proc p() {\n  g(...)\n}\n";
    let errs = errors(src);
    assert_eq!(errs.len(), 1, "{:?}", show(&errs));
    if !errs[0].fixes.is_empty() {
        let f = fixed(src);
        assert!(errors(&f).is_empty(), "{f:?}: {:?}", show(&errors(&f)));
    }
}

/// F6: `a is Action . Fire` (a spaced dot, which 02 says does not parse) is
/// reported as D-BARE-MEMBER at `Action` with the fix `.Action . Fire`,
/// which still does not parse, plus a second D-SYNTAX for the same slip.
#[test]
fn rev92_bare_is_fix_before_a_spaced_dot_yields_text_that_parses() {
    let src = format!("{UNION}fn f(a: Action) -> bool {{\n  return a is Action . Fire\n}}\n");
    let errs = errors(&src);
    assert_eq!(errs.len(), 1, "{:?}", show(&errs));
    if !errs[0].fixes.is_empty() {
        let f = fixed(&src);
        assert!(errors(&f).is_empty(), "{f:?}: {:?}", show(&errors(&f)));
    }
}

#[test]
#[ignore = "exploration: REV92_CASES names a JSON-lines file"]
fn dump() {
    let path = std::env::var("REV92_CASES").unwrap();
    let text = std::fs::read_to_string(path).unwrap();
    for line in text.lines() {
        let v: serde_json::Value = serde_json::from_str(line).unwrap();
        let src = v["source"].as_str().unwrap();
        let errs = errors(src);
        println!("--- {}\n  py: {}", v["name"], v["python"]);
        for e in show(&errs) {
            println!("  rs: {e}");
        }
        let f = fixed(src);
        if f != src {
            println!("  fixed -> {:?}", show(&errors(&f)));
        }
    }
}
