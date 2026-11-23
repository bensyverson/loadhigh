//! Every example is a test (07 ▸ Documentation layers, rule 1): each code
//! block of every topic, recipe and code page is checked through ldh-syntax
//! and ldh-check. A topic or recipe example gives no errors; a code page's
//! failing program gives exactly its code, at its stated position when it
//! states one, and its fixed program gives no errors.
//!
//! These live here rather than in `crates/ldh`'s tests: ldh-check is a
//! dev-dependency, so the help crate stays free of the checker while the
//! texts and their check sit side by side. ldh-interp is one too, for the
//! constants `ldh check` evaluates once the checker accepts a program
//! (D-LET-FAULTS); running each example's stated ticks waits for it.

use crate::common;

use ldh_diag::{Diagnostic, Severity};
use ldh_help::{Doc, Example, Page, Role};

/// The diagnostics `ldh check` gives one example: its syntax errors if it
/// has any, else the checker's, and with no error among them, the
/// constants that cannot be computed (crates/ldh's check.rs).
fn diagnostics(name: &str, source: &str) -> Vec<Diagnostic> {
    let parse = ldh_syntax::check(name, source);
    if !parse.errors().is_empty() {
        return parse.errors().to_vec();
    }
    let parses = [parse];
    let checked = ldh_check::check(&parses);
    let mut ds = checked.diagnostics.clone();
    // The whole game's warnings, which the game check adds (W-KIND-NEVER-SPAWNED).
    ds.extend(ldh_check::game_warnings(&checked));
    if !ds.iter().any(|d| d.severity == Severity::Error) {
        ds.extend(ldh_interp::constant_faults(&checked));
    }
    ds
}

fn describe(ds: &[Diagnostic]) -> String {
    let all: Vec<String> = ds
        .iter()
        .map(|d| {
            let (line, col, code) = (d.primary.line, d.primary.col, d.code.name());
            format!("{line}:{col}: {code}: {}", d.message)
        })
        .collect();
    all.join("; ")
}

fn errors(ds: &[Diagnostic]) -> Vec<Diagnostic> {
    ds.iter()
        .filter(|d| d.severity == Severity::Error)
        .cloned()
        .collect()
}

/// The problems with one clean example of `doc`, which `what` names.
fn judge_clean(what: &str, doc: &Doc, problems: &mut Vec<String>) {
    if doc.examples.is_empty() {
        problems.push(format!("{what} {}: no example", doc.name));
    }
    for (i, ex) in doc.examples.iter().enumerate() {
        if ex.role != Role::Clean {
            problems.push(format!("{what} {} example {i}: {:?}", doc.name, ex.role));
        }
        let errs = errors(&diagnostics(doc.name, ex.source));
        if !errs.is_empty() {
            let d = describe(&errs);
            problems.push(format!("{what} {} example {i}: {d}", doc.name));
        }
    }
}

#[test]
fn every_topic_example_checks_with_no_errors() {
    let mut problems = Vec::new();
    let topics = common::topics();
    assert_eq!(topics.len(), 17, "07's topics but exit-codes");
    for doc in &topics {
        judge_clean("topic", doc, &mut problems);
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn every_recipe_example_checks_with_no_errors() {
    let mut problems = Vec::new();
    let recipes = common::recipes();
    assert!(recipes.len() >= 20, "the starting recipes");
    for doc in &recipes {
        judge_clean("recipe", doc, &mut problems);
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

fn judge_failing(name: &str, ex: &Example, problems: &mut Vec<String>) {
    let Role::Failing { line, col } = ex.role else {
        unreachable!("a failing example");
    };
    let ds = diagnostics(name, ex.source);
    let all_its_code = !ds.is_empty() && ds.iter().all(|d| d.code.name() == name);
    let at = ds.iter().any(|d| {
        line.is_none_or(|l| d.primary.line == l) && col.is_none_or(|c| d.primary.col == c)
    });
    if !all_its_code || !at {
        let got = describe(&ds);
        problems.push(format!(
            "{name}: want only {name} at {line:?}:{col:?}, got {got}"
        ));
    }
}

#[test]
fn every_code_page_example_gives_its_code_or_checks_clean() {
    let mut problems = Vec::new();
    let mut with_examples = 0;
    for page in common::code_pages() {
        let name = page.code.name();
        if page.examples.is_empty() {
            continue;
        }
        with_examples += 1;
        let roles: Vec<&str> = page
            .examples
            .iter()
            .map(|e| match e.role {
                Role::Failing { .. } => "failing",
                Role::Fixed => "fixed",
                Role::Clean => "clean",
            })
            .collect();
        if roles != ["failing", "fixed"] {
            problems.push(format!(
                "{name}: examples are {roles:?}, want failing then fixed"
            ));
        }
        for ex in &page.examples {
            match ex.role {
                Role::Failing { .. } => judge_failing(name, ex, &mut problems),
                _ => {
                    let errs = errors(&diagnostics(name, ex.source));
                    if !errs.is_empty() {
                        problems.push(format!("{name} fixed: {}", describe(&errs)));
                    }
                }
            }
        }
    }
    assert_eq!(with_examples, 85, "the code pages with written examples");
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// What `ldh check` says of every program that uses `std.bigsprite`: the
/// checker cannot type `tile_at` and `settile` through the module's bare
/// `map` parameter in `mend`, though the same source inlined into a
/// program with one tileset checks clean. Exact, so fixing the checker
/// fails this test and the allowance goes.
const BIGSPRITE_GAPS: &str = "83:44: D-CHECKER-GAP: the checker cannot type this yet: the result of tile_at; 83:44: D-CHECKER-GAP: the checker cannot type this yet: no type for parameter tile of settile";

#[test]
fn every_std_module_example_checks_with_no_errors() {
    let mut problems = Vec::new();
    for m in ldh_std::Module::ALL {
        let Ok(Page::StdModule(p)) = ldh_help::help(&["std", m.name()]) else {
            panic!("ldh help std {}", m.name());
        };
        let got = describe(&errors(&diagnostics(m.name(), p.example.source)));
        let want = if m == ldh_std::Module::Bigsprite {
            BIGSPRITE_GAPS
        } else {
            ""
        };
        if got != want {
            problems.push(format!("std {}: want [{want}], got [{got}]", m.name()));
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}
