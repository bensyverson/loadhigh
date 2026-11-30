//! The frozen spike outputs under `fixtures/` (fixtures/README.md) are
//! well-formed and none of their sets is empty. Written by
//! `scripts/freeze_fixtures.py`; the crates test against them as they arrive
//! (edition-1 plan ▸ build order 1). This file checks only shape: whether each
//! program parses, gives its diagnostic, or reproduces its trace is asserted
//! by the crates that do those jobs, once they exist.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

/// The buttons a key script may hold, as S2's retired `interp.py` names them.
const BUTTONS: [&str; 8] = ["a", "b", "select", "start", "right", "left", "up", "down"];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures")
}

/// The files in `dir` with extension `ext`, sorted; empty if `dir` is missing.
fn files(dir: &Path, ext: &str) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out: Vec<PathBuf> = entries
        .map(|e| e.expect("a readable entry").path())
        .filter(|p| p.extension().is_some_and(|x| x == ext))
        .collect();
    out.sort();
    out
}

fn subdirs(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out: Vec<PathBuf> = entries
        .map(|e| e.expect("a readable entry").path())
        .filter(|p| p.is_dir())
        .collect();
    out.sort();
    out
}

fn read_json(path: &Path, problems: &mut Vec<String>) -> Option<Value> {
    let text = match fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) => {
            problems.push(format!("{}: {e}", path.display()));
            return None;
        }
    };
    match serde_json::from_str(&text) {
        Ok(v) => Some(v),
        Err(e) => {
            problems.push(format!("{}: not JSON: {e}", path.display()));
            None
        }
    }
}

fn assert_no_problems(what: &str, problems: &[String]) {
    assert!(
        problems.is_empty(),
        "{what}: {} problems:\n{}",
        problems.len(),
        problems.join("\n")
    );
}

/// The kind of value a sidecar field must hold.
#[derive(Clone, Copy)]
enum Field {
    Str,
    OptStr,
    Pos,
    OptPos,
    StrList,
}

fn check_fields(
    path: &Path,
    obj: &Map<String, Value>,
    fields: &[(&str, Field)],
    problems: &mut Vec<String>,
) {
    for (name, kind) in fields {
        let Some(v) = obj.get(*name) else {
            problems.push(format!("{}: missing field {name}", path.display()));
            continue;
        };
        let ok = match kind {
            Field::Str => v.is_string(),
            Field::OptStr => v.is_string() || v.is_null(),
            Field::Pos => v.as_u64().is_some_and(|n| n >= 1),
            Field::OptPos => v.is_null() || v.as_u64().is_some_and(|n| n >= 1),
            Field::StrList => v.as_array().is_some_and(|a| a.iter().all(Value::is_string)),
        };
        if !ok {
            problems.push(format!(
                "{}: field {name} is malformed: {v}",
                path.display()
            ));
        }
    }
    let known: BTreeSet<&str> = fields.iter().map(|(n, _)| *n).collect();
    for key in obj.keys() {
        if !known.contains(key.as_str()) {
            problems.push(format!("{}: unknown field {key}", path.display()));
        }
    }
}

fn is_code(s: &str) -> bool {
    s.strip_prefix("D-").is_some_and(|rest| {
        !rest.is_empty()
            && !rest.starts_with('-')
            && !rest.ends_with('-')
            && rest
                .chars()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '-')
    })
}

/// Every `.ldh` in `dir` is non-empty UTF-8; returns how many there are.
fn check_programs(dir: &Path, problems: &mut Vec<String>) -> usize {
    let programs = files(dir, "ldh");
    for p in &programs {
        match fs::read_to_string(p) {
            Ok(text) if text.trim().is_empty() => {
                problems.push(format!("{}: empty program", p.display()))
            }
            Ok(_) => {}
            Err(e) => problems.push(format!("{}: {e}", p.display())),
        }
    }
    programs.len()
}

/// Each `.ldh` in `dir` has a `.json` sidecar and each sidecar a program;
/// returns the sidecars' paths.
fn paired(dir: &Path, problems: &mut Vec<String>) -> Vec<PathBuf> {
    // Stems hold dots (`Class.name.2`), so they are cut as strings, not with
    // `Path::with_extension`, which would replace the last dot's tail.
    let stems = |ext: &str| -> BTreeSet<String> {
        files(dir, ext)
            .into_iter()
            .filter_map(|p| {
                let name = p.file_name()?.to_str()?;
                Some(name.strip_suffix(&format!(".{ext}"))?.to_string())
            })
            .collect()
    };
    let (programs, sidecars) = (stems("ldh"), stems("json"));
    for lone in programs.symmetric_difference(&sidecars) {
        problems.push(format!(
            "{}: a program without its sidecar, or a sidecar without its program",
            dir.join(lone).display()
        ));
    }
    sidecars
        .into_iter()
        .map(|s| dir.join(format!("{s}.json")))
        .collect()
}

