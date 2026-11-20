//! The frozen grammar fixtures (fixtures/README.md): every program under
//! `parse/` parses and reprints byte for byte (criterion mUd), and every
//! syntactic case under `diagnostics/` gives its expected code at its
//! expected position (criterion bxN).

use std::fs;
use std::path::{Path, PathBuf};

use ldh_diag::Diagnostic;
use ldh_syntax::check;
use serde_json::Value;

/// Codes the retired Lark checker raised that need more than the syntax
/// tree: they belong to ldh-check, so their cases are skipped here.
/// D-HOLE-FORMAT is one since a format's characters took `.` (question
/// 789): `{n:0.5}` was D-SYNTAX at the `.` and is the checker's now.
const CHECKER_CODES: &[&str] = &["D-PATTERN-MISSING-PAYLOAD", "D-HOLE-FORMAT"];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures")
}

fn files(dir: &Path, ext: &str) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .map(|e| e.expect("a readable entry").path())
        .filter(|p| p.extension().is_some_and(|x| x == ext))
        .collect();
    out.sort();
    out
}

fn stem(path: &Path) -> String {
    path.file_stem().unwrap().to_string_lossy().into_owned()
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn describe(errors: &[Diagnostic]) -> String {
    errors
        .iter()
        .map(|e| {
            format!(
                "{}:{}: {}: {}",
                e.primary.line,
                e.primary.col,
                e.code.name(),
                e.message
            )
        })
        .collect::<Vec<_>>()
        .join("; ")
}

#[test]
fn every_parse_program_parses_and_reprints_byte_for_byte() {
    let mut failures = Vec::new();
    let mut count = 0;
    for set in ["s4", "design", "checker"] {
        for path in files(&root().join("parse").join(set), "ldh") {
            count += 1;
            let source = read(&path);
            let result = check(&stem(&path), &source);
            if result.reprint() != source {
                failures.push(format!("{set}/{}: reprint differs", stem(&path)));
            }
            if !result.errors().is_empty() {
                failures.push(format!(
                    "{set}/{}: {}",
                    stem(&path),
                    describe(result.errors())
                ));
            }
        }
    }
    assert_eq!(count, 310, "the parse sets hold 12 + 49 + 249 programs");
    assert!(
        failures.is_empty(),
        "{} of {count} failed:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// What one diagnostics case expects, read from its sidecar.
struct Case {
    name: String,
    source: String,
    code: Option<String>,
    line: Option<u32>,
    col: Option<u32>,
    contains: Vec<String>,
    lacks: Vec<String>,
}

fn cases(set: &str) -> Vec<Case> {
    files(&root().join("diagnostics").join(set), "json")
        .into_iter()
        .map(|json| {
            let v: Value = serde_json::from_str(&read(&json)).expect("a JSON sidecar");
            let strings = |key: &str| -> Vec<String> {
                v.get(key)
                    .and_then(Value::as_array)
                    .map(|a| a.iter().map(|s| s.as_str().unwrap().to_owned()).collect())
                    .unwrap_or_default()
            };
            let num = |key: &str| v[key].as_u64().map(|n| n as u32);
            Case {
                name: stem(&json),
                source: read(&json.with_extension("ldh")),
                code: v["code"].as_str().map(str::to_owned),
                line: num("line"),
                col: num("column"),
                contains: strings("contains"),
                lacks: strings("lacks"),
            }
        })
        .collect()
}

/// The problems with one case's result, empty when it gives what it should.
fn judge(case: &Case) -> Vec<String> {
    let result = check(&case.name, &case.source);
    let errors = result.errors();
    let mut problems = Vec::new();
    if result.reprint() != case.source {
        problems.push("reprint differs".to_owned());
    }
    if errors.is_empty() {
        problems.push("no error".to_owned());
        return problems;
    }
    if let Some(code) = &case.code {
        let at = errors.iter().find(|e| {
            e.code.name() == code.as_str()
                && case.line.is_none_or(|l| e.primary.line == l)
                && case.col.is_none_or(|c| e.primary.col == c)
        });
        if at.is_none() {
            problems.push(format!(
                "want {code} at {:?}:{:?}, got {}",
                case.line,
                case.col,
                describe(errors)
            ));
        }
    } else if let (Some(line), Some(col)) = (case.line, case.col) {
        // A position with no code: an error there.
        if !errors
            .iter()
            .any(|e| e.primary.line == line && e.primary.col == col)
        {
            problems.push(format!(
                "want an error at {line}:{col}, got {}",
                describe(errors)
            ));
        }
    }
    for text in &case.contains {
        // The Lark checker's wording `unexpected `X``: an error on the token X.
        if let Some(tok) = text
            .strip_prefix("unexpected `")
            .and_then(|t| t.strip_suffix('`'))
            && !errors
                .iter()
                .any(|e| case.source.get(e.primary.start..e.primary.end) == Some(tok))
        {
            problems.push(format!(
                "want an error on `{tok}`, got {}",
                describe(errors)
            ));
        }
    }
    for text in &case.lacks {
        if text.starts_with("D-") && errors.iter().any(|e| e.code.name() == text.as_str()) {
            problems.push(format!("want no {text}, got {}", describe(errors)));
        }
    }
    problems
}

fn run(set: &str, expected_cases: usize, skip: impl Fn(&Case) -> bool) {
    let all = cases(set);
    assert_eq!(all.len(), expected_cases, "{set} case count");
    let mut failures = Vec::new();
    let mut judged = 0;
    for case in all.iter().filter(|c| !skip(c)) {
        judged += 1;
        for p in judge(case) {
            failures.push(format!("{}: {p}", case.name));
        }
    }
    assert!(
        failures.is_empty(),
        "{} problems in {judged} {set} cases:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

fn belongs_to_check(case: &Case) -> bool {
    case.code
        .as_deref()
        .is_some_and(|c| CHECKER_CODES.contains(&c))
}

#[test]
fn every_syntactic_checker_case_gives_its_code_at_its_position() {
    run("checker", 325, belongs_to_check);
}

/// S6's syntactic programs: 09 (an `else` on a new line) and 10 (`and`).
#[test]
fn the_syntactic_s6_cases_give_their_codes() {
    run("s6", 10, |c| !matches!(c.name.as_str(), "09" | "10"));
}

/// S6's other eight programs hold type and effect errors, so they parse.
#[test]
fn the_other_s6_programs_parse_cleanly() {
    for case in cases("s6")
        .iter()
        .filter(|c| !matches!(c.name.as_str(), "09" | "10"))
    {
        let result = check(&case.name, &case.source);
        assert!(
            result.errors().is_empty(),
            "{}: {}",
            case.name,
            describe(result.errors())
        );
        assert_eq!(result.reprint(), case.source, "{}", case.name);
    }
}
