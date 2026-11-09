//! The drift guard against scripts/ldh.lark: `scripts/ldh_syntax_drift.py`
//! writes a generated sample of programs with the Python checker's verdict
//! on each, then runs this test with `LDH_DRIFT_CASES` naming that file.
//! Ignored in the ordinary suite, which has no Python; the script is how to
//! run it (its docstring has the command).

use std::fs;

use serde_json::{Value, json};

#[test]
#[ignore = "run by scripts/ldh_syntax_drift.py, which supplies the sample"]
fn the_parser_accepts_exactly_what_the_python_checker_accepts() {
    let path = std::env::var("LDH_DRIFT_CASES").expect("LDH_DRIFT_CASES names the sample");
    let text = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let mut disagreements = Vec::new();
    let mut total = 0;
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        let case: Value = serde_json::from_str(line).expect("a JSON line");
        total += 1;
        let source = case["source"].as_str().expect("source");
        let python_accepts = case["accepts"].as_bool().expect("accepts");
        let result = ldh_syntax::check("drift.ldh", source);
        if result.errors().is_empty() != python_accepts {
            let ours = result.errors().first().map_or("accepts".to_owned(), |e| {
                format!(
                    "{}:{}: {}: {}",
                    e.primary.line,
                    e.primary.col,
                    e.code.name(),
                    e.message
                )
            });
            let theirs = case["python"].as_str().unwrap_or("accepts");
            disagreements.push(format!(
                "{}\n  python: {theirs}\n  rust:   {ours}\n{source}",
                case["name"].as_str().unwrap_or("?")
            ));
        }
    }
    assert!(total > 0, "{path} holds no cases");
    assert!(
        disagreements.is_empty(),
        "{} of {total} cases disagree:\n{}",
        disagreements.len(),
        disagreements.join("\n---\n")
    );
}

/// For `scripts/ldh_syntax_drift.py --report`: writes each case's first
/// diagnostic as `L:C:CODE` (null where the parser accepts), one JSON line
/// per case, to the file `LDH_DRIFT_RUST` names. The script compares code
/// and position; nothing is asserted here.
#[test]
#[ignore = "run by scripts/ldh_syntax_drift.py --report"]
fn write_the_first_diagnostic_of_each_case() {
    let path = std::env::var("LDH_DRIFT_CASES").expect("LDH_DRIFT_CASES names the sample");
    let out = std::env::var("LDH_DRIFT_RUST").expect("LDH_DRIFT_RUST names the output");
    let text = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let mut lines = String::new();
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        let case: Value = serde_json::from_str(line).expect("a JSON line");
        let source = case["source"].as_str().expect("source");
        let result = ldh_syntax::check("drift.ldh", source);
        let first = result
            .errors()
            .first()
            .map(|e| format!("{}:{}:{}", e.primary.line, e.primary.col, e.code.name()));
        lines.push_str(&json!({ "rust": first }).to_string());
        lines.push('\n');
    }
    fs::write(&out, lines).unwrap_or_else(|e| panic!("{out}: {e}"));
}
