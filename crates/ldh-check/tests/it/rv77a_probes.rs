//! Review rv77a's probes of commits 8086af14 (the walk's pattern rules and
//! five codes moved into the elaborator) and c7f2ec20 (the declaration
//! post-pass, six gap-only errors given codes). Each is
//! `#[ignore = "rv77a F<n>: ..."]` and red while its finding stands.

/// Every diagnostic of `src`, as `CODE :line message`.
fn diags(src: &str) -> Vec<String> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    let files = [parse];
    ldh_check::check(&files)
        .diagnostics
        .iter()
        .map(|d| format!("{} :{} {}", d.code.name(), d.primary.line, d.message))
        .collect()
}

const POOLED: &str = "actor Ball 8x8 {\n  vx: i8 = 0\n}\npool balls: Ball[4]\n";

/// A plain write to a pooled kind's field through the kind's name is
/// accepted: the walk gave D-NOT-SINGLE-KIND there (members.rs), 8086af14
/// made the code the elaborator's only (owners.rs ▸ elaborator_only), and
/// the elaborator gives it for a read (elab/members.rs) but not for an
/// assignment's place. `ldh run` of the scene form stops at tick 0 with
/// "a field read or written through an actor that is no longer live".
/// A compound `Ball.vx += 1` is still refused (it reads the field).
#[test]
#[ignore = "rv77a F1: a write to a pooled kind's field by its name is accepted"]
fn rv77a_f1_write_to_a_pooled_kinds_field_is_refused() {
    let cases = [
        format!("{POOLED}proc p() {{\n  Ball.vx = 1\n}}\n"),
        format!("{POOLED}scene S {{\n  Ball.vx = 1\n  loop {{ yield }}\n}}\nstart S\n"),
        format!("{POOLED}actor A 8x8 {{\n  every frame {{\n    Ball.vx = 2\n  }}\n}}\n"),
    ];
    let mut wrong = Vec::new();
    for src in &cases {
        let ds = diags(src);
        let want = "D-NOT-SINGLE-KIND";
        if ds.iter().filter(|d| d.starts_with(want)).count() != 1 {
            wrong.push(format!("{src}want one {want}, got {ds:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n\n"));
}

const DECLS: &str = "union Action { Fight(target: u8), Fire, Heal(target: u8), Run }\n\
                     enum Mood { calm, angry }\n";

/// A `match` or `if let` whose scrutinee is a call with a mistyped
/// argument, `ok(true)` of `fn ok(x: u8) -> Mood`, has a known type (the
/// callee's return type), and the walk judged its patterns against it.
/// The elaborator's `typed` refuses the call, so flow.rs ▸ match_stmt
/// runs `arm_rules(arms, None)` and skips `exhaustive_rule`, and
/// let_clause.rs runs the rules against Unknown: D-MATCH-NOT-EXHAUSTIVE,
/// D-PATTERN-MISSING-PAYLOAD, a qualified pattern's D-TYPE-MISMATCH and a
/// member's D-UNKNOWN-NAME are lost beside the argument's error, in the
/// same item. A local inferred from such a call (`let m = bad(1)`, `bad`'s
/// parameter of an undeclared type) loses them too. The walk gave each.
#[test]
#[ignore = "rv77a F2: a scrutinee that is a call with a refused argument loses the pattern rules"]
fn rv77a_f2_pattern_rules_judge_a_call_with_a_refused_argument() {
    let cases = [
        (
            format!(
                "{DECLS}fn ok(x: u8) -> Mood {{ return Mood.calm }}\nfn g() -> u8 {{\n  match ok(true) {{\n    .calm => {{ return 1 }}\n  }}\n  return 0\n}}\n"
            ),
            "D-MATCH-NOT-EXHAUSTIVE :6 match on Mood misses angry",
        ),
        (
            format!(
                "{DECLS}fn ok(x: u8) -> Action {{ return Action.Fire }}\nfn g() -> u8 {{\n  match ok(true) {{\n    .Heal => {{ return 1 }}\n    _ => {{ return 0 }}\n  }}\n}}\n"
            ),
            "D-PATTERN-MISSING-PAYLOAD :7 pattern .Heal matches no value: Action.Heal carries a payload (target: u8)",
        ),
        (
            format!(
                "{DECLS}fn ok(x: u8) -> Action {{ return Action.Fire }}\nfn g() -> u8 {{\n  if let Mood.calm = ok(true) {{ return 1 }}\n  return 0\n}}\n"
            ),
            "D-TYPE-MISMATCH :6 expected Action in an if let pattern, found Mood (Mood.calm)",
        ),
        (
            format!(
                "{DECLS}fn bad(z: Nosuch) -> Mood {{ return Mood.calm }}\nfn g() -> u8 {{\n  let m = bad(1)\n  match m {{\n    .calm => {{ return 1 }}\n  }}\n  return 0\n}}\n"
            ),
            "D-MATCH-NOT-EXHAUSTIVE :7 match on Mood misses angry",
        ),
    ];
    let mut wrong = Vec::new();
    for (src, want) in &cases {
        let ds = diags(src);
        if !ds.iter().any(|d| d == want) {
            wrong.push(format!("{src}want {want}\ngot {ds:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n\n"));
}

/// A plain `let` pattern is judged against Unknown (pattern_checks.rs ▸
/// let_rules passes None), so beside D-LET-REFUTABLE the walk's other
/// reports are lost: a qualified pattern of another type, a member the
/// value's enum lacks, a payload variant written bare, at the root or in
/// a tuple. Leaf I5Z9Su names the `for` case and asks for `let` too;
/// these are its `let` reproductions.
#[test]
#[ignore = "rv77a F3: a let pattern's rules run against Unknown (I5Z9Su)"]
fn rv77a_f3_let_patterns_are_judged_against_the_value() {
    let cases = [
        (
            format!(
                "{DECLS}enum Dir2 {{ up, down }}\nfn g(d: Dir2) -> u8 {{\n  let Mood.calm = d\n  return 0\n}}\n"
            ),
            "D-TYPE-MISMATCH :5 expected Dir2 in a let pattern, found Mood (Mood.calm)",
        ),
        (
            format!("{DECLS}fn g(m: Mood) -> u8 {{\n  let .nosuch = m\n  return 0\n}}\n"),
            "D-UNKNOWN-NAME :4 Mood.nosuch is not declared",
        ),
        (
            format!("{DECLS}fn g(a: Action) -> u8 {{\n  let .Heal = a\n  return 0\n}}\n"),
            "D-PATTERN-MISSING-PAYLOAD :4 pattern .Heal matches no value: Action.Heal carries a payload (target: u8)",
        ),
        (
            format!("{DECLS}fn g(a: Action) -> u8 {{\n  let (x, .Heal) = (1, a)\n  return x\n}}\n"),
            "D-PATTERN-MISSING-PAYLOAD :4 pattern .Heal matches no value: Action.Heal carries a payload (target: u8)",
        ),
    ];
    let mut wrong = Vec::new();
    for (src, want) in &cases {
        let ds = diags(src);
        if !ds.iter().any(|d| d == want) {
            wrong.push(format!("{src}want {want}\ngot {ds:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n\n"));
}
