//! Games in memory, and `ldh fix` run on them.

use ldh_check::SourceFile;
use ldh_fix::{FixOptions, FixReport};
use ldh_interp::{Interp, RunOptions};
use std::collections::BTreeMap;

/// One source called `name`, holding `text`.
pub fn file(name: &str, text: &str) -> SourceFile {
    SourceFile {
        name: name.to_owned(),
        text: text.to_owned(),
    }
}

/// The fixes of the one-file game `a.ldh`, with `options`.
pub fn fix_one(text: &str, options: &FixOptions) -> FixReport {
    ldh_fix::fix(&[file("a.ldh", text)], options).expect("the target settles")
}

/// The text of the report's file `name` after the fixes.
pub fn after<'a>(report: &'a FixReport, name: &str) -> &'a str {
    &report
        .files
        .iter()
        .find(|f| f.name == name)
        .expect("a file of the game")
        .after
}

/// The one-file game `text` after `ldh fix` (no `--all`), asserting that
/// a fix of `code` was made and that the fixed game checks with no error
/// and no diagnostic of `code` left.
pub fn fixed_clean(code: ldh_diag::Code, text: &str) -> String {
    let r = fix_one(text, &FixOptions::default());
    assert!(
        r.applied.iter().any(|c| c.code == code),
        "no {} fix made; applied {:?}, skipped {:?}",
        code.name(),
        r.applied,
        r.skipped
    );
    let fixed = after(&r, "a.ldh").to_owned();
    let checked = ldh_interp::check_game(
        &[file("a.ldh", &fixed)],
        &ldh_check::CheckOptions::default(),
    )
    .expect("the target settles");
    let left: Vec<String> = checked
        .diagnostics
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error || d.code == code)
        .map(|d| format!("{} {}", d.code.name(), d.message))
        .collect();
    assert!(left.is_empty(), "after the fix:\n{fixed}\nleft: {left:?}");
    fixed
}

/// The changes of `code` that `ldh fix` (no `--all`) takes up in the
/// one-file game `text`, made or skipped, asserting the game reports
/// `code`: none, for a site the code leaves to the author.
pub fn fixes_of(code: ldh_diag::Code, text: &str) -> usize {
    let checked =
        ldh_interp::check_game(&[file("a.ldh", text)], &ldh_check::CheckOptions::default())
            .expect("the target settles");
    assert!(
        checked.diagnostics.iter().any(|d| d.code == code),
        "{} is not reported: {:?}",
        code.name(),
        checked
            .diagnostics
            .iter()
            .map(|d| d.code.name())
            .collect::<Vec<_>>()
    );
    let r = fix_one(text, &FixOptions::default());
    let made = r.applied.iter().filter(|c| c.code == code).count();
    made + r.skipped.iter().filter(|s| s.change.code == code).count()
}

/// The `--all` options.
pub fn all() -> FixOptions {
    FixOptions {
        all: true,
        ..FixOptions::default()
    }
}

/// The vars of the one-file game `text` after `ticks` ticks, or the run's
/// error.
pub fn vars(text: &str, ticks: u32) -> Result<BTreeMap<String, i64>, String> {
    let game = ldh_check::parse_game(&[file("a.ldh", text)], &ldh_check::CheckOptions::default())
        .expect("the target settles");
    let check = game.check();
    let checked = check.checked.expect("it parses");
    let mut i = Interp::start(&checked, &RunOptions::default()).map_err(|e| format!("{e:?}"))?;
    for _ in 0..ticks {
        i.tick(&[]).map_err(|e| format!("{e:?}"))?;
    }
    Ok(i.record().vars)
}

/// The one-file game `text` after `ldh fix --all`, asserting that `code`
/// carries a suggestion that plain `ldh fix` leaves and `--all` applies,
/// and that the game then checks and lints with no error and no `code`
/// left (diagnostics audit ▸ Part 1, Fix = add suggestion).
pub fn suggested(code: ldh_diag::Code, text: &str) -> String {
    suggested_then(code, text, None)
}

/// [`suggested`], where the audit says the edit leads to `next`: the
/// fixed game reports `next` and no other error.
pub fn suggested_then(code: ldh_diag::Code, text: &str, next: Option<ldh_diag::Code>) -> String {
    let only = FixOptions {
        only: vec![code],
        ..FixOptions::default()
    };
    let plain = fix_one(text, &only);
    assert!(
        plain.applied.is_empty() && plain.suggestions_left > 0,
        "plain ldh fix --only {} applied {:?} and left {} suggestions",
        code.name(),
        plain.applied,
        plain.suggestions_left
    );
    let r = fix_one(
        text,
        &FixOptions {
            only: vec![code],
            all: true,
            ..FixOptions::default()
        },
    );
    assert!(
        r.applied
            .iter()
            .any(|c| c.code == code && c.kind == ldh_fix::Kind::Suggestion),
        "no {} suggestion applied; applied {:?}, skipped {:?}",
        code.name(),
        r.applied,
        r.skipped
    );
    let fixed = after(&r, "a.ldh").to_owned();
    let sources = [file("a.ldh", &fixed)];
    let checked = ldh_interp::check_game(&sources, &ldh_check::CheckOptions::default())
        .expect("the target settles");
    let mut left: Vec<(ldh_diag::Code, String)> = checked
        .diagnostics
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error || d.code == code)
        .map(|d| (d.code, d.message.clone()))
        .collect();
    if left.is_empty() {
        let lints = ldh_lint::lint_sources(
            &sources,
            None,
            &ldh_lint::LintOptions {
                only: if ldh_lint::is_lint(code) {
                    vec![code]
                } else {
                    vec![]
                },
                ..ldh_lint::LintOptions::default()
            },
        )
        .expect("the target settles");
        left.extend(
            lints
                .diagnostics
                .iter()
                .filter(|d| d.code == code)
                .map(|d| (d.code, d.message.clone())),
        );
    }
    match next {
        None => assert!(left.is_empty(), "after --all:\n{fixed}\nleft: {left:?}"),
        Some(n) => assert!(
            !left.is_empty() && left.iter().all(|(c, _)| *c == n),
            "after --all:\n{fixed}\nwanted only {}, left: {left:?}",
            n.name()
        ),
    }
    fixed
}

/// How many edits the diagnostics of `code` in the one-file game `text`
/// suggest, asserting that the check or the lints report `code`: 0 for a
/// site the suggestion leaves alone.
pub fn suggestions_of(code: ldh_diag::Code, text: &str) -> usize {
    let sources = [file("a.ldh", text)];
    let mut diags = ldh_interp::check_game(&sources, &ldh_check::CheckOptions::default())
        .expect("the target settles")
        .diagnostics;
    if ldh_lint::is_lint(code) {
        diags = ldh_lint::lint_sources(
            &sources,
            None,
            &ldh_lint::LintOptions {
                only: vec![code],
                ..ldh_lint::LintOptions::default()
            },
        )
        .expect("the target settles")
        .diagnostics;
    }
    let of: Vec<_> = diags.iter().filter(|d| d.code == code).collect();
    assert!(
        !of.is_empty(),
        "{} is not reported: {:?}",
        code.name(),
        diags.iter().map(|d| d.code.name()).collect::<Vec<_>>()
    );
    of.iter().map(|d| d.suggestions.len()).sum()
}
