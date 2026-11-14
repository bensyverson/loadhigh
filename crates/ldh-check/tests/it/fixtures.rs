//! The frozen fixtures (fixtures/README.md) for the checker: every checker
//! case whose code is ldh-check's, and every S6 error program that is not
//! syntax, gives its expected code at its expected position; the S4 corpus
//! checks with no errors but the findings [`S4_FINDINGS`] lists (a warning,
//! such as shmup's inexact `0.349`, is not one).

use std::fs;
use std::path::{Path, PathBuf};

use ldh_diag::{Diagnostic, Severity};
use serde_json::Value;

/// The codes of resolution and typing that the checker fixtures expect.
const TYPING_CODES: &[&str] = &["D-PATTERN-MISSING-PAYLOAD"];

/// The S6 programs whose error is ldh-check's: resolution and typing (03,
/// 04, 06), effects (01 D-TASK-NEVER-WAITS, 02 D-FN-IMPURE, 05
/// D-REF-ACROSS-WAIT), the CFG (07 D-LOOP-UNBOUNDED) and the write budget
/// (08 D-WRITES-EXCEED-BUDGET). 09 and 10 are syntax (ldh-syntax).
const S6_CHECKER: &[&str] = &["01", "02", "03", "04", "05", "06", "07", "08"];

/// `contains` texts a typed checker does not reproduce, with why.
const CONTAINS_EXCEPTIONS: &[(&str, &str)] = &[(
    "BarePayloadPattern.payload_variants_of_unequal_arity_in_two_unions_get_no_fix_text",
    // The scrutinee is typed A, so the pattern means A.Hit; the Python
    // checker, without types, names every union that declares Hit.
    "B.Hit",
)];

/// Errors in the S4 corpus that are findings against the design, each
/// exactly as described, with where it is open. Removing one here is how a
/// ruling that fixes it lands: one that no longer fires fails the test.
const S4_FINDINGS: &[&str] = &[
    // The paper scroller calls `platformer.ride`, which 05's std.platformer
    // bodies (crates/ldh-std) do not declare; std members are typed since
    // leaf 2mxZBI. Open question 64.
    "scroller: 134:19: D-UNKNOWN-NAME: platformer.ride is not declared",
    // Test H6's `oam.drawn_within`, spike s4's gap G42: refused until a
    // drawn-object observable is designed (rulings ▸ Eightieth round 1;
    // the spike no longer checks clean), which the checker gives since the
    // cut-over (leaf kVipam).
    "shmup: 359:28: D-UNKNOWN-NAME: oam.drawn_within is not declared; nearest: oam.max_per_line; 361:28: D-UNKNOWN-NAME: oam.drawn_within is not declared; nearest: oam.max_per_line",
];

/// The S4 programs refused only with D-CHECKER-GAP: each uses a std
/// module ldh-std does not embed (std.blocks, std.topdown), whose members
/// the elaborator cannot type, and each was accepted with no typed AST
/// until the fail-closed rule (part 12 Revision 65, 08 D-CHECKER-GAP).
const S4_GAPS: &[&str] = &["blocks", "round3-blocks", "topdown"];

fn s4_findings() -> Vec<&'static str> {
    S4_FINDINGS.to_vec()
}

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

fn describe(ds: &[Diagnostic]) -> String {
    ds.iter()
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

fn check_source(name: &str, source: &str) -> Vec<Diagnostic> {
    let parse = ldh_syntax::check(name, source);
    assert!(
        parse.errors().is_empty(),
        "{name} has syntax errors: {}",
        describe(parse.errors())
    );
    let parses = [parse];
    ldh_check::check(&parses).diagnostics
}

fn judge(set: &str, json: &Path) -> Vec<String> {
    let v: Value = serde_json::from_str(&read(json)).expect("a JSON sidecar");
    let name = stem(json);
    let source = read(&json.with_extension("ldh"));
    let code = v["code"].as_str().unwrap();
    let line = v["line"].as_u64().map(|n| n as u32);
    let col = v["column"].as_u64().map(|n| n as u32);
    let ds = check_source(&name, &source);
    let mut problems = Vec::new();
    let found = ds.iter().find(|d| {
        d.code.name() == code
            && line.is_none_or(|l| d.primary.line == l)
            && col.is_none_or(|c| d.primary.col == c)
    });
    let Some(found) = found else {
        problems.push(format!(
            "{set}/{name}: want {code} at {line:?}:{col:?}, got {}",
            describe(&ds)
        ));
        return problems;
    };
    let mut text = format!(
        "{} {}",
        found.message,
        found.remedy.clone().unwrap_or_default()
    );
    for fix in &found.fixes {
        text.push(' ');
        text.push_str(&fix.replacement);
    }
    for want in v["contains"].as_array().into_iter().flatten() {
        let want = want.as_str().unwrap();
        let excepted = CONTAINS_EXCEPTIONS.contains(&(name.as_str(), want));
        if !text.contains(want) && !excepted {
            problems.push(format!("{set}/{name}: want `{want}` in `{text}`"));
        }
    }
    problems
}

#[test]
fn every_typing_checker_case_gives_its_code_at_its_position() {
    let mut problems = Vec::new();
    let mut judged = 0;
    for json in files(&root().join("diagnostics/checker"), "json") {
        let v: Value = serde_json::from_str(&read(&json)).unwrap();
        if v["code"]
            .as_str()
            .is_some_and(|c| TYPING_CODES.contains(&c))
        {
            judged += 1;
            problems.extend(judge("checker", &json));
        }
    }
    assert_eq!(judged, 6, "the D-PATTERN-MISSING-PAYLOAD cases");
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn every_checker_s6_program_gives_its_code_at_its_position() {
    let mut problems = Vec::new();
    for name in S6_CHECKER {
        let json = root().join("diagnostics/s6").join(format!("{name}.json"));
        problems.extend(judge("s6", &json));
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn the_s4_corpus_checks_clean() {
    let findings = s4_findings();
    let mut problems = Vec::new();
    let mut seen = Vec::new();
    let mut count = 0;
    for path in files(&root().join("parse/s4"), "ldh") {
        count += 1;
        let ds: Vec<Diagnostic> = check_source(&stem(&path), &read(&path))
            .into_iter()
            .filter(|d| d.severity == Severity::Error)
            .collect();
        let found = format!("{}: {}", stem(&path), describe(&ds));
        if ds.is_empty() {
            continue;
        }
        let gaps_only = ds.iter().all(|d| d.code == ldh_diag::Code::CheckerGap);
        if gaps_only && S4_GAPS.contains(&stem(&path).as_str()) {
            seen.push(stem(&path));
            continue;
        }
        if findings.contains(&found.as_str()) {
            seen.push(found);
        } else {
            problems.push(found);
        }
    }
    // A finding that stops firing must leave the list with its ruling.
    for f in findings.iter().chain(S4_GAPS) {
        if !seen.iter().any(|s| s == f) {
            problems.push(format!("listed in S4_FINDINGS but not found: {f}"));
        }
    }
    assert_eq!(count, 12);
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}
