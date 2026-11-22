//! Review rv240's probes of 9acc93f2 (the wait rules' calls no body holds)
//! and 1e5f63d1 (W-PALETTE-NAME-BUILTIN).
//!
//! Each probe below that passes is a regression test for behavior found
//! sound. A probe that fails against the branch is marked
//! `#[ignore = "rv240 F<n>: …"]` and asserts the correct behavior; run it
//! with `--ignored` to see the finding. F1, F2 and F3's probes are now
//! green (leaves `wF8Smz`, `wB6JNW` and `9eCP3S`); F4's stays ignored
//! until its own fix lands.
//!
//! F1 (MED): `effects/strays.rs` records calls in a raster band, a
//! top-level start, a test, a scene's map index and a legend argument, but
//! not a **scene's field default** (`decl_calls.rs ▸ values` judges one, and
//! no body holds it: `body.rs` makes an actor's field default a `Default`
//! body via `starts.rs`, but no scene's). So `calls_that_cannot_await` and
//! `can_be_a_proc` see no call, and a `proc` whose only call is a scene's
//! field default keeps the catalogue's "declare it task, and call it with
//! await" fix, whose `await` is a parse error there (`await` is reserved
//! outside a statement). `ldh fix` declines the change by its own re-check,
//! so what the author is told to do cannot be done.
//!
//! F3 (LOW): the same pass treats a **test** as a place a drawing `proc`
//! cannot stand, so a `fn` whose only call is a test statement takes the
//! return half, which says the call "stands in a test, which cannot draw".
//! A test's plain statements run as a proc body's and can draw: `text "a"
//! at (0, 0)` in a test passes, and making the `fn` a `proc` drawn in a
//! fixed font checks clean. The proc half is legal there and is withheld.
//!
//! F2 (LOW): W-PALETTE-NAME-BUILTIN's message says "a later {lower} reads
//! the palette" for `palette Bg`, but the name is kept as `Bg`, so a later
//! `bg` is still the built-in (a `var q: palette = bg` is D-TYPE-AS-VALUE).
//! The clause is true only where the declared name is the built-in's own
//! spelling (`palette line`).
//!
//! F4 (MED): `is_palette_name` (moved to `ldh-ir/src/ast/asset.rs`) accepts
//! a leading `_`, which gbcli refuses (`a lowercase letter, then lowercase
//! letters, digits or _`); D-PALETTE-NAME is silent and the plan sends the
//! name, so `ldh build` fails (09 ▸ Names and paths gbcli refuses says the
//! check catches these first).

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
                "{} :{} {} | fixes={} | {}",
                d.code.name(),
                d.primary.line,
                d.message,
                d.fixes.len(),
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

fn one(src: &str, code: &str) -> ldh_diag::Diagnostic {
    let mut got: Vec<_> = diags(src)
        .into_iter()
        .filter(|d| d.code.name() == code)
        .collect();
    assert_eq!(got.len(), 1, "{:?}", report(src));
    got.remove(0)
}

fn clean(src: &str) {
    assert!(report(src).is_empty(), "{:?}", report(src));
}

const SHELL: &str =
    "palette p (white, lightgray, darkgray, black)\nscene S {\n  loop { yield }\n}\n";

// ---- shapes the pass records: each withholds the task conversion ---------

#[test]
fn a_legend_arguments_call_withholds_the_procs_task_fix() {
    let src = "palette p (white, lightgray, darkgray, black)\n\
               actor Hero 8x8 {\n  x: u8\n}\n\
               pool heroes: Hero[1]\n\
               map level cell 8 ram legend {\n  '.': empty spawn Hero(x: pick()) in heroes\n} \"\"\"\n{.*4}\n{.*4}\n{.*4}\n{.*4}\n\"\"\"\n\
               proc pick() -> u8 {\n  wait 3\n  return 0\n}\n\
               scene S {\n  map level\n  loop { yield }\n}\nstart S\n";
    let d = one(src, "D-PROC-WAITS");
    let remedy = d.remedy.as_deref().unwrap_or("");
    assert!(d.fixes.is_empty(), "a fix is offered: {remedy}");
    assert_eq!(remedy, "move the call out of the legend spawn's argument");
}

