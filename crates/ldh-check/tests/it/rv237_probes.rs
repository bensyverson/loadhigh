//! Review rv237's probes of D-VARIABLE-FONT-NO-WAIT's and D-PROC-WAITS's
//! contexts and remedies (7084497e, 210e6f5b), and their regression tests
//! (leaf 5YLKjc).
//!
//! F1 (MED): the call list is the calls of the bodies the effect pass holds
//! (`callables.rs ▸ calls_by_callee`), and a call in a raster band, a
//! top-level `var`'s or `let`'s start or a test statement has no body, so no
//! list held it. `can_be_a_proc`'s `all` was vacuously true and
//! `calls_that_cannot_await` empty, so a `fn` kept the proc half of
//! FN_REMEDY and a `proc` kept "make it a task and await it" — edits the
//! band, the `var` or the test refuses (D-PROC-IN-EXPRESSION, D-TYPE-MISMATCH
//! for the returned text, a D-CHECKER-GAP for a bare task). 08 Revision
//! 1377 says the proc half stands "only where every call of it can stand as
//! a proc's". The pass now records those calls (effects/strays.rs) and both
//! rules read them: the probes below pin the remedy each place gets, and
//! the edit applied and re-checked clean.
//!
//! F2 (LOW-MED): 7084497e withholds D-PROC-WAITS's proc→task fix where a
//! call stands in a cut body or a finally, because the `await` there is
//! D-CUT-BODY-WAITS or D-FINALLY-EFFECT, but left the catalog's remedy,
//! which said to make the proc a task and call it with `await` there. The
//! same proc's D-VARIABLE-FONT-NO-WAIT named the move instead; the two
//! diagnostics of one proc disagreed. Both now compose the remedy from the
//! call sites (proc_task.rs ▸ proc_remedy), and 08's Revision 1378 records
//! it.
//!
//! F3 (LOW): a `text` in a cut body or a finally inside a `fn` took that
//! block's remedy (the innermost context, Revision 1373), and neither half
//! is legal in a `fn`: the fixed font is D-FN-IMPURE, and the move leaves
//! the same code behind with the `fn`'s wording. Revision 1373 scopes those
//! wordings to a `proc`, so a `fn` keeps its own.
//!
//! F4 (LOW): `waits_by_text` was not carried through a `Callee::Default`
//! (closure.rs ▸ close_one), so a `fn` whose only wait reaches a callee's
//! variable-font `text` through a default reported D-PROC-WAITS: a second
//! report of the text fault, against the field's own contract.
//!
//! Every probe here is green: the red ones were `#[ignore]`d with their
//! findings and are now the regression tests of the fixes.

const FONT: &str = "font talk variable from \"assets/fonts/talk.yaff\"\nfont big fixed from \"assets/fonts/big.yaff\"\n";

