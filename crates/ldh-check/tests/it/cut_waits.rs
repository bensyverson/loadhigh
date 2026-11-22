//! D-CUT-BODY-WAITS (04 §7 ▸ `cut`; review rv221 F1 and F2): a cut's body
//! runs between ticks as its trail's proc body, which never waits, so a
//! statement written in one that waits is refused at the statement. Every
//! form: a `wait`, `yield`, every `await`, a nested `cut`, and a `race`
//! or `par` — one holding no wait at all included, since a race or par
//! runs on the tick's walk and cannot run between ticks there (review
//! rv228 F1; review rv231 F2 gives that case its own wording). `text` in
//! a variable font stays D-VARIABLE-FONT-NO-WAIT's (effects/fontwait.rs),
//! and a `goto` and a `return` are legal in a body. The counts here pin
//! one report a statement; the guard itself is structural — the pass
//! walks each node once and is the only one that gives the code, so it
//! cannot report twice at one spot (verified by mutation: a doubled push
//! is masked by the checker's final dedup, project/gotchas.md ▸ the
//! checker's final dedup, so no count could catch it).

/// A `cut` whose body holds `form`, written in the scene's own trail;
/// `form` is line 7.
fn trail(form: &str) -> String {
    format!(
        "var m: u8 = 0\ntask t() {{\n  wait 1\n}}\nscene S {{\n  cut {{\n    {form}\n  }}\n  await t()\n  loop {{ yield }}\n}}\n"
    )
}

fn parse_ok(src: &str) -> ldh_syntax::Parse {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    parse
}