#[test]
fn parse_sets_are_present_and_well_formed() {
    let mut problems = Vec::new();
    for set in ["s4", "design", "checker"] {
        let dir = root().join("parse").join(set);
        let n = check_programs(&dir, &mut problems);
        if n == 0 {
            problems.push(format!("{}: the set is empty", dir.display()));
        }
    }
    assert_no_problems("fixtures/parse", &problems);
}

#[test]
fn checker_diagnostics_are_present_and_well_formed() {
    let dir = root().join("diagnostics/checker");
    let mut problems = Vec::new();
    check_programs(&dir, &mut problems);
    let sidecars = paired(&dir, &mut problems);
    if sidecars.is_empty() {
        problems.push(format!("{}: the set is empty", dir.display()));
    }
    for path in &sidecars {
        let Some(v) = read_json(path, &mut problems) else {
            continue;
        };
        let Some(obj) = v.as_object() else {
            problems.push(format!("{}: not an object", path.display()));
            continue;
        };
        check_fields(
            path,
            obj,
            &[
                ("source", Field::Str),
                ("test", Field::Str),
                ("code", Field::OptStr),
                ("line", Field::OptPos),
                ("column", Field::OptPos),
                ("contains", Field::StrList),
                ("lacks", Field::StrList),
                ("checker_message", Field::Str),
            ],
            &mut problems,
        );
        if let Some(code) = obj.get("code").and_then(Value::as_str)
            && !is_code(code)
        {
            problems.push(format!("{}: code {code} is not a D- code", path.display()));
        }
        if obj.get("line").is_some_and(Value::is_null)
            && obj.get("column").is_some_and(|c| !c.is_null())
        {
            problems.push(format!("{}: a column without a line", path.display()));
        }
    }
    assert_no_problems("fixtures/diagnostics/checker", &problems);
}

#[test]
fn s6_diagnostics_are_present_and_well_formed() {
    let dir = root().join("diagnostics/s6");
    let mut problems = Vec::new();
    check_programs(&dir, &mut problems);
    let sidecars = paired(&dir, &mut problems);
    if sidecars.is_empty() {
        problems.push(format!("{}: the set is empty", dir.display()));
    }
    for path in &sidecars {
        let Some(v) = read_json(path, &mut problems) else {
            continue;
        };
        let Some(obj) = v.as_object() else {
            problems.push(format!("{}: not an object", path.display()));
            continue;
        };
        check_fields(
            path,
            obj,
            &[
                ("source", Field::Str),
                ("code", Field::Str),
                ("line", Field::Pos),
                ("column", Field::Pos),
                ("item", Field::Str),
                ("message", Field::Str),
                ("remedy", Field::Str),
                ("fix", Field::OptStr),
                ("checker_message", Field::OptStr),
            ],
            &mut problems,
        );
        if let Some(code) = obj.get("code").and_then(Value::as_str)
            && !is_code(code)
        {
            problems.push(format!("{}: code {code} is not a D- code", path.display()));
        }
    }
    assert_no_problems("fixtures/diagnostics/s6", &problems);
}

/// `input.json`: `ticks`, key changes `[tick, [button…]]` at rising ticks
/// below `ticks`, and pokes `[tick, [[path, raw]…]]`.
fn check_input(path: &Path, ticks: u64, problems: &mut Vec<String>) {
    let Some(v) = read_json(path, problems) else {
        return;
    };
    let bad = |what: &str| format!("{}: {what}", path.display());
    if v.get("ticks").and_then(Value::as_u64) != Some(ticks) {
        problems.push(bad("ticks differs from case.json"));
    }
    let rising = |rows: &[Value], problems: &mut Vec<String>, check: &dyn Fn(&Value) -> bool| {
        let mut last: Option<u64> = None;
        for row in rows {
            let tick = row.get(0).and_then(Value::as_u64);
            let ok = row.as_array().is_some_and(|r| r.len() == 2)
                && tick.is_some_and(|t| t < ticks && last.is_none_or(|l| t > l))
                && row.get(1).is_some_and(check);
            if !ok {
                problems.push(bad(&format!("malformed row {row}")));
            }
            last = tick;
        }
    };
    match v.get("keys").and_then(Value::as_array) {
        Some(rows) => rising(rows, problems, &|held| {
            held.as_array().is_some_and(|b| {
                b.iter()
                    .all(|k| k.as_str().is_some_and(|k| BUTTONS.contains(&k)))
            })
        }),
        None => problems.push(bad("keys is missing or not a list")),
    }
    match v.get("pokes").and_then(Value::as_array) {
        Some(rows) => rising(rows, problems, &|writes| {
            writes.as_array().is_some_and(|w| {
                !w.is_empty()
                    && w.iter().all(|p| {
                        p.as_array()
                            .is_some_and(|p| p.len() == 2 && p[0].is_string() && p[1].is_i64())
                    })
            })
        }),
        None => problems.push(bad("pokes is missing or not a list")),
    }
}