fn diags(src: &str) -> Vec<ldh_diag::Diagnostic> {
    let src = format!("{FONT}{src}");
    let parses = [ldh_syntax::check("t.ldh", &src)];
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

/// The one diagnostic of `code`, asserting there is exactly one.
#[track_caller]
fn one(src: &str, code: &str) -> ldh_diag::Diagnostic {
    let mut got: Vec<_> = diags(src)
        .into_iter()
        .filter(|d| d.code.name() == code)
        .collect();
    assert_eq!(got.len(), 1, "{:?}", report(src));
    got.remove(0)
}

/// The band's value calling `label()`.
const BAND: &str = "raster road scroll.x {\n  lines 0..16: label()\n}\n";

/// `label`, a `fn` whose text draws in a variable font.
const LABEL: &str = "fn label() -> u8 {\n  text \"a\" at (0, 0) font talk\n  return 1\n}\n";

const SCENE: &str = "scene S {\n  loop { yield }\n}\n";

// ---- F1: a call no body holds ---------------------------------------------

/// The `fn`'s remedy must not offer the proc half where its only call is a
/// raster band's value: the band refuses a proc call, and the returned
/// `text` is no `u8` there. The remedy should name the band, as it names a
/// `when` condition (Revision 1377).
#[test]
fn f1_a_fn_called_only_from_a_raster_band_keeps_a_remedy_the_band_can_follow() {
    let src = format!("{BAND}{LABEL}{SCENE}");
    let d = one(&src, "D-VARIABLE-FONT-NO-WAIT");
    let remedy = d.remedy.as_deref().unwrap_or("");
    assert!(!remedy.contains("make it a proc"), "{remedy}");
    assert!(remedy.contains("band"), "{remedy}");
}

/// The same for a top-level `var`'s start, which runs outside every trail.
#[test]
fn f1_a_fn_called_only_from_a_top_level_var_keeps_a_remedy_the_var_can_follow() {
    let src = format!("var n: u8 = 0\n{LABEL}var k: u8 = label()\n{SCENE}");
    let d = one(&src, "D-VARIABLE-FONT-NO-WAIT");
    let remedy = d.remedy.as_deref().unwrap_or("");
    assert!(!remedy.contains("make it a proc"), "{remedy}");
    assert!(remedy.contains("var"), "{remedy}");
}

/// The proc half's two halves, made where F1's band and `var` stand, are
/// refused there. This is why F1's remedies are dead ends.
#[test]
fn f1_the_proc_half_a_band_or_a_var_is_offered_is_refused_there() {
    for src in [
        format!("{BAND}{LABEL}{SCENE}"),
        format!("var n: u8 = 0\n{LABEL}var k: u8 = label()\n{SCENE}"),
    ] {
        // The fn becomes a proc, drawing in a fixed font.
        let as_proc = src
            .replace("fn label", "proc label")
            .replace("font talk", "font big");
        assert!(
            code_names(&as_proc).contains(&"D-PROC-IN-EXPRESSION".to_owned()),
            "{as_proc}\n{:?}",
            report(&as_proc)
        );
        // The fn returns the text, and its caller draws it. A band and a
        // `var` hold a `u8`, so the returned text is no value for them.
        let returned = src
            .replace("fn label() -> u8", "fn label() -> text")
            .replace("text \"a\" at (0, 0) font talk\n  return 1", "return \"a\"");
        assert!(
            code_names(&returned).contains(&"D-TYPE-MISMATCH".to_owned()),
            "{returned}\n{:?}",
            report(&returned)
        );
    }
}

/// A `proc` whose only call is a band's value takes the catalogue's
/// remedy, "make it a task and await it", and the band refuses the `await`
/// as well: its call list is empty for the same reason (F1).
#[test]
fn f1_a_proc_called_only_from_a_raster_band_keeps_a_remedy_the_band_can_follow() {
    let src = "raster road scroll.x {\n  lines 0..16: show()\n}\nproc show() -> u8 {\n  text \"a\" at (0, 0) font talk\n  return 1\n}\nscene S {\n  loop { yield }\n}\n";
    let d = one(src, "D-VARIABLE-FONT-NO-WAIT");
    let remedy = d.remedy.as_deref().unwrap_or("");
    assert!(!remedy.contains("make show a task"), "{remedy}");
    assert!(remedy.contains("band"), "{remedy}");
}

// ---- F2: D-PROC-WAITS's remedy where its fix is withheld ------------------

const HURT: &str = "proc hurt() {\n  wait 3\n}\n";

/// The proc→task fix is withheld where a call stands in a cut body (its
/// `await` would be D-CUT-BODY-WAITS), and the remedy must be one its
/// author can follow there: it should name the move, as the same proc's
/// D-VARIABLE-FONT-NO-WAIT does.
#[test]
fn f2_a_proc_called_only_from_a_cut_body_keeps_a_remedy_the_cut_body_can_follow() {
    let src = format!(
        "var m: u8 = 0\n{HURT}scene S {{\n  cut {{\n    hurt()\n  }}\n  loop {{ yield }}\n}}\n"
    );
    let d = one(&src, "D-PROC-WAITS");
    let remedy = d.remedy.as_deref().unwrap_or("");
    assert!(!remedy.contains("call it with await"), "{remedy}");
    assert!(remedy.contains("cut body"), "{remedy}");
}

/// The same where the call stands in a `finally` (its `await` would be
/// D-FINALLY-EFFECT).
#[test]
fn f2_a_proc_called_only_from_a_finally_keeps_a_remedy_the_finally_can_follow() {
    let src = format!(
        "{HURT}scene S {{\n  race {{\n    wait 1\n  }} with {{\n    wait 2\n  }} finally {{\n    hurt()\n  }}\n}}\n"
    );
    let d = one(&src, "D-PROC-WAITS");
    let remedy = d.remedy.as_deref().unwrap_or("");
    assert!(!remedy.contains("call it with await"), "{remedy}");
    assert!(remedy.contains("finally"), "{remedy}");
}

/// The edit F2's remedies name is refused where they are printed: no fix
/// is offered (7084497e's guard), and the edit is D-CUT-BODY-WAITS or
/// D-FINALLY-EFFECT.
#[test]
fn f2_the_task_edit_a_cut_body_or_a_finally_is_offered_is_refused_there() {
    let cut = format!(
        "var m: u8 = 0\n{HURT}scene S {{\n  cut {{\n    hurt()\n  }}\n  loop {{ yield }}\n}}\n"
    );
    assert!(
        one(&cut, "D-PROC-WAITS").fixes.is_empty(),
        "{:?}",
        report(&cut)
    );
    let cut_edited = cut
        .replace("proc hurt", "task hurt")
        .replace("    hurt()", "    await hurt()");
    assert!(
        code_names(&cut_edited).contains(&"D-CUT-BODY-WAITS".to_owned()),
        "{:?}",
        report(&cut_edited)
    );
    let finally = format!(
        "{HURT}scene S {{\n  race {{\n    wait 1\n  }} with {{\n    wait 2\n  }} finally {{\n    hurt()\n  }}\n}}\n"
    );
    assert!(
        one(&finally, "D-PROC-WAITS").fixes.is_empty(),
        "{:?}",
        report(&finally)
    );
    let finally_edited = finally
        .replace("proc hurt", "task hurt")
        .replace("    hurt()", "    await hurt()");
    assert!(
        code_names(&finally_edited).contains(&"D-FINALLY-EFFECT".to_owned()),
        "{:?}",
        report(&finally_edited)
    );
}

// ---- F3: an innermost cut body or finally inside a fn ---------------------

/// A `text` in a cut body inside a `fn` is the cut body's diagnostic by
/// Revision 1373, but the `fn` cannot draw at all, so the remedy should
/// keep the `fn`'s return half (the fixed font is D-FN-IMPURE, and the
/// move leaves the same code behind).
#[test]
fn f3_a_text_in_a_cut_body_inside_a_fn_keeps_the_fns_return_half() {
    let src = "var m: u8 = 0\nfn f() -> u8 {\n  cut {\n    text \"a\" at (0, 0) font talk\n  }\n  return 1\n}\nscene S {\n  let v = f()\n  loop { yield }\n}\n";
    let d = one(src, "D-VARIABLE-FONT-NO-WAIT");
    let remedy = d.remedy.as_deref().unwrap_or("");
    assert!(remedy.contains("return the text to the caller"), "{remedy}");
}

/// Neither half F3's remedy offers clears the program: the fixed font
/// leaves D-FN-IMPURE (a `fn` may not draw), and the move leaves the same
/// code with the `fn`'s wording.
#[test]
fn f3_neither_half_the_cut_body_offers_in_a_fn_clears_it() {
    let src = "var m: u8 = 0\nfn f() -> u8 {\n  cut {\n    text \"a\" at (0, 0) font talk\n  }\n  return 1\n}\nscene S {\n  let v = f()\n  loop { yield }\n}\n";
    let fixed = src.replace("font talk", "font big");
    assert!(
        code_names(&fixed).contains(&"D-FN-IMPURE".to_owned()),
        "{:?}",
        report(&fixed)
    );
    let moved = "var m: u8 = 0\nfn f() -> u8 {\n  cut {\n    m = 1\n  }\n  text \"a\" at (0, 0) font talk\n  return 1\n}\nscene S {\n  let v = f()\n  loop { yield }\n}\n";
    let d = one(moved, "D-VARIABLE-FONT-NO-WAIT");
    assert_eq!(
        d.message,
        "text \"a\" in fn f draws in variable font talk, which waits, and a fn cannot wait"
    );
}

// ---- F4: a text reached through a default ---------------------------------

/// `label`'s text is reported where it stands; a `fn` that reaches it only
/// through a record's field default must not report D-PROC-WAITS again
/// (facts.rs ▸ `waits_by_text`, "its own or reached through a call").
#[test]
fn f4_a_text_reached_through_a_default_is_not_reported_again_as_the_callers_wait() {
    let src = "record Q { a: u8 = label() }\nfn label() -> u8 {\n  text \"a\" at (0, 0) font talk\n  return 1\n}\nfn mk() -> u8 {\n  let q = Q()\n  return q.a\n}\nfn top() -> u8 {\n  return mk()\n}\nscene S {\n  let v = top()\n  loop { yield }\n}\n";
    assert!(
        !code_names(src).contains(&"D-PROC-WAITS".to_owned()),
        "{:?}",
        report(src)
    );
}

/// The text F4 suppresses a second report of is reported where it stands.
#[test]
fn f4_the_text_a_default_reaches_is_reported_where_it_stands() {
    let src = "record Q { a: u8 = label() }\nfn label() -> u8 {\n  text \"a\" at (0, 0) font talk\n  return 1\n}\nfn mk() -> u8 {\n  let q = Q()\n  return q.a\n}\nfn top() -> u8 {\n  return mk()\n}\nscene S {\n  let v = top()\n  loop { yield }\n}\n";
    let d = one(src, "D-VARIABLE-FONT-NO-WAIT");
    assert!(
        d.message.starts_with("text \"a\" in fn label"),
        "{}",
        d.message
    );
}

// ---- What must stay true --------------------------------------------------

/// A `fn` with no call at all keeps the proc half: making it a proc is an
/// edit nothing refuses. `can_be_a_proc`'s vacuous true is right here, so
/// F1's fix must not drop the half for every `fn` the pass sees.
#[test]
fn a_fn_called_from_nowhere_keeps_the_proc_half() {
    let src = format!("{LABEL}{SCENE}");
    let d = one(&src, "D-VARIABLE-FONT-NO-WAIT");
    assert!(
        d.remedy
            .as_deref()
            .unwrap_or("")
            .contains("make it a proc and draw the text in a fixed font"),
        "{:?}",
        d.remedy
    );
}

// ---- The rest of the class: a top-level `let`, a test, a map index --------

/// The shapes the reviewer did not probe are the same class: a top-level
/// `let`'s start, a test statement and a scene's map index hold calls too,
/// so none of them may be offered the proc half.
#[test]
fn f1_a_fn_called_only_from_a_top_level_let_keeps_a_remedy_the_let_can_follow() {
    let src = format!("var n: u8 = 0\n{LABEL}let k: u8 = label()\n{SCENE}");
    let d = one(&src, "D-VARIABLE-FONT-NO-WAIT");
    let remedy = d.remedy.as_deref().unwrap_or("");
    assert!(!remedy.contains("make it a proc"), "{remedy}");
    assert!(remedy.contains("`let`'s start"), "{remedy}");
}

/// A test can draw, and its statement or whole right-hand side may hold a
/// proc (review rv240 F3, which corrects the shape this probe first pinned:
/// `let v = label()` keeps the proc half). An expression in a test may not,
/// so `expect label() == 1` withholds it, and the return half names the
/// test's expression rather than claiming a test cannot draw.
#[test]
fn f1_a_fn_called_only_from_a_test_expression_keeps_a_remedy_the_test_can_follow() {
    let src = format!("{LABEL}{SCENE}test T \"the label\" in S {{\n  expect label() == 1\n}}\n");
    let d = one(&src, "D-VARIABLE-FONT-NO-WAIT");
    let remedy = d.remedy.as_deref().unwrap_or("");
    assert!(!remedy.contains("make it a proc"), "{remedy}");
    assert!(remedy.contains("a test's expression"), "{remedy}");
}

/// A scene's field default holds a call no body does, and it can never
/// await, so a proc's task fix is withheld and the remedy names the move
/// (review rv240 F1).
#[test]
fn f1_a_proc_called_only_from_a_scene_field_default_keeps_a_remedy_the_field_can_follow() {
    let src = "palette p (white, lightgray, darkgray, black)\n\
               proc pick() -> u8 {\n  wait 3\n  return 0\n}\n\
               scene S {\n  x: u8 = pick()\n  loop { yield }\n}\nstart S\n";
    let d = one(src, "D-PROC-WAITS");
    let remedy = d.remedy.as_deref().unwrap_or("");
    assert!(!remedy.contains("call it with await"), "{remedy}");
    assert!(
        remedy.contains("out of the scene's field default"),
        "{remedy}"
    );
}

/// The proc half may stand as a field default's whole value (question 413),
/// so a `fn` keeps it there; inside a larger expression it may not, and the
/// return half names the default (review rv240 F1).
#[test]
fn f1_a_fn_called_from_a_scene_field_defaults_expression_keeps_the_return_half() {
    let src = format!("{LABEL}scene S {{\n  x: u8 = label() + 1\n  loop {{ yield }}\n}}\n");
    let d = one(&src, "D-VARIABLE-FONT-NO-WAIT");
    let remedy = d.remedy.as_deref().unwrap_or("");
    assert!(!remedy.contains("make it a proc"), "{remedy}");
    assert!(remedy.contains("a scene's field default"), "{remedy}");
}

#[test]
fn f1_a_fn_called_only_from_a_map_index_keeps_a_remedy_the_index_can_follow() {
    let src = format!(
        "map level cell 8 ram legend {{\n  '.': empty\n}} \"\"\"\n{{.*4}}\n{{.*4}}\n{{.*4}}\n{{.*4}}\n\"\"\"\nlet LEVELS: map[1] = [level]\n{LABEL}scene S {{\n  map LEVELS[label()]\n  loop {{ yield }}\n}}\n"
    );
    let d = one(&src, "D-VARIABLE-FONT-NO-WAIT");
    let remedy = d.remedy.as_deref().unwrap_or("");
    assert!(!remedy.contains("make it a proc"), "{remedy}");
    assert!(remedy.contains("map index"), "{remedy}");
}

// ---- The remedy, applied -------------------------------------------------

/// Every error of `src`, asserting none.
#[track_caller]
fn clean(src: &str) {
    assert!(report(src).is_empty(), "{:?}", report(src));
}

/// The band's return half: the `fn` gives the value, and the script draws
/// the text the caller now owns. F1's remedy names this move.
#[test]
fn f1_the_fns_band_remedy_applied_clears_it() {
    let fixed = format!(
        "fn label() -> u8 {{\n  return 1\n}}\n{BAND}scene S {{\n  text \"a\" at (0, 0) font talk\n  loop {{ yield }}\n}}\n"
    );
    clean(&fixed);
}

/// The `var`'s return half, the same way.
#[test]
fn f1_the_fns_var_remedy_applied_clears_it() {
    let fixed = "var n: u8 = 0\nfn label() -> u8 {\n  return 1\n}\nvar k: u8 = label()\nscene S {\n  text \"a\" at (0, 0) font talk\n  loop { yield }\n}\n";
    clean(fixed);
}

/// The `let`'s and the test's, the same way.
#[test]
fn f1_the_fns_let_and_test_remedies_applied_clear_it() {
    let fixed = "var n: u8 = 0\nfn label() -> u8 {\n  return 1\n}\nlet k: u8 = label()\nscene S {\n  text \"a\" at (0, 0) font talk\n  loop { yield }\n}\ntest T \"k\" in S {\n  expect k == 1\n}\n";
    clean(fixed);
}

/// The proc's fixed-font half clears D-VARIABLE-FONT-NO-WAIT where its
/// call stands in a band; the band's own fault is D-PROC-IN-EXPRESSION's,
/// whose remedy is another's.
#[test]
fn f1_the_proc_band_remedys_fixed_font_clears_it() {
    let fixed = "raster road scroll.x {\n  lines 0..16: show()\n}\nproc show() -> u8 {\n  text \"a\" at (0, 0) font big\n  return 1\n}\nscene S {\n  loop { yield }\n}\n";
    assert!(
        !code_names(fixed).contains(&"D-VARIABLE-FONT-NO-WAIT".to_owned()),
        "{:?}",
        report(fixed)
    );
}

/// The proc's move out of the band, then the task fix the next check
/// prints, clears it: the call is a statement of a script, where an
/// `await` may stand.
#[test]
fn f1_the_proc_band_remedys_move_then_task_clears_it() {
    let fixed = "raster road scroll.x {\n  lines 0..16: 0\n}\ntask show() -> u8 {\n  text \"a\" at (0, 0) font talk\n  return 1\n}\nscene S {\n  await show()\n  loop { yield }\n}\n";
    clean(fixed);
}

/// F2's remedy applied: the call moves out of the cut body, then the task
/// fix the next check prints.
#[test]
fn f2_the_cut_body_remedy_applied_clears_it() {
    let fixed = "var m: u8 = 0\ntask hurt() {\n  wait 3\n}\nscene S {\n  cut {\n    m = 1\n  }\n  await hurt()\n  loop { yield }\n}\n";
    clean(fixed);
}

/// F1's scene-field-default remedy applied: the field's default becomes a
/// constant and the call moves into the script, where the next check's task
/// fix can be followed.
#[test]
fn f1_the_scene_field_default_remedy_applied_clears_it() {
    let fixed = "palette p (white, lightgray, darkgray, black)\ntask pick() -> u8 {\n  wait 3\n  return 0\n}\nscene S {\n  x: u8 = 0\n  x = await pick()\n  loop { yield }\n}\nstart S\n";
    clean(fixed);
}

/// The same out of a finally.
#[test]
fn f2_the_finally_remedy_applied_clears_it() {
    let fixed = "var m: u8 = 0\ntask hurt() {\n  wait 3\n}\nscene S {\n  race {\n    wait 1\n  } with {\n    wait 2\n  } finally {\n    m = 1\n  }\n  await hurt()\n}\n";
    clean(fixed);
}

/// F3's half: the `fn` returns, and its caller draws where waiting is
/// allowed. The `cut` must go too, since a `cut` is a wait no `fn` may
/// hold (D-PROC-WAITS's own fn wording).
#[test]
fn f3_the_fns_own_return_half_applied_clears_it() {
    let fixed = "var m: u8 = 0\nfn f() -> u8 {\n  return 1\n}\nscene S {\n  text \"a\" at (0, 0) font talk\n  let v = f()\n  loop { yield }\n}\n";
    clean(fixed);
}
