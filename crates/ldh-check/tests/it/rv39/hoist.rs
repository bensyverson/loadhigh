//! A ring's pop in a body: where it is refused, and whether its hoist
//! keeps meaning.

use super::*;

#[test]
fn a_pop_in_a_while_condition_has_no_fix() {
    refused_unfixed(&in_proc(
        "  while (hist.pop() ?? 0) > 0 max 8 {\n    n += 1\n  }\n",
    ));
}

#[test]
fn a_pop_in_an_else_if_let_has_no_fix() {
    refused_unfixed(&in_proc(
        "  if n > 0 {\n    n = 0\n  } else if let m = hist.pop() {\n    n = m\n  }\n",
    ));
}

#[test]
fn a_pop_in_a_match_guard_has_no_fix() {
    refused_unfixed(&in_proc(
        "  match n {\n    0 if (hist.pop() ?? 0) > 1 => { n = 1 }\n    _ => { n = 2 }\n  }\n",
    ));
}

#[test]
fn a_pop_in_wait_until_has_no_fix() {
    let src = format!(
        "{HIST}scene S {{\n  wait until (hist.pop() ?? 0) > 0\n  loop {{ yield }}\n}}\nstart S\n"
    );
    refused_unfixed(&src);
}

#[test]
fn a_pop_on_the_default_side_of_coalesce_has_no_fix() {
    refused_unfixed(&in_proc("  n = hist.top() ?? (hist.pop() ?? 0)\n"));
}

#[test]
fn a_pop_on_the_right_of_or_has_no_fix() {
    refused_unfixed(&in_proc(
        "  if n == 0 || (hist.pop() ?? 0) > 1 {\n    n = 0\n  }\n",
    ));
}

#[test]
fn a_pop_in_an_if_expression_branch_has_no_fix() {
    refused_unfixed(&in_proc("  n = if n > 0 { hist.pop() ?? 0 } else { 0 }\n"));
}

#[test]
fn a_pop_in_a_spawn_argument_has_no_fix() {
    let src = format!(
        "{HIST}actor Foe 8x8 {{\n  hp: u8 = 1\n}}\npool foes: Foe[4]\nproc w() {{\n  spawn Foe(hp: 1 + (hist.pop() ?? 0)) in foes else {{\n    return\n  }}\n}}\n"
    );
    refused_unfixed(&src);
}

// Rulings ▸ Seventy-third round 7: a pop is no longer hoisted, since its
// `let` would hold the ring's `T?`, which no local may. The probes below
// hoisted pops and checked the result clean; each now holds that no pop
// is fixed, and that a proc hoisted beside one keeps its order.

#[test]
fn two_pops_are_refused_unfixed() {
    let src = in_proc("  n = (hist.pop() ?? 0) + 2 * (hist.pop() ?? 0)\n");
    let ds = full(&src);
    assert_eq!(ds.len(), 2, "{:#?}", codes(&src));
    assert!(
        ds.iter()
            .all(|d| d.code.name() == "D-PROC-IN-EXPRESSION" && d.fixes.is_empty()),
        "{ds:#?}"
    );
}

#[test]
fn a_pop_then_a_read_of_its_ring_is_refused_unfixed() {
    refused_unfixed(&in_proc("  n = (hist.pop() ?? 0) + (hist.top() ?? 0)\n"));
}

#[test]
fn a_pop_and_a_proc_writing_its_ring_keep_their_order() {
    // The proc writes the ring after the pop in source order, and may not
    // move ahead of it, so neither is hoisted.
    let src = format!(
        "{HIST}proc grow() -> u8 {{\n  hist.push(1)\n  return 1\n}}\nproc w() {{\n  n = (hist.pop() ?? 0) + grow()\n}}\n"
    );
    let ds = full(&src);
    assert_eq!(ds.len(), 2, "{:#?}", codes(&src));
    assert!(ds.iter().all(|d| d.fixes.is_empty()), "{ds:#?}");
}

#[test]
fn a_proc_writing_the_ring_before_a_pop_is_not_reordered() {
    // The proc is hoisted alone, ahead of the pop it ran before.
    let src = format!(
        "{HIST}proc grow() -> u8 {{\n  hist.push(1)\n  return 1\n}}\nproc w() {{\n  n = grow() + (hist.pop() ?? 0)\n}}\n"
    );
    let fixed = settle(&src);
    let body = &fixed[fixed.find("proc w()").unwrap()..];
    let p = body.find("hist.pop()").unwrap();
    let g = body.find("grow()").unwrap();
    assert!(g < p, "grow must still run first:\n{fixed}");
    let left = codes(&fixed);
    assert!(
        left.len() == 1
            && left[0].starts_with("D-PROC-IN-EXPRESSION")
            && left[0].contains("hist.pop()"),
        "{left:#?}"
    );
}

#[test]
fn a_pop_as_a_whole_let_and_in_a_match_arm_stands() {
    // This held `let m = hist.pop()` then `if let m`, which ruling 7
    // refuses; a default makes the `let` whole and legal.
    clean(&in_proc("  let m = hist.pop() ?? 0\n  n = m\n"));
    clean(&in_proc(
        "  match n {\n    0 => hist.pop()\n    _ => { n = 2 }\n  }\n",
    ));
}

#[test]
fn a_local_ring_shadowing_the_global_is_judged_as_a_ring() {
    let src = format!(
        "{HIST}proc w() {{\n  var hist: ring<u8, 2> = []\n  hist.push(1)\n  n = 1 + (hist.pop() ?? 0)\n}}\n"
    );
    let got = codes(&src);
    assert!(
        got.iter().any(|c| c.starts_with("D-PROC-IN-EXPRESSION")),
        "{got:#?}"
    );
}