/// `trace.jsonl`: exactly `ticks` records, record k's `tick` is k (from 1).
fn check_trace(path: &Path, ticks: u64, problems: &mut Vec<String>) {
    let Ok(text) = fs::read_to_string(path) else {
        problems.push(format!("{}: missing", path.display()));
        return;
    };
    let mut n = 0;
    for (i, line) in text.lines().enumerate() {
        n += 1;
        let rec: Value = match serde_json::from_str(line) {
            Ok(v) => v,
            Err(e) => {
                problems.push(format!("{}:{}: not JSON: {e}", path.display(), i + 1));
                continue;
            }
        };
        let fields = ["scene", "vars", "actors", "pools", "rng", "camera"];
        if rec.get("tick").and_then(Value::as_u64) != Some(i as u64 + 1)
            || fields.iter().any(|f| rec.get(f).is_none())
        {
            problems.push(format!(
                "{}:{}: not record {} of trace.md's shape",
                path.display(),
                i + 1,
                i + 1
            ));
        }
    }
    if n != ticks {
        problems.push(format!(
            "{}: {n} records, case.json says {ticks}",
            path.display()
        ));
    }
}

fn check_vectors(dir: &Path, case: &Map<String, Value>, problems: &mut Vec<String>) {
    let path = dir.join("vectors.jsonl");
    let Ok(text) = fs::read_to_string(&path) else {
        problems.push(format!("{}: missing", path.display()));
        return;
    };
    let mut n = 0;
    for (i, line) in text.lines().enumerate() {
        n += 1;
        let ok = serde_json::from_str::<Value>(line)
            .ok()
            .is_some_and(|v| v.get("kind").is_some_and(Value::is_string));
        if !ok {
            problems.push(format!("{}:{}: not a vector", path.display(), i + 1));
        }
    }
    if n == 0 || case.get("count").and_then(Value::as_u64) != Some(n) {
        problems.push(format!(
            "{}: {n} vectors, case.json's count differs",
            path.display()
        ));
    }
}

#[test]
fn trace_sets_are_present_and_well_formed() {
    let dir = root().join("traces");
    let mut problems = Vec::new();
    let (mut traces, mut vectors) = (0, 0);
    for case_dir in subdirs(&dir) {
        let Some(case) = read_json(&case_dir.join("case.json"), &mut problems) else {
            continue;
        };
        let Some(case) = case.as_object() else {
            problems.push(format!(
                "{}: case.json is not an object",
                case_dir.display()
            ));
            continue;
        };
        match case.get("kind").and_then(Value::as_str) {
            Some("trace") => {
                traces += 1;
                let Some(ticks) = case.get("ticks").and_then(Value::as_u64).filter(|t| *t > 0)
                else {
                    problems.push(format!("{}: case.json has no ticks", case_dir.display()));
                    continue;
                };
                for field in ["program", "script", "command", "rom"] {
                    if !case.get(field).is_some_and(Value::is_string) {
                        problems.push(format!("{}: case.json lacks {field}", case_dir.display()));
                    }
                }
                check_input(&case_dir.join("input.json"), ticks, &mut problems);
                check_trace(&case_dir.join("trace.jsonl"), ticks, &mut problems);
                let layout = read_json(&case_dir.join("layout.json"), &mut problems);
                if layout.is_some_and(|l| !l.is_object()) {
                    problems.push(format!(
                        "{}: layout.json is not an object",
                        case_dir.display()
                    ));
                }
            }
            Some("vectors") => {
                vectors += 1;
                check_vectors(&case_dir, case, &mut problems);
            }
            other => problems.push(format!(
                "{}: case.json kind {other:?} is neither trace nor vectors",
                case_dir.display()
            )),
        }
    }
    if traces == 0 {
        problems.push(format!("{}: no trace cases", dir.display()));
    }
    if vectors == 0 {
        problems.push(format!("{}: no vector cases", dir.display()));
    }
    assert_no_problems("fixtures/traces", &problems);
}

