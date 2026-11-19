//! Review rv155's probes of commit d8072db3's D-BREAK-OUTSIDE-LOOP third
//! wording (crates/ldh-check/src/loop_exits.rs): a `break` or `continue`
//! that would leave a cut body for a loop around the `cut` is refused,
//! however deep it sits in the body's `if`s, whichever loop is around the
//! `cut` (and through a `race` branch); a loop written in the body is the
//! body's own. Each probe asserts what 04 §7 and 08 require.

fn parse_ok(src: &str) -> ldh_syntax::Parse {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    parse
}

/// D-BREAK-OUTSIDE-LOOP's diagnostics as `:line message`.
fn breaks(src: &str) -> Vec<String> {
    ldh_check::check(&[parse_ok(src)])
        .diagnostics
        .iter()
        .filter(|d| d.code.name() == "D-BREAK-OUTSIDE-LOOP")
        .map(|d| format!(":{} {}", d.primary.line, d.message))
        .collect()
}

/// `body` as a scene's script after `var m: u8 = 0`; its first line is 3.
fn scene(body: &str) -> String {
    format!("var m: u8 = 0\nscene S {{\n{body}  loop {{ yield }}\n}}\n")
}

const THIRD: &str = "in a cut body would leave it for the loop around the cut; a cut body is a proc body, with no loop outside it";

#[test]
fn rv155_a_continue_in_nested_ifs_in_a_cut_body_in_a_while_is_refused() {
    let src = scene(
        "  while m < 9 max 9 {\n    wait 1\n    cut {\n      if m > 1 {\n        if m == 2 {\n          continue\n        }\n      }\n    }\n  }\n",
    );
    assert_eq!(breaks(&src), [format!(":8 continue {THIRD}")]);
}

#[test]
fn rv155_a_break_in_a_cut_body_in_a_repeat_is_refused() {
    let src = scene("  repeat 3 {\n    wait 1\n    cut fade 2 {\n      break\n    }\n  }\n");
    assert_eq!(breaks(&src), [format!(":6 break {THIRD}")]);
}

/// A cut in a `race` branch inside a loop: the loop is around the `cut`
/// (a `break` in the branch itself leaves it legally), so the body's
/// `break` gets the third wording, not the first.
#[test]
fn rv155_a_break_in_a_cut_body_in_a_race_branch_in_a_loop_is_refused() {
    let src = scene(
        "  loop {\n    race {\n      wait 1\n      cut {\n        break\n      }\n      break\n    } with {\n      wait 9\n    }\n  }\n",
    );
    assert_eq!(breaks(&src), [format!(":7 break {THIRD}")]);
}

/// A `continue` with no loop around the `cut` is the first wording.
#[test]
fn rv155_a_continue_in_a_cut_body_with_no_loop_is_outside_any_loop() {
    let src = scene("  cut {\n    if m == 0 {\n      continue\n    }\n  }\n");
    assert_eq!(breaks(&src), [":5 continue is outside any loop"]);
}

/// Loops the body writes, nested in its `if`s, and a `for` over a pool
/// in it, are its own; a `break` after the `cut` leaves the loop around
/// it. No refusal: kills a mutant that keeps the third wording's flag
/// down through a loop inside the body.
#[test]
fn rv155_loops_written_in_a_cut_body_are_its_own() {
    let src = "var m: u8 = 0\nactor A 8x8 {\n  loop { yield }\n}\npool p: A[2]\nscene S {\n  loop {\n    wait 1\n    cut {\n      if m == 0 {\n        repeat 2 {\n          if m == 1 {\n            continue\n          }\n          break\n        }\n      }\n      for a in p {\n        if m == 3 {\n          break\n        }\n      }\n    }\n    if m == 9 {\n      break\n    }\n  }\n}\n";
    assert_eq!(breaks(src), Vec::<String>::new());
}