/// A local of another type shadowing the global ring: its `pop` is no
/// ring's, and is the checker's to refuse, not a hoist's (fix40).
#[test]
fn a_local_number_shadowing_the_global_ring_is_no_ring_pop() {
    let src = format!(
        "{HIST}proc w() {{\n  var hist: u8 = 0\n  hist = 1\n  n = 1 + (hist.pop() ?? 0)\n}}\n"
    );
    let got = codes(&src);
    assert!(
        got.iter().all(|c| !c.starts_with("D-PROC-IN-EXPRESSION")),
        "{got:#?}"
    );
}

/// A scene's ring named through the scene (sokoban's
/// `Level.history.pop()`), inside an expression.
#[test]
fn a_scene_qualified_pop_inside_arithmetic_is_refused() {
    let src = "var n: u8 = 0\nscene Level {\n  history: ring<u8, 4>\n  yield\n}\nproc w() {\n  n = 1 + (Level.history.pop() ?? 0)\n}\nstart Level\n";
    let got = codes(src);
    assert!(
        got.iter().any(|c| c.starts_with("D-PROC-IN-EXPRESSION")),
        "{got:#?}"
    );
}

/// The same written whole stands.
#[test]
fn a_scene_qualified_pop_as_a_whole_let_stands() {
    clean(
        "var n: u8 = 0\nscene Level {\n  history: ring<u8, 4>\n  yield\n}\nproc w() {\n  let m = Level.history.pop() else {\n    return\n  }\n  n = m\n}\nstart Level\n",
    );
}

/// A local ring with no global of its name.
#[test]
fn a_local_rings_pop_inside_arithmetic_is_refused() {
    let src = "var n: u8 = 0\nproc w() {\n  var h: ring<u8, 2> = []\n  h.push(1)\n  n = 1 + (h.pop() ?? 0)\n}\n";
    let got = codes(src);
    assert!(
        got.iter().any(|c| c.starts_with("D-PROC-IN-EXPRESSION")),
        "{got:#?}"
    );
}

/// `return p()` and `return hist.pop() ?? 0` in a proc: judged alike.
#[test]
fn a_return_of_a_proc_call_and_of_a_pop_are_judged_alike() {
    let call = codes(&format!(
        "{HIST}proc twice() -> u8 {{\n  n = 2\n  return 2\n}}\nproc g() -> u8 {{\n  return twice()\n}}\n"
    ));
    let pop = codes(&format!(
        "{HIST}proc g() -> u8 {{\n  return hist.pop() ?? 0\n}}\n"
    ));
    assert_eq!(
        call.is_empty(),
        pop.is_empty(),
        "call {call:#?} pop {pop:#?}"
    );
}

/// A `return` is no whole right-hand side (03), so in a fn a returned pop
/// draws D-FN-IMPURE and D-PROC-IN-EXPRESSION, exactly as a returned proc
/// call already did: the same codes for both.
#[test]
fn a_fn_returning_a_pop_is_judged_as_one_returning_a_proc_call() {
    let name = |v: Vec<String>| -> Vec<String> {
        v.iter()
            .map(|c| c.split(' ').next().unwrap().to_owned())
            .collect()
    };
    let call = name(codes(&format!(
        "{HIST}proc twice() -> u8 {{\n  n = 2\n  return 2\n}}\nfn f() -> u8 {{\n  return twice()\n}}\n"
    )));
    let pop = name(codes(&format!(
        "{HIST}fn f() -> u8 {{\n  return hist.pop() ?? 0\n}}\n"
    )));
    assert_eq!(call, pop);
}

/// A pop in a guard's first clause: refused, and no longer hoisted (ruling
/// 7); `let m = hist.pop() else { … }` is the form that stands.
#[test]
fn a_pop_in_a_guards_first_clause_is_refused_unfixed() {
    refused_unfixed(&in_proc(
        "  guard let m = hist.pop() else {\n    return\n  }\n  n = m\n",
    ));
}

/// A chained pop inside an expression: hoisted, the `let` still chains.
#[test]
fn a_chained_pop_inside_arithmetic_hoists_clean() {
    let src = "var n: u8 = 0\nactor K 8x8 {\n  trail: ring<u8, 4>\n}\nproc w(b: K?) {\n  n = 1 + (b?.trail.pop() ?? 0)\n}\n";
    let ds = full(src);
    assert!(
        ds.len() == 1 && ds[0].code.name() == "D-PROC-IN-EXPRESSION",
        "{:#?}",
        codes(src)
    );
    if !ds[0].fixes.is_empty() {
        clean(&apply(src, &ds));
    }
}

/// An owner field ring's pop in a handler's `when`: conditional.
#[test]
fn a_pop_in_a_handlers_when_has_no_fix() {
    let src = "var n: u8 = 0\nproc e() {\n  emit Hit\n}\nactor K 8x8 {\n  trail: ring<u8, 4>\n  on Hit when (trail.pop() ?? 0) > 0 {\n    n = 1\n  }\n}\n";
    refused_unfixed(src);
}

/// `pop` on a pool is no ring write.
#[test]
fn an_owner_field_that_is_not_a_ring_draws_nothing() {
    let got = codes(
        "var n: u8 = 0\nactor K 8x8 {\n  trail: u8[4]\n  every frame {\n    n = 1 + trail[0]\n  }\n}\n",
    );
    assert!(got.is_empty(), "{got:#?}");
}
