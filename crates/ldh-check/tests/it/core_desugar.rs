//! The desugarer (design part 12 ▸ The sugar table): a golden of the Core
//! for each "rewrite" row, origins included, and the surface diagnostics it
//! reports in today's checker's words. The format is core/print.rs's: a
//! statement line ends with its origin after `--`, and a node that is not
//! plainly its own CST node prints as `«node | origin»`.

use ldh_check::core_lang::debug::{desugar_diagnostics, desugared};

fn core(src: &str) -> String {
    let parses = [ldh_syntax::check("t.ldh", src)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    desugared(&parses).0
}

/// The body of the one callable or owner in `src` whose header line starts
/// with `head`, as printed.
fn body(src: &str, head: &str) -> String {
    let all = core(src);
    let start = all
        .find(&format!("\n{head}"))
        .map(|i| i + 1)
        .or_else(|| all.starts_with(head).then_some(0))
        .unwrap_or_else(|| panic!("no {head} in\n{all}"));
    let rest = &all[start..];
    let end = rest.find("\n}\n").map_or(rest.len(), |i| i + 3);
    rest[..end].to_owned()
}

fn diags(src: &str) -> Vec<String> {
    let parses = [ldh_syntax::check("t.ldh", src)];
    desugar_diagnostics(&parses)
        .iter()
        .map(|d| {
            format!(
                "{} {}:{} {}",
                d.code.name(),
                d.primary.start,
                d.primary.end,
                d.message
            )
        })
        .collect()
}

/// Today's checker's diagnostics of `codes`, in the same form.
fn checker_diags(src: &str, codes: &[&str]) -> Vec<String> {
    let parses = [ldh_syntax::check("t.ldh", src)];
    ldh_check::check(&parses)
        .diagnostics
        .iter()
        .filter(|d| codes.contains(&d.code.name()))
        .map(|d| {
            format!(
                "{} {}:{} {}",
                d.code.name(),
                d.primary.start,
                d.primary.end,
                d.message
            )
        })
        .collect()
}

// ---- x op= e, e pure ------------------------------------------------------------

#[test]
fn compound_assignment_reads_the_place_as_a_copy() {
    let src = "var x: u8 = 0\nproc f() {\n  x += 2\n}\n";
    assert_eq!(
        body(src, "proc f"),
        "proc f() {\n  x = «(«x | hidden copy \"x\" from compound-assign» + 2) | hidden compound-operator \"x += 2\" from compound-assign»  -- Assign \"x += 2\" from compound-assign\n}\n"
    );
}

#[test]
fn compound_assignment_evaluates_an_index_once_in_a_hidden_local() {
    let src =
        "record R { hp: u8 }\nvar a: R[4]\nvar i: u8 = 0\nproc f() {\n  a[i + 1].hp += 2\n}\n";
    assert_eq!(
        body(src, "proc f"),
        "proc f() {\n  let «%0 | hidden temporary \"i + 1\" from compound-assign» = (i + 1)  -- hidden temporary \"i + 1\" from compound-assign\n  a[«%0 | hidden temporary \"i + 1\" from compound-assign»].hp = «(«a[«%0 | hidden temporary \"i + 1\" from compound-assign»].hp | hidden copy \"a[i + 1].hp\" from compound-assign» + 2) | hidden compound-operator \"a[i + 1].hp += 2\" from compound-assign»  -- Assign \"a[i + 1].hp += 2\" from compound-assign\n}\n"
    );
}

#[test]
fn compound_assignment_copies_a_name_index_without_a_local() {
    // The copied index is a hidden copy of its own span (leaf Gq9lnJ): it
    // shared the copied place's origin, so the resolver, which records a
    // name by its origin, read the base `a` as `i`.
    let src = "var a: u8[4]\nvar i: u8 = 0\nproc f() {\n  a[i] -= 1\n}\n";
    assert_eq!(
        body(src, "proc f"),
        "proc f() {\n  a[i] = «(«a[«i | hidden copy \"i\" from compound-assign»] | hidden copy \"a[i]\" from compound-assign» - 1) | hidden compound-operator \"a[i] -= 1\" from compound-assign»  -- Assign \"a[i] -= 1\" from compound-assign\n}\n"
    );
}

// ---- x op= e and x = e, e effectful ---------------------------------------------

#[test]
fn an_awaited_right_side_runs_before_the_place_is_read() {
    let src = "var x: u8 = 0\ntask t() -> u8 {\n  wait 1\n  return 1\n}\ntask f() {\n  x += await t()\n}\n";
    assert_eq!(
        body(src, "task f"),
        "task f() {\n  let «%0 | hidden temporary \"await t()\" from effectful-right» = await t()  -- hidden temporary \"await t()\" from effectful-right\n  x = «(«x | hidden copy \"x\" from effectful-right» + «%0 | hidden temporary \"await t()\" from effectful-right») | hidden compound-operator \"x += await t()\" from effectful-right»  -- Assign \"x += await t()\" from effectful-right\n}\n"
    );
}

#[test]
fn a_proc_call_right_side_runs_first() {
    let src = "var x: u8 = 0\nproc p() -> u8 {\n  return 1\n}\nproc f() {\n  x *= p()\n}\n";
    assert_eq!(
        body(src, "proc f"),
        "proc f() {\n  let «%0 | hidden temporary \"p()\" from effectful-right» = p()  -- hidden temporary \"p()\" from effectful-right\n  x = «(«x | hidden copy \"x\" from effectful-right» * «%0 | hidden temporary \"p()\" from effectful-right») | hidden compound-operator \"x *= p()\" from effectful-right»  -- Assign \"x *= p()\" from effectful-right\n}\n"
    );
}

#[test]
fn a_plain_assignment_of_an_await_to_a_name_stays_one_statement() {
    let src = "var x: u8 = 0\ntask t() -> u8 {\n  wait 1\n  return 1\n}\ntask f() {\n  x = await t()\n}\n";
    assert_eq!(
        body(src, "task f"),
        "task f() {\n  x = await t()  -- Assign \"x = await t()\"\n}\n"
    );
}

#[test]
fn a_plain_assignment_of_an_await_to_an_indexed_place_runs_the_wait_first() {
    let src = "var a: u8[4]\nvar i: u8 = 0\ntask t() -> u8 {\n  wait 1\n  return 1\n}\ntask f() {\n  a[i] = await t()\n}\n";
    assert_eq!(
        body(src, "task f"),
        "task f() {\n  let «%0 | hidden temporary \"await t()\" from effectful-right» = await t()  -- hidden temporary \"await t()\" from effectful-right\n  a[i] = «%0 | hidden temporary \"await t()\" from effectful-right»  -- Assign \"a[i] = await t()\" from effectful-right\n}\n"
    );
}

// ---- writes through a chain -----------------------------------------------------

const BALL: &str =
    "actor Ball 8x8 {\n  hp: u8 = 3\n  next: Ball? = none\n  wait 1\n}\nvar b: Ball? = none\n";

#[test]
fn a_compound_write_through_a_chain_is_an_if_let() {
    let src = format!("{BALL}proc f() {{\n  b?.hp -= 1\n}}\n");
    assert_eq!(
        body(&src, "proc f"),
        "proc f() {\n  if  -- Assign \"b?.hp -= 1\" from chain-write\n  | let «%0 | hidden temporary \"b\" from chain-write» = «b | hidden copy \"b\" from chain-write» [hidden copy \"b\" from chain-write] {\n    «%0.hp | Place \"b?.hp\" from chain-write» = «(«%0.hp | hidden copy \"b?.hp\" from chain-write» - 1) | hidden compound-operator \"b?.hp -= 1\" from chain-write»  -- hidden copy \"b?.hp -= 1\" from chain-write\n  }\n}\n"
    );
}

#[test]
fn a_write_through_two_links_tests_each_in_one_if() {
    // One core `if` with a clause per link, run in order, so the tree
    // stays flat however long the chain (review rv42 B1; this golden held
    // one nested `if` per link before).
    let src = format!("{BALL}proc f() {{\n  b?.next?.hp = 3\n}}\n");
    assert_eq!(
        body(&src, "proc f"),
        "proc f() {\n  if  -- Assign \"b?.next?.hp = 3\" from chain-write\n  | let «%0 | hidden temporary \"b\" from chain-write» = «b | hidden copy \"b\" from chain-write» [hidden copy \"b\" from chain-write], let «%1 | hidden temporary \"b?.next\" from chain-write» = «%0.next | hidden copy \"b?.next\" from chain-write» [hidden copy \"b?.next\" from chain-write] {\n    «%1.hp | Place \"b?.next?.hp\" from chain-write» = 3  -- hidden copy \"b?.next?.hp = 3\" from chain-write\n  }\n}\n"
    );
}

#[test]
fn an_effectful_right_side_runs_before_the_chain_is_tested() {
    let src = format!("{BALL}proc p() -> u8 {{\n  return 1\n}}\nproc f() {{\n  b?.hp = p()\n}}\n");
    assert_eq!(
        body(&src, "proc f"),
        "proc f() {\n  let «%0 | hidden temporary \"p()\" from chain-write» = p()  -- hidden temporary \"p()\" from chain-write\n  if  -- Assign \"b?.hp = p()\" from chain-write\n  | let «%1 | hidden temporary \"b\" from chain-write» = «b | hidden copy \"b\" from chain-write» [hidden copy \"b\" from chain-write] {\n    «%1.hp | Place \"b?.hp\" from chain-write» = «%0 | hidden temporary \"p()\" from chain-write»  -- hidden copy \"b?.hp = p()\" from chain-write\n  }\n}\n"
    );
}

/// A call statement through a chain does nothing when a link is none
/// (03:41), as a write does: one core `if` with a clause per link, the
/// call on the last link's hidden local (review rv43 M4).
#[test]
fn a_call_statement_through_a_chain_is_an_if_let() {
    let src = format!(
        "actor Box 8x8 {{\n  q: ring<u8, 4>\n  wait 1\n}}\n{BALL}var bx: Box? = none\nproc f() {{\n  bx?.q.push(1)\n}}\n"
    );
    assert_eq!(
        body(&src, "proc f"),
        "proc f() {\n  if  -- CallStmt \"bx?.q.push(1)\" from chain-write\n  | let «%0 | hidden temporary \"bx\" from chain-write» = «bx | hidden copy \"bx\" from chain-write» [hidden copy \"bx\" from chain-write] {\n    ««%0.q.push | Place \"bx?.q.push\" from chain-write»(1) | hidden copy \"bx?.q.push(1)\" from chain-write»  -- hidden copy \"bx?.q.push(1)\" from chain-write\n  }\n}\n"
    );
}

/// A test's `set` through a chain, as the corpus's
/// `set walkers[0]?.squashed = true` (fixtures/programs/plat.ldh:208), is
/// the `if let` of a chain write around the `set`.
#[test]
fn a_tests_set_through_two_links_is_an_if_let() {
    let src = format!("{BALL}test T1 \"t\" {{\n  set b?.next?.hp = 3\n}}\n");
    assert_eq!(
        body(&src, "test T1"),
        "test T1 {\n  if  -- TestStmt \"set b?.next?.hp = 3\" from chain-write\n  | let «%0 | hidden temporary \"b\" from chain-write» = «b | hidden copy \"b\" from chain-write» [hidden copy \"b\" from chain-write], let «%1 | hidden temporary \"b?.next\" from chain-write» = «%0.next | hidden copy \"b?.next\" from chain-write» [hidden copy \"b?.next\" from chain-write] {\n    set «%1.hp | Place \"b?.next?.hp\" from chain-write» = 3  -- hidden copy \"set b?.next?.hp = 3\" from chain-write\n  }\n}\n"
    );
}

#[test]
fn rand_and_a_rings_pop_run_before_the_chain_is_tested() {
    // Rulings ▸ Fifty-sixth round 1: the random stream and the ring change
    // the same way whether `b` is there or not.
    let src = format!(
        "{BALL}var q: ring<u8, 4>\nproc f() {{\n  b?.hp = rand(1, 6)\n  b?.hp += q.pop() ?? 0\n}}\n"
    );
    let got = body(&src, "proc f");
    assert!(
        got.starts_with("proc f() {\n  let «%0 | hidden temporary \"rand(1, 6)\" from chain-write» = rand(1, 6)  -- hidden temporary \"rand(1, 6)\" from chain-write\n  if  -- Assign \"b?.hp = rand(1, 6)\" from chain-write\n"),
        "{got}"
    );
    assert!(
        got.contains("\n  let «%2 | hidden temporary \"q.pop() ?? 0\" from chain-write» = (q.pop() ?? 0)  -- hidden temporary \"q.pop() ?? 0\" from chain-write\n  if  -- Assign \"b?.hp += q.pop() ?? 0\" from chain-write\n"),
        "{got}"
    );
}

#[test]
fn rand_into_an_indexed_place_runs_first() {
    let src = "var a: u8[4]\nvar i: u8 = 0\nproc f() {\n  a[i] = rand(1, 6)\n}\n";
    assert!(
        body(src, "proc f").contains(
            "  let «%0 | hidden temporary \"rand(1, 6)\" from effectful-right» = rand(1, 6)"
        ),
        "{}",
        body(src, "proc f")
    );
}

#[test]
fn a_streams_rand_into_an_indexed_place_runs_first() {
    // As `rand` does (04 ▸ 6, `rand` streams: `bag.rand` is `rand` on
    // another stream; leaf hNndjM).
    let src =
        "rng bag seeded 7\nvar a: u8[4]\nvar i: u8 = 0\nproc f() {\n  a[i] = bag.rand(1, 6)\n}\n";
    assert!(
        body(src, "proc f").contains(
            "  let «%0 | hidden temporary \"bag.rand(1, 6)\" from effectful-right» = bag.rand(1, 6)"
        ),
        "{}",
        body(src, "proc f")
    );
}

// ---- clamp ----------------------------------------------------------------------

#[test]
fn clamp_is_min_of_max() {
    let src = "var v: u8 = 0\nproc f() {\n  let y = clamp(v, 1, 9)\n}\n";
    assert_eq!(
        body(src, "proc f"),
        "proc f() {\n  let y = ««min | hidden copy \"clamp(v, 1, 9)\" from clamp»(«max(v, 1) | hidden copy \"clamp(v, 1, 9)\" from clamp», 9) | CallExpr \"clamp(v, 1, 9)\" from clamp»  -- LetStmt \"let y = clamp(v, 1, 9)\"\n}\n"
    );
}

// ---- if let NAME, let … else ----------------------------------------------------

#[test]
fn if_let_name_unwraps_in_place() {
    let src = format!("{BALL}proc f() {{\n  if let b {{\n    kill b\n  }}\n}}\n");
    assert_eq!(
        body(&src, "proc f"),
        "proc f() {\n  if  -- IfStmt \"if let b {…\"\n  | unwrap let «b | hidden copy \"let b\" from unwrap-in-place» = «b | hidden copy \"let b\" from unwrap-in-place» [UnwrapClause \"let b\" from unwrap-in-place] {\n    kill b  -- KillStmt \"kill b\"\n  }\n}\n"
    );
}

#[test]
fn let_else_is_a_one_clause_guard() {
    // The clause is a hidden copy of the statement, whose CST link the
    // guard carries (review rv43: the two shared it).
    let src = format!("{BALL}proc f() {{\n  let c = b else {{\n    return\n  }}\n  kill c\n}}\n");
    assert_eq!(
        body(&src, "proc f"),
        "proc f() {\n  guard let c = b [hidden copy \"let c = b else {…\" from let-else] else {  -- LetStmt \"let c = b else {…\" from let-else\n    return  -- ReturnStmt \"return\"\n  }\n  kill c  -- KillStmt \"kill c\"\n}\n"
    );
}

// ---- destructuring --------------------------------------------------------------

#[test]
fn a_destructuring_is_one_statement() {
    let src = "var gx: u8 = 0\nvar gy: u8 = 0\nproc f() {\n  let (a, b) = (gy, gx)\n}\n";
    assert_eq!(
        body(src, "proc f"),
        "proc f() {\n  let (a, b) = (gy, gx)  -- LetStmt \"let (a, b) = (gy, gx)\" from destructure\n}\n"
    );
}

#[test]
fn a_vector_destructuring_reads_a_hidden_whole() {
    let src = "var p: v2 = (1, 2)\nproc f() {\n  let (a, b): v2 = p\n}\n";
    assert_eq!(
        body(src, "proc f"),
        "proc f() {\n  let «%0 | hidden temporary \"(a, b)\" from vector-destructure»: v2 = p  -- LetStmt \"let (a, b): v2 = p\" from vector-destructure\n  let a = ««%0 | hidden temporary \"(a, b)\" from vector-destructure».x | hidden copy \"a\" from vector-destructure»  -- hidden copy \"a\" from vector-destructure\n  let b = ««%0 | hidden temporary \"(a, b)\" from vector-destructure».y | hidden copy \"b\" from vector-destructure»  -- hidden copy \"b\" from vector-destructure\n}\n"
    );
}

#[test]
fn a_destructuring_component_count_is_reported_as_today() {
    let src = "proc f() {\n  let (a, b) = (1, 2, 3)\n}\n";
    let want = checker_diags(src, &["D-TYPE-MISMATCH"]);
    assert_eq!(want.len(), 1, "{want:?}");
    assert_eq!(diags(src), want);
}

#[test]
fn a_let_else_destructuring_component_count_is_reported_as_today() {
    // Review rv42 m1: the let-else row lost today's count error.
    let src = "proc f() {\n  let (a, b) = (1, 2, 3) else {\n    return\n  }\n}\n";
    let want = checker_diags(src, &["D-TYPE-MISMATCH"]);
    assert_eq!(want.len(), 1, "{want:?}");
    assert_eq!(diags(src), want);
}

// ---- top-level constants --------------------------------------------------------

#[test]
fn an_untyped_top_level_let_is_its_literal_at_each_use() {
    let src = "let K = 2\nlet N = -3\nvar x: i8 = 0\nproc f() {\n  x = K + N\n}\n";
    assert_eq!(
        body(src, "proc f"),
        "proc f() {\n  x = («2 | NameRef \"K\" from constant» + «-3 | NameRef \"N\" from constant»)  -- Assign \"x = K + N\"\n}\n"
    );
}

#[test]
fn a_constant_folded_from_literals_and_constants_is_its_value_at_each_use() {
    // Rulings ▸ Fifty-sixth round 2: folded exactly as literals alone are
    // (04:82); a typed `let`, a call and a cycle stay names.
    let src = "let S = 60 * 4\nlet B = S\nlet N = -(S - 250)\nlet T: u8 = 3\nlet C = T + 1\nfn g() -> u8 {\n  return 1\n}\nlet D = g()\nlet P = Q\nlet Q = P\nvar x: u16 = 0\nproc f() {\n  x = S + B\n  x = N\n  x = C + D + P\n}\n";
    assert_eq!(
        body(src, "proc f"),
        "proc f() {\n  x = («240 | NameRef \"S\" from constant» + «240 | NameRef \"B\" from constant»)  -- Assign \"x = S + B\"\n  x = «10 | NameRef \"N\" from constant»  -- Assign \"x = N\"\n  x = ((C + D) + P)  -- Assign \"x = C + D + P\"\n}\n"
    );
}

#[test]
fn a_local_hides_a_constant_of_its_name() {
    let src = "let K = 2\nvar x: u8 = 0\nproc f() {\n  let K = 5\n  x = K\n}\n";
    assert!(body(src, "proc f").contains("  x = K  -- Assign"));
}

// ---- arguments: defaults and labels ---------------------------------------------

#[test]
fn a_left_out_argument_is_its_default() {
    let src = "proc take(a: u8, k: u8 = 1) {\n}\nproc f() {\n  take(3)\n}\n";
    assert_eq!(
        body(src, "proc f"),
        "proc f() {\n  take(3, «default(take.k) | hidden default-ref \"take(3)\" from default»)  -- CallStmt \"take(3)\"\n}\n"
    );
}

#[test]
fn a_left_out_record_field_is_its_default() {
    let src = "record P { x: u8, y: u8 = 2 }\nproc f() {\n  let p = P(x: 1)\n}\n";
    assert_eq!(
        body(src, "proc f"),
        "proc f() {\n  let p = «P(1, «default(P.y) | hidden default-ref \"P(x: 1)\" from default») | CallExpr \"P(x: 1)\" from labels»  -- LetStmt \"let p = P(x: 1)\"\n}\n"
    );
}

#[test]
fn labeled_arguments_go_in_parameter_order() {
    let src = "proc g(a: u8, b: u8) {\n}\nproc f() {\n  g(b: 1, a: 2)\n}\n";
    assert_eq!(
        body(src, "proc f"),
        "proc f() {\n  «g(2, 1) | CallStmt \"g(b: 1, a: 2)\" from labels»  -- CallStmt \"g(b: 1, a: 2)\"\n}\n"
    );
}

#[test]
fn a_spawn_keeps_its_written_arguments_each_resolved_to_its_field() {
    let src = format!("{BALL}proc f() {{\n  spawn Ball(next: none, 5)\n  spawn Ball(4)\n}}\n");
    let got = body(&src, "proc f");
    assert!(
        got.contains("«spawn Ball(next: none, ?: 5) | SpawnStmt \"spawn Ball(next: none, 5)\" from spawn-args»"),
        "{got}"
    );
    assert!(
        got.contains("«spawn Ball(hp: 4) | SpawnStmt \"spawn Ball(4)\" from spawn-args»"),
        "{got}"
    );
}

#[test]
fn a_spawn_statement_keeps_its_pool() {
    // Review rv42 M4: the statement lost its pool; the expression kept it.
    let src = format!(
        "{BALL}pool bs: Ball[4]\nproc f() {{\n  spawn Ball(hp: 2) in bs else {{\n    return\n  }}\n  b = spawn Ball(hp: 2) in bs\n}}\n"
    );
    assert_eq!(
        body(&src, "proc f"),
        "proc f() {\n  «spawn Ball(hp: 2) in bs | SpawnStmt \"spawn Ball(hp: 2) in bs else {…\" from spawn-args» else {  -- SpawnStmt \"spawn Ball(hp: 2) in bs else {…\"\n    return  -- ReturnStmt \"return\"\n  }\n  b = spawn Ball(hp: 2) in bs  -- Assign \"b = spawn Ball(hp: 2) in bs\"\n}\n"
    );
}

#[test]
fn the_argument_diagnostics_are_worded_as_today() {
    let src = "proc g(a: u8, b: u8, c: u8 = 0) {\n}\nrecord P { x: u8 }\nproc f() {\n  g(a: 1, 2)\n  g(1, a: 2, b: 3)\n  g(1)\n  g(1, 2, 3, 4)\n  g(1, z: 2)\n  let p = P(x: 1, x: 2)\n}\n";
    let want = checker_diags(
        src,
        &[
            "D-ARG-ORDER",
            "D-ARG-TWICE",
            "D-ARG-COUNT",
            "D-UNKNOWN-NAME",
        ],
    );
    assert!(want.len() >= 6, "{want:?}");
    let mut got = diags(src);
    got.sort();
    let mut want = want;
    want.sort();
    assert_eq!(got, want);
}

#[test]
fn a_spawn_reports_argument_order_and_twice_but_never_count() {
    let src = format!(
        "{BALL}proc f() {{\n  spawn Ball(hp: 1, 2)\n  spawn Ball(hp: 1, hp: 2)\n  spawn Ball()\n}}\n"
    );
    let mut want = checker_diags(&src, &["D-ARG-ORDER", "D-ARG-TWICE", "D-ARG-COUNT"]);
    assert_eq!(want.len(), 2, "{want:?}");
    let mut got = diags(&src);
    got.sort();
    want.sort();
    assert_eq!(got, want);
}

// ---- a test's set ---------------------------------------------------------------

#[test]
fn a_tests_set_is_a_place_and_a_value() {
    // From the resolver leaf: kept as a form, its place was never resolved.
    let src = "var x: u8 = 0\nscene S {\n  loop { yield }\n}\ntest T \"t\" in S {\n  set x = 2\n  tick 1\n}\n";
    let got = core(src);
    assert!(
        got.contains("  set x = 2  -- TestStmt \"set x = 2\"\n"),
        "{got}"
    );
}

// ---- loop -----------------------------------------------------------------------

#[test]
fn loop_is_while_true() {
    let src = "actor A 8x8 {\n  loop {\n    yield\n  }\n}\n";
    assert_eq!(
        body(src, "actor A"),
        "actor A {\n  while «true | hidden implied \"loop\" from loop» {  -- LoopStmt \"loop {…\" from loop\n    yield  -- YieldStmt \"yield\"\n  }\n}\n"
    );
}

// ---- scopes as today's checker keeps them (review rv42 M1-M3) -------------------

/// The desugarer's argument diagnostics of `src`, and today's checker's.
fn arg_diags_agree(src: &str) {
    let ours: Vec<String> = diags(src);
    let theirs = checker_diags(src, &["D-ARG-COUNT", "D-ARG-ORDER", "D-ARG-TWICE"]);
    assert_eq!(ours, theirs, "{src}");
}

#[test]
fn a_guards_else_block_does_not_see_its_binders() {
    let src = "let K = 2\nvar o: u8? = none\nvar x: u8 = 0\nproc f() {\n  guard let K = o else {\n    x = K\n    return\n  }\n  x = K\n}\n";
    let f = body(src, "proc f");
    assert_eq!(
        f.matches("x = «2 | NameRef \"K\" from constant»").count(),
        1,
        "{f}"
    );
    assert!(f.contains("  x = K  -- Assign"), "{f}");
    arg_diags_agree(
        "fn g(a: u8, b: u8) -> u8 {\n  return a\n}\nvar o: u8? = none\nvar x: u8 = 0\nproc f() {\n  guard let g = o else {\n    x = g(1)\n    return\n  }\n  x = g\n}\n",
    );
}

#[test]
fn a_handler_binds_its_payload_and_as_names_whatever_is_declared() {
    let src = "let K = 2\nscene S {\n  x: u8 = 0\n  on ping(K) {\n    x = K\n  }\n  emit ping(7)\n  loop { yield }\n}\n";
    assert!(body(src, "scene S").contains("x = K  -- Assign"));
    let src = "let p = 2\nactor B 8x8 { loop { yield } }\nactor A 8x8 {\n  hp: u8 = 3\n  on hit B as p { hp = p.hp }\n  loop { yield }\n}\n";
    assert!(body(src, "actor A").contains("hp = p.hp  -- Assign"));
}

#[test]
fn a_lone_name_in_a_match_arm_is_a_binder_whatever_is_declared() {
    let src = "let K = 2\nvar x: u8 = 0\nvar y: u8 = 0\nproc f() {\n  match x {\n    K => { y = K }\n  }\n}\n";
    assert!(body(src, "proc f").contains("y = K  -- Assign"));
    arg_diags_agree(
        "fn g(a: u8, b: u8) -> u8 {\n  return a\n}\nvar x: u8 = 0\nvar y: u8 = 0\nproc f() {\n  match x {\n    g => { y = g(1) }\n  }\n}\n",
    );
}