/// Every diagnostic as `CODE :line message | remedy`.
fn report(src: &str) -> Vec<String> {
    ldh_check::check(&[parse_ok(src)])
        .diagnostics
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

/// The D-CUT-BODY-WAITS diagnostics of `src`, as `:line message`.
fn waits(src: &str) -> Vec<String> {
    ldh_check::check(&[parse_ok(src)])
        .diagnostics
        .iter()
        .filter(|d| d.code.name() == "D-CUT-BODY-WAITS")
        .map(|d| format!(":{} {}", d.primary.line, d.message))
        .collect()
}

#[test]
fn each_waiting_form_written_in_a_trails_cut_body_is_refused_once() {
    for form in ["wait 1", "yield", "await t()", "cut { m += 1 }"] {
        let src = trail(form);
        let got = waits(&src);
        assert_eq!(
            got,
            [format!(
                ":7 {} in the cut body in scene S waits, and a cut body is a proc body, which never waits",
                head(form)
            )],
            "{form}:\n{:?}",
            report(&src)
        );
    }
}

/// A statement's text up to its first block or line break, as the message
/// names it.
fn head(text: &str) -> String {
    let cut = text.find(['{', '\n']).unwrap_or(text.len());
    text[..cut].trim().to_owned()
}

/// A `race` whose only wait is in its `finally` holds no branch wait: a
/// wait in a finally is D-FINALLY-EFFECT's, so the race itself takes the
/// between-ticks wording (review rv231 F2).
#[test]
fn a_race_whose_wait_is_only_in_its_finally_takes_the_between_ticks_wording() {
    let src = trail("race { m = 1 } with { m = 2 } finally { wait 1 }");
    let got = waits(&src);
    assert_eq!(got.len(), 2, "{:?}", report(&src));
    assert!(
        got[0].ends_with(
            "cannot run between ticks: a race or par runs on the tick's walk, and a cut body runs between ticks"
        ),
        "{got:?}"
    );
}

/// A `par` holding no wait is no wait at all, and is still refused: a race
/// or par runs on the tick's walk and a cut body runs between ticks
/// (review rv228 F1), so 08 gives it a wording that names that cause
/// rather than a wait (review rv231 F2).
#[test]
fn a_par_that_holds_no_wait_is_refused_with_the_between_ticks_wording() {
    let src = trail("par { m = 1 } with { m = 2 }");
    assert_eq!(
        waits(&src),
        [":7 par in the cut body in scene S cannot run between ticks: a race or par runs on the tick's walk, and a cut body runs between ticks".to_owned()],
        "{:?}",
        report(&src)
    );
}

#[test]
fn the_diagnostic_carries_the_remedy_and_the_item() {
    let d = &ldh_check::check(&[parse_ok(&trail("wait 1"))]).diagnostics;
    assert_eq!(d.len(), 1, "{d:#?}");
    assert_eq!(d[0].code.name(), "D-CUT-BODY-WAITS");
    assert_eq!(
        d[0].remedy.as_deref(),
        Some("move it out of the cut body: write it after the cut, where its trail resumes")
    );
    assert_eq!(d[0].item.as_deref(), Some("scene S"));
}

#[test]
fn a_race_or_par_written_in_a_trails_cut_body_is_refused_with_its_branches_waits() {
    for form in [
        "race { wait 2 } with { wait 3 }",
        "par { wait 2 } with { wait 3 }",
    ] {
        let src = trail(form);
        // The statement and each branch's wait: three statements that wait
        // in the body, each its own cause. The race or par holds waits, so
        // it takes the first wording (review rv231 F2).
        let got = waits(&src);
        assert_eq!(got.len(), 3, "{form}:\n{:?}", report(&src));
        assert_eq!(
            got[0],
            format!(
                ":7 {} in the cut body in scene S waits, and a cut body is a proc body, which never waits",
                head(form)
            ),
            "{form}: {got:?}"
        );
    }
}

/// The walk descends into expressions: an `await` whose value is bound in
/// the body is refused at the `await` itself.
#[test]
fn an_await_whose_value_is_bound_in_the_body_is_refused_at_the_await() {
    let src = "var v: u8 = 0\ntask t() -> u8 {\n  wait 1\n  return 2\n}\nscene S {\n  cut {\n    let a = await t()\n  }\n  loop { yield }\n}\n";
    let got = waits(src);
    assert_eq!(
        got,
        [":8 await t() in the cut body in scene S waits, and a cut body is a proc body, which never waits".to_owned()],
        "{:?}",
        report(src)
    );
}

/// Review rv221 F1's probe shape: the body waits inside a task, reached
/// through the task doorway.
#[test]
fn a_cut_body_that_waits_in_a_task_is_refused() {
    let src = "var n: u8 = 0\ntask body() {\n  cut fade 2 {\n    n = 1\n    wait 1\n    n = 2\n  }\n}\nscene S {\n  await body()\n  loop { yield }\n}\n";
    let got = waits(src);
    assert_eq!(
        got,
        [":5 wait 1 in the cut body in task body waits, and a cut body is a proc body, which never waits".to_owned()],
        "{:?}",
        report(src)
    );
}

/// Review rv221 F2's probe shape: a `cut` nested in a cut body.
#[test]
fn a_nested_cut_in_a_trails_cut_body_is_refused() {
    let src = "var n: u8 = 0\nscene S {\n  cut {\n    cut { n = 2 }\n  }\n  loop { yield }\n}\n";
    let got = waits(src);
    assert_eq!(
        got,
        [":4 cut in the cut body in scene S waits, and a cut body is a proc body, which never waits".to_owned()],
        "{:?}",
        report(src)
    );
}

/// The walk reaches a handler's bodies, an owner member and not a block.
#[test]
fn a_cut_body_that_waits_in_a_handler_is_refused() {
    let src = "var m: u8 = 0\nactor A 8x8 {\n  on press a {\n    cut {\n      wait 1\n    }\n  }\n}\nscene S {\n  spawn A\n  loop { yield }\n}\n";
    let got = waits(src);
    assert_eq!(
        got,
        [":5 wait 1 in the cut body in actor A waits, and a cut body is a proc body, which never waits".to_owned()],
        "{:?}",
        report(src)
    );
}

// ---- the legal neighbors ---------------------------------------------------------

#[test]
fn a_body_that_does_not_wait_checks_clean() {
    let src = "var m: u8 = 0\nscene S {\n  cut fade 2 {\n    m += 1\n    if m > 1 {\n      m = 0\n    }\n  }\n  wait 2\n  loop { yield }\n}\n";
    assert_eq!(report(src), Vec::<String>::new());
}

/// A wait written after the cut, in the trail, is the trail's own.
#[test]
fn a_wait_after_the_cut_is_legal() {
    let src = "var m: u8 = 0\nscene S {\n  cut {\n    m += 1\n  }\n  wait 1\n  loop { yield }\n}\n";
    assert_eq!(report(src), Vec::<String>::new());
}

/// A `goto` and a `return` are legal in a body (04 §7 ▸ A `goto` in a cut
/// body; Errata 406: "a `return` in the body leaving only the body").
#[test]
fn a_goto_and_a_return_in_a_cut_body_are_legal() {
    for src in [
        "var m: u8 = 0\nscene S {\n  cut {\n    goto T\n  }\n  loop { yield }\n}\nscene T {\n  loop { yield }\n}\n",
        "var n: u8 = 0\ntask t() {\n  cut {\n    n = 1\n    return\n  }\n}\nscene S {\n  await t()\n  loop { yield }\n}\n",
    ] {
        assert_eq!(report(src), Vec::<String>::new());
    }
}

const FONT: &str = "font talk variable from \"assets/fonts/talk.yaff\"\nfont big fixed from \"assets/fonts/big.yaff\"\n";

/// `text` in a variable font in a cut body is D-VARIABLE-FONT-NO-WAIT's
/// alone (effects/fontwait.rs), not this code's.
#[test]
fn a_variable_font_text_in_a_cut_body_stays_variable_font_no_waits() {
    let src = format!(
        "{FONT}scene S {{\n  cut {{\n    text \"a\" at (0, 0) font talk\n  }}\n  loop {{ yield }}\n}}\n"
    );
    let got = report(&src);
    assert_eq!(
        got,
        ["D-VARIABLE-FONT-NO-WAIT :5 text \"a\" in the cut body in scene S draws in variable font talk, which waits, and a cut body is a proc body, which never waits | draw the text in a fixed font, or move it out of the cut body: write it after the cut, where its trail resumes".to_owned()],
        "{got:?}"
    );
}
