//! D-FINALLY-EFFECT (04 §3 ▸ Lifecycle, 04 §4 ▸ `finally`; rulings ▸
//! Fifty-first round 4, question 365 (a)): a `finally` body is a proc body
//! that may only write, so it may not `goto`, `emit`, `spawn` or `kill`,
//! written in it or reached through a callable it calls, and may not wait.

use ldh_diag::Diagnostic;

fn checked(src: &str) -> Vec<Diagnostic> {
    let p = ldh_syntax::check("t.ldh", src);
    assert!(p.errors().is_empty(), "{src}\n{:?}", p.errors());
    ldh_check::check(&[p]).diagnostics
}

/// Each diagnostic as `CODE :line message | remedy`.
fn all(src: &str) -> Vec<String> {
    checked(src)
        .iter()
        .map(|d| {
            format!(
                "{} :{} {} | {}",
                d.code.name(),
                d.primary.line,
                d.message,
                d.remedy.as_deref().unwrap_or("")
            )
        })
        .collect()
}

/// A program whose scene `S` runs a race whose `finally` holds `body`
/// (lines 1 to 6 declare; the race's `finally` body starts at line 15).
fn race(decls: &str, body: &str) -> String {
    format!(
        "var spare: u8 = 0\nactor Ball 8x8 {{\n  vx: i8 = 0\n}}\nvar hits: u8 = 0\nscene T {{\n  yield\n}}\n{decls}scene S {{\n  race {{\n    wait 1\n  }} with {{\n    wait 2\n  }} finally {{\n{body}\n  }}\n  loop {{ yield }}\n}}\nstart S\n"
    )
}

#[test]
fn each_effect_written_in_a_finally_is_refused() {
    for (stmt, effect) in [
        ("    goto T", "goto"),
        ("    emit ping", "emit"),
        ("    spawn Ball()", "spawn"),
        ("    kill", "kill"),
    ] {
        assert_eq!(
            all(&race("", stmt)),
            [format!(
                "D-FINALLY-EFFECT :15 finally block calls {effect} | finally may only write; move the {effect} after the race"
            )],
            "{stmt}"
        );
    }
}

#[test]
fn an_effect_nested_in_a_finally_is_refused() {
    assert_eq!(
        all(&race(
            "",
            "    if hits > 0 {\n      if hits > 1 {\n        kill\n      }\n    }"
        )),
        [
            "D-FINALLY-EFFECT :17 finally block calls kill | finally may only write; move the kill after the race"
        ]
    );
}

#[test]
fn a_wait_in_a_finally_is_refused() {
    for (stmt, effect) in [("    wait 3", "wait"), ("    yield", "yield")] {
        assert_eq!(
            all(&race("", stmt)),
            [format!(
                "D-FINALLY-EFFECT :15 finally block calls {effect} | finally may only write; move the {effect} after the race"
            )],
            "{stmt}"
        );
    }
}

#[test]
fn a_finally_calling_a_proc_that_kills_is_refused_naming_the_proc_and_its_statement() {
    assert_eq!(
        all(&race("proc die() {\n  hits = 0\n  kill\n}\n", "    die()")),
        [
            "D-FINALLY-EFFECT :19 finally block calls die(), which reaches kill in die at :11 | finally may only write; move the call to die() after the race"
        ]
    );
}

#[test]
fn a_finally_reaching_an_effect_through_two_calls_names_the_innermost_statement() {
    assert_eq!(
        all(&race(
            "proc relay() {\n  emit ping\n}\nproc outer() -> u8 {\n  relay()\n  return 1\n}\n",
            "    hits = outer()"
        )),
        [
            "D-FINALLY-EFFECT :22 finally block calls outer(), which reaches emit ping in relay at :10 | finally may only write; move the call to outer() after the race"
        ]
    );
}

#[test]
fn a_finally_calling_a_proc_that_spawns_or_leaves_is_refused() {
    let got = all(&race("proc more() {\n  spawn Ball()\n}\n", "    more()"));
    assert_eq!(
        got,
        [
            "D-FINALLY-EFFECT :18 finally block calls more(), which reaches spawn Ball() in more at :10 | finally may only write; move the call to more() after the race"
        ]
    );
    let got = all(&race("proc leave() {\n  goto T\n}\n", "    leave()"));
    assert_eq!(
        got,
        [
            "D-FINALLY-EFFECT :18 finally block calls leave(), which reaches goto T in leave at :10 | finally may only write; move the call to leave() after the race"
        ]
    );
}

#[test]
fn a_finally_awaiting_a_task_is_refused() {
    assert_eq!(
        all(&race("task pause() {\n  wait 1\n}\n", "    await pause()")),
        [
            "D-FINALLY-EFFECT :18 finally block calls await pause() | finally may only write; move the await pause() after the race"
        ]
    );
}

#[test]
fn a_par_finally_names_the_par_in_its_remedy() {
    let src = "scene S {\n  par {\n    wait 1\n  } with {\n    wait 2\n  } finally {\n    kill\n  }\n  loop { yield }\n}\nstart S\n";
    assert_eq!(
        all(src),
        [
            "D-FINALLY-EFFECT :7 finally block calls kill | finally may only write; move the kill after the par"
        ]
    );
}

#[test]
fn a_finally_that_only_writes_or_calls_writers_checks_clean() {
    let src = race(
        "proc tidy() {\n  hits = 0\n  play_done()\n}\nproc play_done() {\n  hits = 1\n}\nfn twice(x: u8) -> u8 {\n  return x * 2\n}\n",
        "    tidy()\n    hits = twice(hits)",
    );
    assert_eq!(all(&src), Vec::<String>::new());
}

#[test]
fn an_effect_in_a_branch_or_after_the_statement_is_not_the_finallys() {
    let src = "var spare: u8 = 0\nscene T {\n  yield\n}\nproc die() {\n  kill\n}\nscene S {\n  race {\n    wait 1\n    emit ping\n    die()\n  } with {\n    wait 2\n    goto T\n  } finally {\n  }\n  die()\n  loop { yield }\n}\nstart S\n";
    assert_eq!(all(src), Vec::<String>::new());
}
