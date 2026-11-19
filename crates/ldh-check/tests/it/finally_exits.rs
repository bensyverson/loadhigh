//! Review rv29 F7: a `break` or `continue` with no loop to leave. 04 §4
//! says a `finally` "must not wait (checked: it's a proc body)", and a
//! proc body has no loop outside it, so a `break` or `continue` in a
//! `finally` that would leave it for a loop around its `race` or `par` is
//! D-BREAK-OUTSIDE-LOOP, as one with no loop around it at all is. A loop
//! written inside the `finally` is its own to leave.

fn parse_ok(src: &str) -> ldh_syntax::Parse {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    parse
}

/// Each diagnostic as `CODE :line message | remedy`.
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

/// `body` as a scene's script after `var m: u8 = 0`; its first line is 3.
fn scene(body: &str) -> String {
    format!("var m: u8 = 0\nscene S {{\n{body}  loop {{ yield }}\n}}\n")
}

#[test]
fn a_break_that_leaves_a_finally_is_refused() {
    let src = scene(
        "  loop {\n    race {\n      wait 1\n      continue\n    } with {\n      wait 9\n    } finally {\n      break\n    }\n  }\n",
    );
    assert_eq!(
        report(&src),
        [
            "D-BREAK-OUTSIDE-LOOP :10 break in a finally would leave it for the loop around its race; a finally is a proc body, with no loop outside it | set a flag in the finally and test it after the race: if flag { break }"
        ]
    );
}

#[test]
fn a_continue_that_leaves_a_par_finally_is_refused() {
    let src = scene(
        "  while m < 3 max 4 {\n    m += 1\n    par {\n      wait 1\n    } with {\n      wait 2\n    } finally {\n      if m > 1 {\n        continue\n      }\n    }\n  }\n",
    );
    assert_eq!(
        report(&src),
        [
            "D-BREAK-OUTSIDE-LOOP :11 continue in a finally would leave it for the loop around its par; a finally is a proc body, with no loop outside it | set a flag in the finally and test it after the par: if flag { continue }"
        ]
    );
}

/// A `finally` nested in another's is a proc body too.
#[test]
fn a_break_in_a_nested_finally_is_refused() {
    let src = scene(
        "  loop {\n    race {\n      wait 1\n    } with {\n      wait 2\n    } finally {\n      loop {\n        race {\n          wait 1\n        } with {\n          wait 2\n        } finally {\n          break\n        }\n        break\n      }\n    }\n  }\n",
    );
    // The inner race waits in the outer finally, D-FINALLY-EFFECT twice
    // since question 365 was built (leaf `ItxAsF`); the break is this
    // test's.
    let got: Vec<String> = report(&src)
        .into_iter()
        .filter(|d| !d.starts_with("D-FINALLY-EFFECT"))
        .collect();
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(
        got[0].starts_with("D-BREAK-OUTSIDE-LOOP :15 break in a finally"),
        "{got:#?}"
    );
}

#[test]
fn a_break_with_no_loop_around_it_is_refused() {
    let src = "var m: u8 = 0\nproc p() {\n  m = 1\n  break\n}\nscene S {\n  on press a {\n    continue\n  }\n  loop { yield }\n}\n";
    assert_eq!(
        report(src),
        [
            "D-BREAK-OUTSIDE-LOOP :4 break is outside any loop | delete the break, or write it inside the loop it should leave",
            "D-BREAK-OUTSIDE-LOOP :8 continue is outside any loop | delete the continue, or write it inside the loop it should leave"
        ]
    );
}

// ---- the legal neighbors ---------------------------------------------------------

/// A loop written inside the `finally` is the `finally`'s own.
#[test]
fn a_break_of_a_loop_inside_the_finally_is_legal() {
    let src = scene(
        "  loop {\n    race {\n      wait 1\n    } with {\n      wait 9\n    } finally {\n      repeat 3 {\n        m += 1\n        if m > 4 {\n          break\n        }\n      }\n      for i in 0..3 {\n        continue\n      }\n    }\n    break\n  }\n",
    );
    assert_eq!(report(&src), Vec::<String>::new());
}

/// A `break` or `continue` in a branch leaves the loop around the
/// statement (04 §4, Revision 48), and in an `if`, `match` arm or
/// `suspend` inside a loop it leaves that loop.
#[test]
fn a_break_in_a_branch_or_block_inside_a_loop_is_legal() {
    let src = scene(
        "  loop {\n    race {\n      wait 1\n      break\n    } with {\n      wait 9\n      continue\n    } finally {\n      m = 0\n    }\n  }\n  while m < 9 max 9 {\n    m += 1\n    if m == 2 {\n      continue\n    }\n    match m {\n      5 => { break }\n      _ => { m += 0 }\n    }\n    suspend others {\n      break\n    }\n  }\n",
    );
    assert_eq!(report(&src), Vec::<String>::new());
}

// ---- a cut body (review rv153 F3) --------------------------------------------------

/// A cut's body is a proc body too (04 §7 ▸ `cut`), so a `break` or
/// `continue` in it that would leave it for a loop around the `cut` is
/// refused: the interpreter ended the body, the ROM left the loop between
/// ticks.
#[test]
fn a_break_or_continue_that_leaves_a_cut_body_is_refused() {
    let src = scene(
        "  loop {\n    wait 1\n    cut fade 2 {\n      m += 1\n      if m == 1 {\n        continue\n      }\n      if m == 2 {\n        break\n      }\n    }\n  }\n",
    );
    assert_eq!(
        report(&src),
        [
            "D-BREAK-OUTSIDE-LOOP :8 continue in a cut body would leave it for the loop around the cut; a cut body is a proc body, with no loop outside it | set a flag in the body and test it after the cut: if flag { continue }",
            "D-BREAK-OUTSIDE-LOOP :11 break in a cut body would leave it for the loop around the cut; a cut body is a proc body, with no loop outside it | set a flag in the body and test it after the cut: if flag { break }"
        ]
    );
}

/// With no loop around the `cut`, the first wording says what is true.
#[test]
fn a_break_in_a_cut_body_with_no_loop_around_it_is_outside_any_loop() {
    let src = scene("  cut {\n    break\n  }\n");
    assert_eq!(
        report(&src),
        [
            "D-BREAK-OUTSIDE-LOOP :4 break is outside any loop | delete the break, or write it inside the loop it should leave"
        ]
    );
}

/// A loop written inside the cut body is the body's own to leave, and a
/// `break` after the `cut` leaves the loop around it.
#[test]
fn a_break_of_a_loop_inside_a_cut_body_is_legal() {
    let src = scene(
        "  loop {\n    wait 1\n    cut {\n      while m < 9 max 9 {\n        m += 1\n        if m == 4 {\n          break\n        }\n        continue\n      }\n    }\n    break\n  }\n",
    );
    assert_eq!(report(&src), Vec::<String>::new());
}
