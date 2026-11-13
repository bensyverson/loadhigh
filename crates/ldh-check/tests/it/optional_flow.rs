//! D-OPTIONAL-UNCHECKED (03 ▸ Optional references; 08; checker gap audit
//! unit 6, leaf `6rUrBq`): a field read or written through a local or
//! parameter of type `Kind?` that is not narrowed. 03's narrowing forms
//! are `let s = … else { }`, `if let s = … { }`, `match` and `if s != none
//! { … s … }` within its block; question 223's other forms are ruled
//! (option (a), flow typing as TypeScript's) and tested in flow_typing.rs.

fn all(src: &str) -> Vec<String> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    let parses = [parse];
    ldh_check::check(&parses)
        .diagnostics
        .iter()
        .map(|d| {
            format!(
                "{}:{} {}: {} | {}",
                d.primary.line,
                d.primary.col,
                d.code.name(),
                d.message,
                d.remedy.as_deref().unwrap_or("")
            )
        })
        .collect()
}

/// A single kind Ball and a pooled kind Shot.
const DECLS: &str = "actor Ball 8x8 {
  vx: i8 = 0
}
actor Shot 8x8 {
  vx: i8 = 0
}
pool shots: Shot[4]
var flag: bool = false
";

fn with(body: &str) -> String {
    format!("{DECLS}{body}")
}

/// The remedy names a spawn only where a spawn bound the name (rulings ▸
/// Forty-seventh round 7, leaf `UdWh4z`), and leads with it there; every
/// other remedy offers the access's chain form, `chain`, a write's before
/// `if let b` and a read's default after it (the optional-chaining design ▸
/// P10, leaf `5MZetN`; before, every remedy was `if let b` and `guard let
/// b`, Forty-eighth round 22, leaf `VFAGKn`).
fn refused(at: &str, name: &str, reason: &str, chain: &str) -> String {
    let read = chain.contains(" ?? ");
    let remedy = match (reason.starts_with("spawn"), read) {
        (true, true) => format!(
            "unwrap it: if let {name} {{ … }}, or guard let {name} else {{ … }}, or use spawn … else {{ }}, or give a default: {chain}"
        ),
        (true, false) => format!(
            "unwrap it: if let {name} {{ … }}, or guard let {name} else {{ … }}, or use spawn … else {{ }}, or chain it, skipped when none: {chain}"
        ),
        (false, true) => format!("unwrap it: if let {name} {{ … }}, or give a default: {chain}"),
        (false, false) => {
            format!("chain it, skipped when none: {chain}, or unwrap it: if let {name} {{ … }}")
        }
    };
    format!("{at} D-OPTIONAL-UNCHECKED: {name} may be none here ({reason}) | {remedy}")
}

fn clean(src: &str) {
    assert_eq!(all(src), Vec::<String>::new(), "{src}");
}

#[test]
fn the_audit_probe_a_spawned_local_written_unchecked_is_refused() {
    let src = with("scene Main {\n  let b = spawn Ball(pos: (8, 8))\n  b.vx = 2\n}\n");
    assert_eq!(
        all(&src),
        vec![refused("11:3", "b", "spawn of Ball can fail", "b?.vx = 2")]
    );
}

#[test]
fn the_audit_probe_a_declared_optional_written_unchecked_is_refused() {
    let src = with("scene Main {\n  var t: Ball? = none\n  t.vx = 2\n}\n");
    assert_eq!(
        all(&src),
        vec![refused("11:3", "t", "its type is Ball?", "t?.vx = 2")]
    );
}

#[test]
fn a_spawn_into_a_pool_names_the_pool() {
    let src = with("scene Main {\n  let s = spawn Shot(pos: (8, 8))\n  let v = s.vx\n}\n");
    assert_eq!(
        all(&src),
        vec![refused(
            "11:11",
            "s",
            "spawn in shots can fail",
            "s?.vx ?? 0"
        )]
    );
}

#[test]
fn an_optional_parameter_read_unchecked_is_refused() {
    let src = with("var g: i8 = 0\nproc p(b: Ball?) {\n  g = b.vx\n}\n");
    assert_eq!(
        all(&src),
        vec![refused("11:7", "b", "its type is Ball?", "b?.vx ?? 0")]
    );
}

#[test]
fn the_else_branch_of_a_none_test_is_not_narrowed() {
    let src = with(
        "proc p(b: Ball?) {\n  if b != none {\n    b.vx = 1\n  } else {\n    b.vx = 2\n  }\n}\n",
    );
    assert_eq!(
        all(&src),
        vec![refused("13:5", "b", "its type is Ball?", "b?.vx = 2")]
    );
}

#[test]
fn narrowing_ends_with_its_block() {
    let src = with("proc p(b: Ball?) {\n  if b != none {\n    b.vx = 1\n  }\n  b.vx = 2\n}\n");
    assert_eq!(
        all(&src),
        vec![refused("13:3", "b", "its type is Ball?", "b?.vx = 2")]
    );
}

#[test]
fn each_unchecked_access_is_reported() {
    let src = with("proc p(b: Ball?) {\n  b.vx = 1\n  b.vx += 1\n}\n");
    assert_eq!(
        all(&src),
        vec![
            refused("10:3", "b", "its type is Ball?", "b?.vx = 1"),
            refused("11:3", "b", "its type is Ball?", "b?.vx += 1"),
        ]
    );
}

#[test]
fn pin_let_else_and_if_let_narrow() {
    clean(&with(
        "scene Main {\n  let b = spawn Ball(pos: (8, 8)) else { return }\n  b.vx = 2\n  let o = spawn Shot(pos: (8, 8))\n  if let s = o {\n    s.vx = 1\n  }\n}\n",
    ));
}