#[test]
fn a_top_level_vars_start_withholds_the_procs_task_fix() {
    let src = "palette p (white, lightgray, darkgray, black)\n\
               proc pick() -> u8 {\n  wait 3\n  return 0\n}\n\
               var k: u8 = pick()\n\
               scene S {\n  loop { yield }\n}\nstart S\n";
    let d = one(src, "D-PROC-WAITS");
    assert!(d.fixes.is_empty(), "a fix is offered");
    assert_eq!(
        d.remedy.as_deref(),
        Some("move the call off a top-level `var`'s start")
    );
}

// ---- F1: a scene's field default holds a call no body does ---------------

/// A scene's field default runs at the scene's start and its whole value
/// may be a proc call (`decl_calls.rs`, question 413), so a `proc` whose
/// only call is one may not be made a task: `await` cannot stand there.
#[test]
fn f1_a_proc_called_only_from_a_scene_field_default_withholds_the_task_fix() {
    let src = "palette p (white, lightgray, darkgray, black)\n\
               proc pick() -> u8 {\n  wait 3\n  return 0\n}\n\
               scene S {\n  x: u8 = pick()\n  loop { yield }\n}\nstart S\n";
    let d = one(src, "D-PROC-WAITS");
    let remedy = d.remedy.as_deref().unwrap_or("");
    assert!(
        d.fixes.is_empty(),
        "a task conversion is offered at a place no await can stand: {remedy}"
    );
    assert!(
        !remedy.contains("call it with await"),
        "the remedy names the edit: {remedy}"
    );
}

/// The same for D-VARIABLE-FONT-NO-WAIT: the proc's own variable-font text
/// offers the same conversion where the call cannot await.
#[test]
fn f1_a_text_proc_called_only_from_a_scene_field_default_withholds_the_task_fix() {
    let src = "palette p (white, lightgray, darkgray, black)\n\
               proc show() -> u8 {\n  text \"a\" at (0, 0) font talk\n  return 0\n}\n\
               scene S {\n  x: u8 = show()\n  loop { yield }\n}\nstart S\n";
    let d = one(src, "D-VARIABLE-FONT-NO-WAIT");
    let remedy = d.remedy.as_deref().unwrap_or("");
    assert!(
        d.fixes.is_empty(),
        "a task conversion is offered at a place no await can stand: {remedy}"
    );
    assert!(!remedy.contains("make show a task"), "{remedy}");
}

/// What the offered fix would write is refused before any check runs: a
/// scene's field default is no statement, where `await` is a reserved word.
/// This is the same text `proc_to_task` inserts at each call.
#[test]
fn f1_an_await_in_a_scene_field_default_does_not_parse() {
    let src = "palette p (white, lightgray, darkgray, black)\n\
               scene S {\n  x: u8 = await pick()\n  loop { yield }\n}\n\
               task pick() -> u8 {\n  wait 3\n  return 0\n}\nstart S\n";
    let parses = [ldh_syntax::check("t.ldh", src)];
    assert!(
        !parses[0].errors().is_empty(),
        "an await in a field default parsed: {:?}",
        parses[0]
    );
}

/// The proc half is still legal in a scene's field default (a whole value),
/// so a `fn`'s remedy there may keep it: `can_be_a_proc` must not withhold
/// it once F1's shape is recorded.
#[test]
fn f1_a_fn_called_only_from_a_scene_field_default_may_keep_the_proc_half() {
    let src = "palette p (white, lightgray, darkgray, black)\n\
               fn label() -> u8 {\n  text \"a\" at (0, 0) font talk\n  return 1\n}\n\
               scene S {\n  x: u8 = label()\n  loop { yield }\n}\nstart S\n";
    let d = one(src, "D-VARIABLE-FONT-NO-WAIT");
    let remedy = d.remedy.as_deref().unwrap_or("");
    assert!(remedy.contains("make it a proc"), "{remedy}");
    let as_proc = "palette p (white, lightgray, darkgray, black)\n\
                   proc label() -> u8 {\n  text \"a\" at (0, 0) font big\n  return 1\n}\n\
                   scene S {\n  x: u8 = label()\n  loop { yield }\n}\nstart S\n";
    clean(as_proc);
}

