//! The CFG checks: loops must wait or be bounded (04 ▸ 4. Waiting), code
//! after a diverging statement is unreachable, `wait 0` waits nothing, and
//! a constant-size tick over the write budget (04 ▸ 7).

fn diags(src: &str) -> Vec<(String, u32, u32)> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    let parses = [parse];
    ldh_check::check(&parses)
        .diagnostics
        .iter()
        .map(|d| (d.code.name().to_owned(), d.primary.line, d.primary.col))
        .collect()
}

#[track_caller]
fn expect(src: &str, code: &str, line: u32, col: u32) {
    let got = diags(src);
    assert!(
        got.iter()
            .any(|(c, l, k)| c == code && *l == line && *k == col),
        "want {code} at {line}:{col}, got {got:?}"
    );
}

#[track_caller]
fn lacks(src: &str, code: &str) {
    let got = diags(src);
    assert!(
        !got.iter().any(|(c, _, _)| c == code),
        "want no {code}, got {got:?}"
    );
}

#[test]
fn a_while_without_max_in_a_fn_or_proc_is_unbounded() {
    expect(
        "fn f() -> u8 {\n  var i: u8 = 0\n  while i < 8 { i += 1 }\n  return i\n}\n",
        "D-LOOP-UNBOUNDED",
        3,
        3,
    );
    expect(
        "proc p() {\n  loop { break }\n}\n",
        "D-LOOP-UNBOUNDED",
        2,
        3,
    );
    lacks(
        "fn f() -> u8 {\n  var i: u8 = 0\n  while i < 8 max 8 { i += 1 }\n  return i\n}\n",
        "D-LOOP-UNBOUNDED",
    );
    lacks("proc p() {\n  repeat 3 { }\n}\n", "D-LOOP-UNBOUNDED");
}

#[test]
fn a_script_loop_with_a_path_that_skips_every_wait_is_reported() {
    expect(
        "var x: u8 = 0\nscene S {\n  loop {\n    if x > 1 { wait 1 }\n  }\n}\n",
        "D-LOOP-WITHOUT-WAIT",
        3,
        3,
    );
    expect(
        "var x: u8 = 0\ntask t() {\n  while x < 3 {\n    x += 1\n  }\n}\n",
        "D-LOOP-WITHOUT-WAIT",
        3,
        3,
    );
    expect(
        "var x: u8 = 0\nscene S {\n  loop {\n    if x > 1 { continue }\n    wait 1\n  }\n}\n",
        "D-LOOP-WITHOUT-WAIT",
        3,
        3,
    );
    lacks(
        "var x: u8 = 0\nscene S {\n  loop {\n    if x > 1 { wait 1 } else { yield }\n  }\n}\n",
        "D-LOOP-WITHOUT-WAIT",
    );
    lacks(
        "var x: u8 = 0\nscene S {\n  loop {\n    if x > 1 { break }\n    wait 1\n  }\n}\n",
        "D-LOOP-WITHOUT-WAIT",
    );
    // Bounded with max: a task's loop may skip waits.
    lacks(
        "var x: u8 = 0\ntask t() {\n  while x < 3 max 8 { x += 1 }\n  wait 1\n}\n",
        "D-LOOP-WITHOUT-WAIT",
    );
    // A task that waits counts as a wait.
    lacks(
        "task w() { wait 1 }\nscene S {\n  loop { await w() }\n}\n",
        "D-LOOP-WITHOUT-WAIT",
    );
}

#[test]
fn a_statement_after_goto_or_return_is_unreachable() {
    expect(
        "sfx coin\nscene T { wait 1 }\nscene S {\n  goto T\n  play coin\n}\n",
        "W-UNREACHABLE",
        5,
        3,
    );
    expect(
        "var x: u8 = 0\nproc p() {\n  return\n  x = 1\n}\n",
        "W-UNREACHABLE",
        4,
        3,
    );
    lacks(
        "var x: u8 = 0\nproc p() {\n  if x > 1 { return }\n  x = 1\n}\n",
        "W-UNREACHABLE",
    );
}

#[test]
fn wait_zero_waits_nothing() {
    expect("scene S {\n  wait 0\n}\n", "D-WAIT-ZERO", 2, 3);
    lacks("scene S {\n  wait 1\n}\n", "D-WAIT-ZERO");
}

#[test]
fn a_full_screen_blit_after_the_first_tick_exceeds_the_budget() {
    let src = "picture a 160x144 from \"a.png\"\nscene S {\n  blit(a, 0, 0)\n  wait press a\n  blit(a, 0, 0)\n  wait press a\n}\n";
    expect(src, "D-WRITES-EXCEED-BUDGET", 5, 3);
    // The first tick is behind the scene's implicit cut.
    lacks(
        "picture a 160x144 from \"a.png\"\nscene S {\n  blit(a, 0, 0)\n  wait press a\n}\n",
        "D-WRITES-EXCEED-BUDGET",
    );
    // Inside a cut, or opted in to tearing.
    lacks(
        "picture a 160x144 from \"a.png\"\nscene S {\n  wait press a\n  cut { blit(a, 0, 0) }\n}\n",
        "D-WRITES-EXCEED-BUDGET",
    );
    lacks(
        "picture a 160x144 from \"a.png\"\nscene S {\n  wait press a\n  allow tear { blit(a, 0, 0) }\n}\n",
        "D-WRITES-EXCEED-BUDGET",
    );
    // A small picture fits: 6 × 6 tiles, 36 + 6 × 5 = 66.
    lacks(
        "picture a 48x48 from \"a.png\"\nscene S {\n  wait press a\n  blit(a, 0, 0)\n}\n",
        "D-WRITES-EXCEED-BUDGET",
    );
}

/// The tick's charge includes the lane's group header H = 8 (rulings ▸
/// Twenty-fifth round 7), and the message prints it.
#[test]
fn the_charge_includes_the_group_header() {
    let src = "picture a 160x144 from \"a.png\"\nscene S {\n  wait press a\n  blit(a, 0, 0)\n}\n";
    let parses = [ldh_syntax::check("t.ldh", src)];
    let checked = ldh_check::check(&parses);
    let d = checked
        .diagnostics
        .iter()
        .find(|d| d.code.name() == "D-WRITES-EXCEED-BUDGET")
        .expect("over budget");
    assert_eq!(
        d.message,
        "blit a writes 360 bytes in 18 entries, 360 + 18 × 5 + 8 = 458 in one tick; the budget is 170 outside a cut"
    );
    // Over B only with the header: a 128×64 picture is 16 × 8 tiles, 128
    // bytes in 8 entries, 128 + 8 × 5 = 168 without H and 176 with it.
    let near = "picture a 128x64 from \"a.png\"\nscene S {\n  wait press a\n  blit(a, 0, 0)\n}\n";
    expect(near, "D-WRITES-EXCEED-BUDGET", 4, 3);
}
