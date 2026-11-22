//! Review rv231's probes of D-VARIABLE-FONT-NO-WAIT's contexts and remedies
//! (85d97f3c, leaf `P3NNI4`) and D-CUT-BODY-WAITS' second wording
//! (465b57f0): a remedy is one its author can follow where it is offered,
//! and a diagnostic names the innermost construct that refuses the edit.
//!
//! F1 (MED): the context is the innermost enclosing construct that refuses
//! a wait — a cut body, a finally, a `fn`, a `proc` — found by walking out
//! from the text, not by the body's kind alone; and a proc→task fix is
//! offered only where every call of the proc stands somewhere an `await`
//! is legal, else the remedy alone, one every call site can follow.
//! F2 (MED): D-CUT-BODY-WAITS' second wording names the real cause — a
//! race or par runs on the tick's walk, and a cut body runs between ticks
//! — and the first wording stays for a statement that waits.

const FONT: &str = "font talk variable from \"assets/fonts/talk.yaff\"\nfont big fixed from \"assets/fonts/big.yaff\"\n";

fn diags(src: &str) -> Vec<ldh_diag::Diagnostic> {
    diags_full(&format!("{FONT}{src}"))
}

fn diags_full(src: &str) -> Vec<ldh_diag::Diagnostic> {
    let parses = [ldh_syntax::check("t.ldh", src)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    ldh_check::check(&parses).diagnostics
}

fn report(src: &str) -> Vec<String> {
    diags(src)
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

fn code_names(src: &str) -> Vec<String> {
    diags(src)
        .iter()
        .map(|d| d.code.name().to_owned())
        .collect()
}

/// The one D-VARIABLE-FONT-NO-WAIT of `src`.
#[track_caller]
fn no_wait(src: &str) -> ldh_diag::Diagnostic {
    let mut got: Vec<_> = diags(src)
        .into_iter()
        .filter(|d| d.code.name() == "D-VARIABLE-FONT-NO-WAIT")
        .collect();
    assert_eq!(got.len(), 1, "{:?}", report(src));
    got.remove(0)
}

// ---- F1: a proc's calls decide its remedy --------------------------------

/// A proc whose only call is in a `finally`: making it a task and awaiting
/// it there is D-FINALLY-EFFECT, so the remedy is the fixed font or a move
/// of the call out of the finally, and no fix is offered.
#[test]
fn f1_a_proc_called_only_from_a_finally_gets_a_remedy_its_caller_can_follow() {
    let src = "proc show_end() {\n  text \"Game over\" at (0, 0) font talk\n}\nscene S {\n  race {\n    wait 40\n  } with {\n    wait press a\n  } finally {\n    show_end()\n  }\n}\n";
    let d = no_wait(src);
    assert_eq!(
        d.message,
        "text \"Game over\" in proc show_end draws in variable font talk, which waits, and a proc cannot wait"
    );
    assert_eq!(
        d.remedy.as_deref(),
        Some(
            "draw the text in a fixed font, or move the call out of the finally, then make show_end a task and await it"
        )
    );
    assert!(d.fixes.is_empty(), "{:?}", d.fixes);
    // Half one: the fixed font.
    let fixed = src.replace("font talk", "font big");
    // Half two: the call moves out of the finally, after the race, and the
    // proc becomes a task awaited there.
    let moved = "var m: u8 = 0\ntask show_end() {\n  text \"Game over\" at (0, 0) font talk\n}\nscene S {\n  race {\n    wait 40\n  } with {\n    wait press a\n  } finally {\n    m = 1\n  }\n  await show_end()\n}\n";
    for edited in [fixed, moved.to_owned()] {
        assert_eq!(
            code_names(&edited),
            Vec::<String>::new(),
            "{edited}\n{:?}",
            report(&edited)
        );
    }
}

/// The same with the only call in a cut body: the `await` is
/// D-CUT-BODY-WAITS.
#[test]
fn f1_a_proc_called_only_from_a_cut_body_gets_a_remedy_its_caller_can_follow() {
    let src = "var m: u8 = 0\nproc show_end() {\n  text \"Game over\" at (0, 0) font talk\n}\nscene S {\n  cut {\n    show_end()\n  }\n  loop { yield }\n}\n";
    let d = no_wait(src);
    assert_eq!(
        d.remedy.as_deref(),
        Some(
            "draw the text in a fixed font, or move the call out of the cut body, then make show_end a task and await it"
        )
    );
    assert!(d.fixes.is_empty(), "{:?}", d.fixes);
    let fixed = src.replace("font talk", "font big");
    // Half two: the call moves after the cut, where its trail resumes, and
    // the proc becomes a task awaited there.
    let moved = "var m: u8 = 0\ntask show_end() {\n  text \"Game over\" at (0, 0) font talk\n}\nscene S {\n  cut {\n    m = 1\n  }\n  await show_end()\n  loop { yield }\n}\n";
    for edited in [fixed, moved.to_owned()] {
        assert_eq!(
            code_names(&edited),
            Vec::<String>::new(),
            "{edited}\n{:?}",
            report(&edited)
        );
    }
}

/// A proc called from both: the remedy names both places its call must
/// leave.
#[test]
fn f1_a_proc_called_from_a_finally_and_a_cut_body_names_both() {
    let src = "var m: u8 = 0\nproc show_end() {\n  text \"Game over\" at (0, 0) font talk\n}\nscene S {\n  cut {\n    show_end()\n  }\n  race {\n    wait 40\n  } with {\n    wait press a\n  } finally {\n    show_end()\n  }\n  loop { yield }\n}\n";
    let d = no_wait(src);
    let remedy = d.remedy.as_deref().unwrap_or("");
    assert!(
        remedy.contains("out of the finally") && remedy.contains("out of the cut body"),
        "{remedy}"
    );
    assert!(d.fixes.is_empty(), "{:?}", d.fixes);
}

/// A proc with one legal call keeps 08's first remedy and its fix.
#[test]
fn f1_a_proc_whose_calls_can_await_keeps_the_task_remedy_and_fix() {
    let src = "proc show_end() {\n  text \"Game over\" at (0, 0) font talk\n}\nscene S {\n  show_end()\n  loop { yield }\n}\n";
    let d = no_wait(src);
    assert_eq!(
        d.remedy.as_deref(),
        Some("make show_end a task and await it, or draw the text in a fixed font")
    );
    assert_eq!(
        d.fixes
            .iter()
            .map(|e| (e.old.as_str(), e.replacement.as_str()))
            .collect::<Vec<_>>(),
        [("proc", "task"), ("", "await ")]
    );
}

// ---- F1: the innermost construct names the diagnostic --------------------

/// A text in a cut body nested in a proc is the cut body's diagnostic, with
/// the cut body's wording and remedy, and no proc→task fix (which would
/// leave the text refused).
#[test]
fn f1_a_cut_body_in_a_proc_takes_the_cut_bodys_wording_and_remedy() {
    let src = "var m: u8 = 0\nproc show() {\n  cut {\n    text \"a\" at (0, 0) font talk\n  }\n}\nscene S {\n  show()\n  loop { yield }\n}\n";
    let d = no_wait(src);
    assert_eq!(
        d.message,
        "text \"a\" in the cut body in proc show draws in variable font talk, which waits, and a cut body is a proc body, which never waits"
    );
    assert_eq!(
        d.remedy.as_deref(),
        Some(
            "draw the text in a fixed font, or move it out of the cut body: write it after the cut, where its trail resumes"
        )
    );
    assert!(d.fixes.is_empty(), "{:?}", d.fixes);
}

/// The same for a finally in a proc: the finally block's diagnostic.
#[test]
fn f1_a_finally_in_a_proc_takes_the_finallys_wording_and_remedy() {
    let src = "proc show() {\n  race {\n    wait 40\n  } with {\n    wait press a\n  } finally {\n    text \"a\" at (0, 0) font talk\n  }\n}\nscene S {\n  show()\n  loop { yield }\n}\n";
    let d = no_wait(src);
    assert_eq!(
        d.message,
        "text \"a\" in the finally block of proc show draws in variable font talk, which waits, and a finally is a proc body, which never waits"
    );
    assert_eq!(
        d.remedy.as_deref(),
        Some("draw the text in a fixed font, or move the text out of the finally block")
    );
    assert!(d.fixes.is_empty(), "{:?}", d.fixes);
}

/// A `fn`'s text where a call stands in an expression cannot become a proc
/// (the call would be D-PROC-IN-EXPRESSION), so the remedy offers only the
/// return to the caller, and that edit checks clean.
#[test]
fn f1_a_fns_remedy_drops_the_proc_half_where_a_call_is_an_expression() {
    let src = "var n: u8 = 0\nfn label() -> text {\n  text \"a\" at (0, 0) font talk\n  return \"b\"\n}\nscene S {\n  text label() at (0, 0) font talk\n  loop { yield }\n}\n";
    let d = no_wait(src);
    assert_eq!(
        d.remedy.as_deref(),
        Some("return the text to the caller, which draws it where waiting is allowed")
    );
    assert!(d.fixes.is_empty(), "{:?}", d.fixes);
    // The half offered: the fn returns the text, and its caller draws it.
    let returned = "var n: u8 = 0\nfn label() -> text {\n  return \"a\"\n}\nscene S {\n  text label() at (0, 0) font talk\n  loop { yield }\n}\n";
    assert_eq!(
        code_names(returned),
        Vec::<String>::new(),
        "{returned}\n{:?}",
        report(returned)
    );
    // The dropped half is refused: a proc's call cannot stand in `text`'s
    // expression.
    let as_proc = src
        .replace("fn label", "proc label")
        .replace("font talk\n  return", "font big\n  return");
    assert!(
        code_names(&as_proc).contains(&"D-PROC-IN-EXPRESSION".to_owned()),
        "{:?}",
        report(&as_proc)
    );
}

/// A `fn` called from another `fn` cannot become a drawing proc either:
/// the call would be D-FN-IMPURE, so the remedy drops the proc half too,
/// and names the caller that cannot draw.
#[test]
fn f1_a_fns_remedy_drops_the_proc_half_where_a_caller_is_a_fn() {
    let src = "var n: u8 = 0\nfn inner() -> u8 {\n  text \"a\" at (0, 0) font talk\n  return 1\n}\nfn outer() -> u8 {\n  let v = inner()\n  return v\n}\nscene S {\n  n = outer()\n  loop { yield }\n}\n";
    let d = no_wait(src);
    assert_eq!(
        d.remedy.as_deref(),
        Some(
            "return the text to the caller, and draw it where waiting is allowed: the call stands in fn outer, which cannot draw"
        )
    );
    // The dropped half is refused: a drawing proc called from a fn makes it
    // D-FN-IMPURE.
    let as_proc = src
        .replace("fn inner", "proc inner")
        .replace("font talk", "font big");
    assert!(
        code_names(&as_proc).contains(&"D-FN-IMPURE".to_owned()),
        "{:?}",
        report(&as_proc)
    );
    // The half offered, carried through both fns: each returns the text,
    // and the scene, which may wait, draws it.
    let returned = "var n: u8 = 0\nfn inner() -> text {\n  return \"a\"\n}\nfn outer() -> text {\n  let v = inner()\n  return v\n}\nscene S {\n  let t = outer()\n  text t at (0, 0) font talk\n  loop { yield }\n}\n";
    assert_eq!(
        code_names(returned),
        Vec::<String>::new(),
        "{returned}\n{:?}",
        report(returned)
    );
}

// ---- F3: a fn's remedy where only a fn may be called ---------------------

/// A `fn` called from a `when` condition: the proc half would be
/// D-PROC-IN-EXPRESSION, and the return half must say where the caller
/// can draw, since the condition cannot. Both halves of the old remedy
/// dead-ended here.
#[test]
fn f3_a_fn_called_from_a_when_condition_gets_a_remedy_its_caller_can_follow() {
    let src = "var flag: bool = false\nfn say_it() -> bool {\n  text \"a\" at (0, 0) font talk\n  return true\n}\nscene S {\n  every frame when say_it() {\n    flag = true\n  }\n  loop { yield }\n}\nstart S\n";
    let d = no_wait(src);
    assert_eq!(
        d.remedy.as_deref(),
        Some(
            "return the text to the caller, and draw it where waiting is allowed: the call stands in a `when` condition, which cannot draw"
        )
    );
    assert!(d.fixes.is_empty(), "{:?}", d.fixes);
    // Half one, made legal: the fn returns the text, and the handler's own
    // body, where waiting is allowed, draws it.
    let returned = "var flag: bool = false\nfn say_it() -> text {\n  return \"a\"\n}\nscene S {\n  every frame {\n    let t = say_it()\n    text t at (0, 0) font talk\n    flag = true\n  }\n  loop { yield }\n}\nstart S\n";
    assert_eq!(
        code_names(returned),
        Vec::<String>::new(),
        "{returned}\n{:?}",
        report(returned)
    );
    // The dropped half is refused where the call stands.
    let as_proc = src
        .replace("fn say_it", "proc say_it")
        .replace("font talk", "font big");
    assert!(
        code_names(&as_proc).contains(&"D-PROC-IN-EXPRESSION".to_owned()),
        "{:?}",
        report(&as_proc)
    );
}

/// The same for a `wait until` condition: the return half must name it,
/// or its "caller draws it" has nowhere to act.
#[test]
fn f3_a_fn_called_from_a_wait_until_gets_a_remedy_its_caller_can_follow() {
    let src = "var flag: bool = false\nfn say_it() -> bool {\n  text \"a\" at (0, 0) font talk\n  return true\n}\nscene S {\n  wait until say_it()\n  loop { yield }\n}\nstart S\n";
    let d = no_wait(src);
    assert_eq!(
        d.remedy.as_deref(),
        Some(
            "return the text to the caller, and draw it where waiting is allowed: the call stands in a `wait until` condition, which cannot draw"
        )
    );
    assert!(d.fixes.is_empty(), "{:?}", d.fixes);
    // Half one, made legal: the fn returns the text, and the script, where
    // waiting is allowed, draws it.
    let returned = "var flag: bool = false\nfn say_it() -> text {\n  return \"a\"\n}\nscene S {\n  let t = say_it()\n  text t at (0, 0) font talk\n  loop { yield }\n}\nstart S\n";
    assert_eq!(
        code_names(returned),
        Vec::<String>::new(),
        "{returned}\n{:?}",
        report(returned)
    );
    let as_proc = src
        .replace("fn say_it", "proc say_it")
        .replace("font talk", "font big");
    assert!(
        code_names(&as_proc).contains(&"D-PROC-IN-EXPRESSION".to_owned()),
        "{:?}",
        report(&as_proc)
    );
}

/// Two fn-only shapes at once: the remedy names both.
#[test]
fn f3_a_fn_called_from_a_when_and_a_wait_until_names_both() {
    let src = "var flag: bool = false\nfn say_it() -> bool {\n  text \"a\" at (0, 0) font talk\n  return true\n}\nscene S {\n  every frame when say_it() {\n    flag = true\n  }\n  wait until say_it()\n  loop { yield }\n}\nstart S\n";
    let d = no_wait(src);
    assert_eq!(
        d.remedy.as_deref(),
        Some(
            "return the text to the caller, and draw it where waiting is allowed: its calls stand in a `when` condition and a `wait until` condition, which cannot draw"
        )
    );
}

/// A fn that calls a fn whose only wait is its variable-font text is not a
/// second report of it: D-PROC-WAITS stays for a real wait, which the
/// caller reaches through the call.
#[test]
fn f3_a_fns_text_is_not_reported_again_as_its_callers_wait() {
    let text_only = "fn a() -> u8 {\n  text \"a\" at (0, 0) font talk\n  return 1\n}\nfn b() -> u8 {\n  return a()\n}\nscene S {\n  let v = b()\n  loop { yield }\n}\n";
    assert_eq!(
        code_names(text_only),
        vec!["D-FN-IMPURE", "D-VARIABLE-FONT-NO-WAIT", "D-FN-IMPURE"],
        "{:?}",
        report(text_only)
    );
    // A real wait still reaches the caller through a bare call.
    let real_wait = "fn a() -> u8 {\n  wait 1\n  return 1\n}\nfn b() -> u8 {\n  return a()\n}\nscene S {\n  let v = b()\n  loop { yield }\n}\n";
    let names = code_names(real_wait);
    assert_eq!(
        names.iter().filter(|n| *n == "D-PROC-WAITS").count(),
        2,
        "{:?}",
        report(real_wait)
    );
    assert!(
        report(real_wait).iter().any(|d| d.contains("fn b")),
        "{:?}",
        report(real_wait)
    );
    // A task's variable-font text is legal there, so the wait a fn reaches
    // through a bare task call is no text fault of the callee's: the fn
    // above it still reports the wait.
    let task_text = "task t() {\n  text \"a\" at (0, 0) font talk\n}\nfn a() -> u8 {\n  t()\n  return 1\n}\nfn b() -> u8 {\n  return a()\n}\nscene S {\n  let v = b()\n  loop { yield }\n}\n";
    assert!(
        report(task_text)
            .iter()
            .any(|d| d.starts_with("D-PROC-WAITS") && d.contains("fn b")),
        "{:?}",
        report(task_text)
    );
}

/// A `fn` called only where a statement or whole right-hand side stands
/// keeps the half "make it a proc and draw the text in a fixed font", and
/// that edit checks clean.
#[test]
fn f1_a_fns_proc_half_stands_where_its_calls_allow_a_proc() {
    let src = "var n: u8 = 0\nfn label() -> u8 {\n  text \"a\" at (0, 0) font talk\n  return 1\n}\nscene S {\n  n = label()\n  loop { yield }\n}\n";
    let d = no_wait(src);
    let remedy = d.remedy.as_deref().unwrap_or("");
    assert!(
        remedy.contains("make it a proc and draw the text in a fixed font"),
        "{remedy}"
    );
    let as_proc = src
        .replace("fn label", "proc label")
        .replace("font talk", "font big");
    assert_eq!(
        code_names(&as_proc),
        Vec::<String>::new(),
        "{as_proc}\n{:?}",
        report(&as_proc)
    );
}

// ---- F2: D-CUT-BODY-WAITS' second wording --------------------------------

/// A `par` holding no wait is refused in a cut body with the cause it has:
/// a race or par runs on the tick's walk, and a cut body runs between
/// ticks. It is no statement that waits, so the first wording does not fit.
#[test]
fn f2_a_par_holding_no_wait_names_the_between_ticks_cause() {
    let src = "var m: u8 = 0\nscene S {\n  cut {\n    par { m = 1 } with { m = 2 }\n  }\n  loop { yield }\n}\n";
    let got: Vec<_> = report(src)
        .into_iter()
        .filter(|d| d.starts_with("D-CUT-BODY-WAITS"))
        .collect();
    assert_eq!(
        got,
        ["D-CUT-BODY-WAITS :6 par in the cut body in scene S cannot run between ticks: a race or par runs on the tick's walk, and a cut body runs between ticks | move it out of the cut body: write it after the cut, where its trail resumes".to_owned()]
    );
    // The same par outside a cut holds no wait and checks clean, so the
    // clause after the colon is a cause the refusal does have.
    let outside = "var m: u8 = 0\nscene S {\n  par { m = 1 } with { m = 2 }\n  loop { yield }\n}\n";
    assert_eq!(
        code_names(outside),
        Vec::<String>::new(),
        "{:?}",
        report(outside)
    );
}

/// A race that holds waits is a statement that waits: it keeps the first
/// wording, "… waits, and a cut body is a proc body, which never waits",
/// and its branches' waits are their own reports.
#[test]
fn f2_a_race_that_holds_waits_keeps_the_waits_wording() {
    let src = "var m: u8 = 0\nscene S {\n  cut {\n    race { wait 2 } with { wait 3 }\n  }\n  loop { yield }\n}\n";
    let got: Vec<_> = report(src)
        .into_iter()
        .filter(|d| d.starts_with("D-CUT-BODY-WAITS"))
        .collect();
    assert_eq!(got.len(), 3, "{got:?}");
    assert_eq!(
        got[0],
        "D-CUT-BODY-WAITS :6 race in the cut body in scene S waits, and a cut body is a proc body, which never waits | move it out of the cut body: write it after the cut, where its trail resumes"
    );
}
