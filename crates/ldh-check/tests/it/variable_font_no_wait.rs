//! D-VARIABLE-FONT-NO-WAIT (04 §7 ▸ Fonts in text; 08): `text` in a
//! variable font waits, so it is refused where waiting is: in a `fn`, a
//! `proc`, a `finally` and a `cut` body. A raster band holds only an
//! expression (02 ▸ raster), so no `text` can stand in one.

const FONT: &str = "font talk variable from \"assets/fonts/talk.yaff\"\nfont big fixed from \"assets/fonts/big.yaff\"\n";

fn diags(src: &str) -> Vec<ldh_diag::Diagnostic> {
    let src = format!("{FONT}{src}");
    let parses = [ldh_syntax::check("t.ldh", &src)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    ldh_check::check(&parses).diagnostics
}

fn codes(src: &str) -> Vec<String> {
    diags(src)
        .iter()
        .map(|d| d.code.name().to_owned())
        .collect()
}

fn no_wait(src: &str) -> Vec<ldh_diag::Diagnostic> {
    diags(src)
        .into_iter()
        .filter(|d| d.code.name() == "D-VARIABLE-FONT-NO-WAIT")
        .collect()
}

#[test]
fn in_a_proc_it_is_variable_font_no_wait_and_not_proc_waits() {
    let src = "proc show_end() {\n  text \"Game over\" at (0, 0) font talk\n}\n";
    let got = codes(src);
    assert_eq!(got, ["D-VARIABLE-FONT-NO-WAIT"], "{got:?}");
    let d = &no_wait(src)[0];
    assert_eq!(
        d.message,
        "text \"Game over\" in proc show_end draws in variable font talk, which waits, and a proc cannot wait"
    );
    assert_eq!(
        d.remedy.as_deref(),
        Some("make show_end a task and await it, or draw the text in a fixed font")
    );
    // Called nowhere, it is made a task with no call to await (08 Revision
    // 1282).
    let fix: Vec<(&str, &str)> = d
        .fixes
        .iter()
        .map(|e| (e.old.as_str(), e.replacement.as_str()))
        .collect();
    assert_eq!(fix, [("proc", "task")]);
    assert_eq!(d.primary.line, 4);
}

#[test]
fn a_proc_that_also_awaits_still_gets_proc_waits() {
    let src = "proc show() {\n  text \"a\" at (0, 0) font talk\n  wait 1\n}\n";
    let got = codes(src);
    assert!(got.contains(&"D-PROC-WAITS".to_owned()), "{got:?}");
    assert!(
        got.contains(&"D-VARIABLE-FONT-NO-WAIT".to_owned()),
        "{got:?}"
    );
}

#[test]
fn in_a_fn() {
    let src = "fn f() {\n  text \"a\" at (0, 0) font talk\n}\n";
    let d = no_wait(src);
    assert_eq!(d.len(), 1, "{:?}", codes(src));
    // The first wording fits a fn; 08 Revision 1282 gave it no remedy an
    // author could follow.
    assert_eq!(
        d[0].message,
        "text \"a\" in fn f draws in variable font talk, which waits, and a fn cannot wait"
    );
    assert_eq!(
        d[0].remedy.as_deref(),
        Some(
            "return the text to the caller, which draws it where waiting is allowed, or make it a proc and draw the text in a fixed font"
        )
    );
    // A fn's only wait here is the text's, which is this code's alone.
    assert!(
        !codes(src).contains(&"D-PROC-WAITS".to_owned()),
        "{:?}",
        codes(src)
    );
}

#[test]
fn in_a_finally() {
    let src = "scene S {\n  race {\n    wait 40\n  } with {\n    wait press a\n  } finally {\n    text \"a\" at (0, 0) font talk\n  }\n}\n";
    let d = no_wait(src);
    assert_eq!(d.len(), 1, "{:?}", codes(src));
    assert_eq!(
        d[0].message,
        "text \"a\" in the finally block of scene S draws in variable font talk, which waits, and a finally is a proc body, which never waits"
    );
    assert_eq!(
        d[0].remedy.as_deref(),
        Some("draw the text in a fixed font, or move the text out of the finally block")
    );
    assert_eq!(d[0].primary.line, 9);
}

#[test]
fn in_a_par_finally() {
    let src = "task t() {\n  par {\n    wait 40\n  } with {\n    wait 2\n  } finally {\n    text \"a\" at (0, 0) font talk\n  }\n}\nscene S {\n  await t()\n}\n";
    assert_eq!(no_wait(src).len(), 1, "{:?}", codes(src));
}

#[test]
fn in_a_cut_body() {
    let src = "scene S {\n  wait press a\n  cut {\n    text \"a\" at (0, 0) font talk\n  }\n}\n";
    let d = no_wait(src);
    assert_eq!(d.len(), 1, "{:?}", codes(src));
    assert_eq!(
        d[0].message,
        "text \"a\" in the cut body in scene S draws in variable font talk, which waits, and a cut body is a proc body, which never waits"
    );
    assert_eq!(
        d[0].remedy.as_deref(),
        Some(
            "draw the text in a fixed font, or move it out of the cut body: write it after the cut, where its trail resumes"
        )
    );
}

/// 08's remedy for a `proc` names an edit the checker accepts: make it a
/// `task` and `await` it, or draw in a fixed font.
#[test]
fn a_procs_remedy_is_a_legal_edit() {
    let src = "proc show_end() {\n  text \"Game over\" at (0, 0) font talk\n}\nscene S {\n  show_end()\n  loop { yield }\n}\n";
    let d = no_wait(src);
    assert_eq!(d.len(), 1, "{:?}", codes(src));
    assert_eq!(
        d[0].message,
        "text \"Game over\" in proc show_end draws in variable font talk, which waits, and a proc cannot wait"
    );
    assert_eq!(
        d[0].remedy.as_deref(),
        Some("make show_end a task and await it, or draw the text in a fixed font")
    );
    // Half one: the proc becomes a task, awaited at each call.
    let as_task = "task show_end() {\n  text \"Game over\" at (0, 0) font talk\n}\nscene S {\n  await show_end()\n  loop { yield }\n}\n";
    // Half two: the text draws in a fixed font.
    let fixed = "proc show_end() {\n  text \"Game over\" at (0, 0) font big\n}\nscene S {\n  show_end()\n  loop { yield }\n}\n";
    for edited in [as_task, fixed] {
        assert_eq!(codes(edited), Vec::<String>::new(), "{edited}");
    }
}

/// In a cut body the first half of 08's remedy is a dead end — the `await`
/// is D-CUT-BODY-WAITS — so 08 gives the body the fixed font or a move out,
/// and both edits check clean.
#[test]
fn a_cut_bodys_remedy_is_a_legal_edit() {
    let src = "var m: u8 = 0\nscene S {\n  cut {\n    text \"a\" at (0, 0) font talk\n  }\n  loop { yield }\n}\n";
    let d = no_wait(src);
    assert_eq!(d.len(), 1, "{:?}", codes(src));
    let remedy = d[0].remedy.as_deref().unwrap_or("");
    assert!(remedy.contains("draw the text in a fixed font"), "{remedy}");
    assert!(remedy.contains("move it out of the cut body"), "{remedy}");
    let fixed = "var m: u8 = 0\nscene S {\n  cut {\n    text \"a\" at (0, 0) font big\n  }\n  loop { yield }\n}\n";
    let moved = "var m: u8 = 0\nscene S {\n  cut {\n    m += 1\n  }\n  text \"a\" at (0, 0) font talk\n  loop { yield }\n}\n";
    for edited in [fixed, moved] {
        assert_eq!(codes(edited), Vec::<String>::new(), "{edited}");
    }
}

/// A `finally` cannot wait either, even as a task, so its remedy is the
/// fixed font or a move out into a branch, where waiting is legal.
#[test]
fn a_finallys_remedy_is_a_legal_edit() {
    let src = "var m: u8 = 0\nscene S {\n  race {\n    wait 40\n  } with {\n    wait press a\n  } finally {\n    text \"a\" at (0, 0) font talk\n  }\n}\n";
    let d = no_wait(src);
    assert_eq!(d.len(), 1, "{:?}", codes(src));
    let remedy = d[0].remedy.as_deref().unwrap_or("");
    assert!(remedy.contains("draw the text in a fixed font"), "{remedy}");
    assert!(
        remedy.contains("move the text out of the finally block"),
        "{remedy}"
    );
    let fixed = "var m: u8 = 0\nscene S {\n  race {\n    wait 40\n  } with {\n    wait press a\n  } finally {\n    text \"a\" at (0, 0) font big\n  }\n}\n";
    let moved = "var m: u8 = 0\nscene S {\n  race {\n    text \"a\" at (0, 0) font talk\n    wait 40\n  } with {\n    wait press a\n  } finally {\n    m += 1\n  }\n}\n";
    for edited in [fixed, moved] {
        assert_eq!(codes(edited), Vec::<String>::new(), "{edited}");
    }
}

/// A `fn` cannot wait, and it cannot draw at all: `text` in one is
/// D-FN-IMPURE whatever its font. So neither half of the first remedy is a
/// legal edit a fn's author can make in place, and 08 Revision 1370 gives
/// the fn one it can: return the text to the caller, which draws it where
/// waiting is allowed, or make the fn a proc and draw in a fixed font.
#[test]
fn a_fns_remedy_is_a_legal_edit() {
    let src = "fn say_it() {\n  text \"Game over\" at (0, 0) font talk\n}\nscene S {\n  say_it()\n  loop { yield }\n}\n";
    let d = no_wait(src);
    assert_eq!(d.len(), 1, "{:?}", codes(src));
    let remedy = d[0].remedy.as_deref().unwrap_or("");
    assert!(remedy.contains("return the text to the caller"), "{remedy}");
    assert!(
        remedy.contains("make it a proc and draw the text in a fixed font"),
        "{remedy}"
    );
    // Half one: the fn returns the text, and the caller draws it, where a
    // script may wait.
    let returned = "fn say_it() -> text {\n  return \"Game over\"\n}\nscene S {\n  text say_it() at (0, 0) font talk\n  loop { yield }\n}\n";
    // Half two: the fn becomes a proc, which may draw, in a fixed font.
    let as_proc = "proc say_it() {\n  text \"Game over\" at (0, 0) font big\n}\nscene S {\n  say_it()\n  loop { yield }\n}\n";
    for edited in [returned, as_proc] {
        assert_eq!(codes(edited), Vec::<String>::new(), "{edited}");
    }
}

#[test]
fn nested_in_a_block_of_a_proc() {
    let src =
        "var g: u8 = 0\nproc show() {\n  if g > 0 {\n    text \"a\" at (0, 0) font talk\n  }\n}\n";
    assert_eq!(no_wait(src).len(), 1, "{:?}", codes(src));
}

#[test]
fn where_waiting_is_legal_it_is_fine() {
    for src in [
        "scene S {\n  text \"a\" at (0, 0) font talk\n}\n",
        "task t() {\n  text \"a\" at (0, 0) font talk\n}\nscene S {\n  await t()\n}\n",
        "actor A 8x8 {\n  on press a {\n    text \"a\" at (0, 0) font talk\n  }\n}\n",
        "scene S {\n  race {\n    text \"a\" at (0, 0) font talk\n  } with {\n    wait press a\n  }\n}\n",
    ] {
        assert!(no_wait(src).is_empty(), "{src}: {:?}", codes(src));
    }
}

#[test]
fn a_fixed_font_never_waits() {
    for src in [
        "proc show() {\n  text \"a\" at (0, 0) font big\n}\n",
        "proc show() {\n  text \"a\" at (0, 0)\n}\n",
        "scene S {\n  wait press a\n  cut {\n    text \"a\" at (0, 0) font big\n  }\n}\n",
    ] {
        assert!(no_wait(src).is_empty(), "{src}: {:?}", codes(src));
    }
}