/// The distinct `program` names of the trace cases, sorted.
fn traced_programs(problems: &mut Vec<String>) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for case_dir in subdirs(&root().join("traces")) {
        let Some(case) = read_json(&case_dir.join("case.json"), problems) else {
            continue;
        };
        if let Some(name) = case.get("program").and_then(Value::as_str) {
            names.insert(name.to_owned());
        }
    }
    names
}

/// What `ldh check` reports for one file: its syntax errors if it has any,
/// else the checker's diagnostics (crates/ldh/src/check.rs does the same).
fn check_diagnostics(path: &Path) -> Result<Vec<String>, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let name = path.display().to_string();
    let parse = ldh_syntax::check(&name, &text);
    let found = if parse.errors().is_empty() {
        let parses = [parse];
        ldh_check::check(&parses).diagnostics
    } else {
        parse.errors().to_vec()
    };
    Ok(found
        .iter()
        .map(|d| {
            let (line, col) = (d.primary.line, d.primary.col);
            format!("{name}:{line}:{col}: {}: {}", d.code.name(), d.message)
        })
        .collect())
}

/// Every program a trace case names has its source in `fixtures/programs/`,
/// every source there is named by a case, and each checks clean: no error,
/// warning or lint (fixtures/README.md ▸ programs/).
#[test]
fn every_traced_program_has_a_source_that_checks_clean() {
    let mut problems = Vec::new();
    let dir = root().join("programs");
    let named = traced_programs(&mut problems);
    if named.is_empty() {
        problems.push("fixtures/traces: no case names a program".into());
    }
    let present: BTreeSet<String> = files(&dir, "ldh")
        .iter()
        .filter_map(|p| p.file_stem().and_then(|s| s.to_str()).map(str::to_owned))
        .collect();
    for name in named.difference(&present) {
        problems.push(format!("{}: no {name}.ldh", dir.display()));
    }
    for name in present.difference(&named) {
        problems.push(format!(
            "{}: {name}.ldh is named by no trace case",
            dir.display()
        ));
    }
    for name in named.intersection(&present) {
        match check_diagnostics(&dir.join(format!("{name}.ldh"))) {
            Ok(found) => problems.extend(found),
            Err(e) => problems.push(e),
        }
    }
    assert_no_problems("fixtures/programs", &problems);
}

/// `MANIFEST.json`, which the extractor writes, agrees with what is on disk,
/// so the counts the README points to cannot drift from the fixtures.
#[test]
fn manifest_matches_the_fixtures() {
    let mut problems = Vec::new();
    let Some(manifest) = read_json(&root().join("MANIFEST.json"), &mut problems) else {
        assert_no_problems("fixtures/MANIFEST.json", &problems);
        return;
    };
    let mut expect =
        |pointer: &str, actual: usize| match manifest.pointer(pointer).and_then(Value::as_u64) {
            None => problems.push(format!("MANIFEST.json: no count at {pointer}")),
            Some(n) if n != actual as u64 => problems.push(format!(
                "MANIFEST.json: {pointer} is {n}, the fixtures hold {actual}"
            )),
            Some(_) => {}
        };
    for set in ["s4", "design", "checker"] {
        expect(
            &format!("/parse/{set}"),
            files(&root().join("parse").join(set), "ldh").len(),
        );
    }
    for (count, dir, ext) in [
        ("programs", "band", "ldh"),
        ("pixels", "band/art", "pixels"),
        ("png", "band/art", "png"),
    ] {
        expect(
            &format!("/band/{count}"),
            files(&root().join(dir), ext).len(),
        );
    }
    for set in ["checker", "s6"] {
        let dir = root().join("diagnostics").join(set);
        expect(
            &format!("/diagnostics/{set}/cases"),
            files(&dir, "json").len(),
        );
    }
    let cases: Vec<PathBuf> = subdirs(&root().join("traces"))
        .into_iter()
        .filter(|d| d.join("trace.jsonl").is_file())
        .collect();
    for case in &cases {
        let name = case.file_name().and_then(|n| n.to_str()).unwrap_or("");
        let lines = fs::read_to_string(case.join("trace.jsonl"))
            .map(|t| t.lines().count())
            .unwrap_or(0);
        expect(&format!("/traces/cases/{name}/ticks"), lines);
    }
    let vectors = fs::read_to_string(root().join("traces/numeric/vectors.jsonl"))
        .map(|t| t.lines().count())
        .unwrap_or(0);
    expect("/traces/numeric/vectors", vectors);
    let listed = manifest
        .pointer("/traces/cases")
        .and_then(Value::as_object)
        .map_or(0, Map::len);
    if listed != cases.len() {
        problems.push(format!(
            "MANIFEST.json: lists {listed} trace cases, the fixtures hold {}",
            cases.len()
        ));
    }
    assert_no_problems("fixtures/MANIFEST.json", &problems);
}