// ---- F3: a test can draw, so a fn's proc half is legal there -------------

/// A test's plain statements run as a proc body's, and a `text` in one is
/// accepted; so a test can draw. A `fn` whose only call is a test
/// statement can be made a proc and drawn in a fixed font.
#[test]
fn f3_a_test_can_draw_and_a_proc_may_stand_there() {
    let drawn = format!("{SHELL}test T \"x\" in S {{\n  text \"a\" at (0, 0)\n}}\n");
    clean(&drawn);
    let as_proc = format!(
        "{SHELL}proc label() -> u8 {{\n  text \"a\" at (0, 0) font big\n  return 1\n}}\ntest T \"x\" in S {{\n  let v = label()\n  expect v == 1\n}}\n"
    );
    clean(&as_proc);
}

/// A task called only from a scene's field default may become a proc there
/// as the default's whole value (question 413), so D-TASK-NEVER-WAITS keeps
/// its conversion; inside an expression it may not, so the conversion is
/// withheld and the remedy names the move. The same holds for a test's
/// statement and its expression (review rv240 F1 and F3).
#[test]
fn f1_a_task_called_from_a_scene_field_default_keeps_its_fix_whole_and_loses_it_inner() {
    let whole = "palette p (white, lightgray, darkgray, black)\n\
                 task arrive() -> u8 {\n  return 1\n}\n\
                 scene S {\n  x: u8 = arrive()\n  loop { yield }\n}\nstart S\n";
    let d = one(whole, "D-TASK-NEVER-WAITS");
    assert!(!d.fixes.is_empty(), "{:?}", d.remedy);
    let inner = "palette p (white, lightgray, darkgray, black)\n\
                 task arrive() -> u8 {\n  return 1\n}\n\
                 scene S {\n  x: u8 = arrive() + 1\n  loop { yield }\n}\nstart S\n";
    let d = one(inner, "D-TASK-NEVER-WAITS");
    assert!(
        d.fixes.is_empty(),
        "a conversion is offered: {:?}",
        d.remedy
    );
    assert_eq!(
        d.remedy.as_deref(),
        Some(
            "move the call out of the scene's field default, then declare it proc and call it without await"
        )
    );
}

/// A test still cannot await — the interpreter stops a test body that waits
/// — so a proc whose only call is a test statement keeps no task conversion,
/// whatever the call's position (review rv240 F3).
#[test]
fn f3_a_proc_called_only_from_a_test_keeps_no_task_fix() {
    let src = "palette p (white, lightgray, darkgray, black)\n\
               proc hurt() -> u8 {\n  wait 3\n  return 0\n}\n\
               scene S {\n  loop { yield }\n}\n\
               test T \"hurt\" in S {\n  let v = hurt()\n  expect v == 0\n}\nstart S\n";
    let d = one(src, "D-PROC-WAITS");
    assert!(d.fixes.is_empty(), "{:?}", d.remedy);
    assert_eq!(d.remedy.as_deref(), Some("move the call out of the test"));
}

/// So the remedy must not say a test cannot draw, and the proc half
/// (Revision 1377's "where every call of it can stand as a proc's") stands.
#[test]
fn f3_a_fn_called_only_from_a_test_keeps_the_proc_half() {
    let src = format!(
        "{SHELL}fn label() -> u8 {{\n  text \"a\" at (0, 0) font talk\n  return 1\n}}\ntest T \"x\" in S {{\n  let v = label()\n  expect v == 1\n}}\n"
    );
    let d = one(&src, "D-VARIABLE-FONT-NO-WAIT");
    let remedy = d.remedy.as_deref().unwrap_or("");
    assert!(
        !remedy.contains("cannot draw"),
        "the remedy claims a test cannot draw: {remedy}"
    );
    assert!(remedy.contains("make it a proc"), "{remedy}");
}