#[test]
fn pin_a_none_test_narrows_its_block_and_and_chains() {
    clean(&with(
        "proc p(b: Ball?) {\n  if b != none {\n    b.vx = 1\n    if flag { b.vx = 2 }\n  }\n  if none != b { b.vx = 3 }\n  if flag && b != none { b.vx = 4 }\n  if b != none && b.vx > 0 { b.vx = 5 }\n}\n",
    ));
}

/// Question 223's forms, ruled option (a) (rulings ▸ Forty-eighth round
/// 7, leaf `U2NIKF`): an early return, a while, an else that leaves and an
/// assignment of a reference narrow; a name lent to an `inout` may be none
/// after. Before the ruling every form here was read as checked, and this
/// test was `pin_forms_03_does_not_state_are_read_as_checked`, all clean.
#[test]
fn question_223_forms_narrow_and_a_lent_name_does_not() {
    assert_eq!(
        all(&with(
            "proc q(inout t: Ball?) { }\nproc p(b: Ball?, d: Ball?, f: Ball, h: Ball?) {\n  if b == none { return }\n  b.vx = 1\n  var c: Ball? = h\n  while c != none max 4 {\n    c.vx = 1\n    c = none\n  }\n  if d != none { } else { return }\n  d.vx = 1\n  var e: Ball? = none\n  e = f\n  e.vx = 1\n  var g: Ball? = none\n  q(&g)\n  g.vx = 1\n}\n",
        )),
        vec![refused("25:3", "g", "its type is Ball?", "g?.vx = 1")]
    );
}

#[test]
fn pin_a_reference_that_is_not_optional_checks_clean() {
    clean(&with(
        "proc p(b: Ball) {\n  b.vx = 1\n}\nscene Main {\n  for s in shots {\n    s.vx = 2\n  }\n}\n",
    ));
}

#[test]
fn an_if_expressions_else_value_is_not_narrowed() {
    let src = with("proc p(b: Ball?) {\n  let v: i8 = if b != none { b.vx } else { b.vx }\n}\n");
    assert_eq!(
        all(&src),
        vec![refused("10:44", "b", "its type is Ball?", "b?.vx ?? 0")]
    );
}

#[test]
fn an_else_if_branch_is_narrowed_by_its_own_test_only() {
    let src = with(
        "proc p(b: Ball?, c: Ball?) {\n  if b != none {\n    b.vx = 1\n  } else if c != none {\n    c.vx = 1\n    b.vx = 2\n  }\n}\n",
    );
    assert_eq!(
        all(&src),
        vec![refused("14:5", "b", "its type is Ball?", "b?.vx = 2")]
    );
}

#[test]
fn an_optional_protocol_reference_is_judged_too() {
    let src = with(
        "protocol Fast { vx: i8 }\nactor Jet: Fast 8x8 {\n  vx: i8 = 0\n}\nproc p(f: Fast?) {\n  f.vx = 1\n}\n",
    );
    assert_eq!(
        all(&src),
        vec![refused("14:3", "f", "its type is Fast?", "f?.vx = 1")]
    );
}

#[test]
fn pin_an_if_expression_narrows_its_then_value() {
    clean(&with(
        "proc p(b: Ball?) {\n  let v: i8 = if b != none { b.vx } else { 0 }\n}\n",
    ));
}

/// `b.alive` narrows (question 280); a handler's `if let` binds; after a
/// match whose `none =>` arm falls through, `c` may be none (question 223
/// ruled, leaf `U2NIKF`). Before the ruling the last access was read as
/// checked, and this test, `pin_alive_a_handler_guard_and_match_are_read_as_checked`,
/// was clean.
/// The last case was a `match c` whose `none =>` arm fell through; rulings
/// ▸ Sixty-first round 1 refuses that arm, so it is an `if let` now.
#[test]
fn alive_a_handler_binding_and_an_unwrap_that_falls_through() {
    assert_eq!(
        all(&with(
            "actor Seeker 8x8 {\n  target: Ball? = none\n  every frame {\n    let t = target\n    if let u = t { u.vx = 1 }\n  }\n}\nproc p(b: Ball?, c: Ball?) {\n  if b.alive { b.vx = 1 }\n  if let c { c.vx = 1 }\n  c.vx = 2\n}\n",
        )),
        vec![refused("19:3", "c", "its type is Ball?", "c?.vx = 2")]
    );
}

/// The fastest of three checks of `src`.
fn time(src: &str) -> std::time::Duration {
    let parses = [ldh_syntax::check("t.ldh", src)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    (0..3)
        .map(|_| {
            let t = std::time::Instant::now();
            let _ = ldh_check::check(&parses);
            t.elapsed()
        })
        .min()
        .expect("three runs")
}

#[test]
#[ignore = "pre-release: a timing bound, which needs a quiet core"]
fn prerelease_many_optional_locals_and_none_tests_are_linear() {
    // n optional locals, each tested, narrowed in nested ifs, then read
    // unchecked once: one walk of each body.
    let mk = |n: usize| {
        let mut s = String::from(DECLS);
        s.push_str("proc p() {\n");
        for k in 0..n {
            s.push_str(&format!(
                "  let b{k} = spawn Shot(pos: (8, 8))\n  if b{k} != none {{\n    if flag {{\n      b{k}.vx = 1\n    }}\n  }}\n  b{k}.vx = 2\n"
            ));
        }
        s.push_str("}\n");
        s
    };
    let (small, large) = (mk(200), mk(800));
    assert_eq!(all(&small).len(), 200);
    let (a, b) = (time(&small), time(&large));
    let a = a.max(std::time::Duration::from_millis(2));
    assert!(b.as_secs_f64() <= a.as_secs_f64() * 8.0, "{a:?} then {b:?}");
}