// ---- F2: the warning's second clause ------------------------------------

/// `palette Bg` keeps its name, so a later `bg` is still the built-in: the
/// warning's "a later bg reads the palette" is false for it.
#[test]
fn f2_a_later_bg_is_still_the_builtin_after_a_palette_named_bg_uppercase() {
    let src = "palette Bg (white, lightgray, darkgray, black)\n\
               var q: palette = bg\n\
               scene S {\n  wait 1\n}\nstart S\n";
    assert!(
        code_names(src).contains(&"D-TYPE-AS-VALUE".to_owned()),
        "bg became the palette: {:?}",
        report(src)
    );
    // And the same game's `bg.pal = Bg` reads the background.
    let writes = "palette Bg (white, lightgray, darkgray, black)\n\
                  scene S {\n  bg.pal = Bg\n  wait 1\n}\nstart S\n";
    let names = code_names(writes);
    assert!(
        !names.contains(&"D-TYPE-MISMATCH".to_owned()),
        "{:?}",
        report(writes)
    );
}

#[test]
fn f2_the_warning_does_not_claim_a_later_read_it_does_not_take() {
    let src = "palette Bg (white, lightgray, darkgray, black)\n\
               scene S {\n  wait 1\n}\nstart S\n";
    let w = one(src, "W-PALETTE-NAME-BUILTIN");
    assert!(
        !w.message.contains("a later bg reads the palette"),
        "the message claims a later bg reads the keeps-name palette: {}",
        w.message
    );
}

// ---- F4: a leading `_` is no palette name -------------------------------

/// gbcli refuses a palette name that does not start with a lowercase
/// letter (`a lowercase letter, then lowercase letters, digits or _`), and
/// 09 says `ldh check` catches such a name first.
#[test]
fn f4_a_palette_name_must_start_with_a_letter() {
    let src = "palette _hero (white, lightgray, darkgray, black)\n\
               scene S {\n  bg.pal = _hero\n  wait 1\n}\nstart S\n";
    let d = one(src, "D-PALETTE-NAME");
    assert_eq!(d.severity, ldh_diag::Severity::Error);
}

/// A name gbcli takes is still silent: the guard must not narrow.
#[test]
fn f4_an_ordinary_palette_name_is_still_clean() {
    let src = "palette hero2 (white, lightgray, darkgray, black)\n\
               scene S {\n  bg.pal = hero2\n  wait 1\n}\nstart S\n";
    clean(src);
}

// ---- the warning's intended behavior ------------------------------------

#[test]
fn a_palette_whose_name_is_a_builtin_warns_keeps_its_name_and_compiles() {
    for name in ["bg", "line", "Abs", "Center", "Save"] {
        let src = format!(
            "palette {name} (white, lightgray, darkgray, black)\nscene S {{\n  wait 1\n}}\nstart S\n"
        );
        let got = diags(&src);
        assert_eq!(got.len(), 1, "palette {name}: {got:#?}");
        assert_eq!(got[0].code.name(), "W-PALETTE-NAME-BUILTIN");
        assert_eq!(got[0].severity, ldh_diag::Severity::Warning);
        assert!(got[0].fixes.is_empty());
        assert_eq!(
            got[0].remedy.as_deref(),
            Some("rename it to a name that is no built-in")
        );
    }
}

#[test]
fn a_free_lowercase_still_takes_the_rename_and_a_reserved_one_does_not() {
    let red = "palette Red (white, lightgray, darkgray, black)\n\
               var cur: palette = Red\n\
               scene S {\n  cur = Red\n  wait 1\n}\nstart S\n";
    let d = one(red, "D-PALETTE-NAME");
    assert_eq!(d.remedy.as_deref(), Some("rename it red"));
    assert_eq!(d.fixes.len(), 3);
    let song = "palette Song (white, lightgray, darkgray, black)\n\
                scene S {\n  wait 1\n}\nstart S\n";
    let d = one(song, "D-PALETTE-NAME");
    assert!(d.fixes.is_empty());
    assert!(d.remedy.as_deref().unwrap_or("").contains("reserved word"));
}
