//! Review rv67a's probes of commit c673dd0e (rulings ▸ Seventy-eighth
//! round 1 and 2; review rv66b's fixes): each fails today and is the
//! fix's red test. `HEAD` (rv66b_fixes.rs) declares `actor Ball { hp: u8,
//! mate: Ball? }`, `pool bs: Ball[4]` and `var n: u8`.

use super::rv66b_fixes::{both, both_say};

const HURT: &str = "proc hurt(b: Ball) {\n  b.hp -= 1\n}\n";

/// A kind with a plain reference field and a protocol-typed optional one.
const F: &str = "actor F 8x8 {\n  u: Ball = Ball()\n  tgt: Actor? = none\n}\nproc any(a: Actor) {\n  n = 1\n}\n";

fn with(head: &str, body: &str) -> String {
    format!("{HURT}{head}{body}")
}

const F_U_MATE: &str = "D-OPTIONAL-UNCHECKED f.u.mate may be none here (its type is Ball?) | bind it to a local first, since anything may write a field between statements: if let t = f.u.mate { … }";

/// F1: a field past a plain field through a name unwrapped under its own
/// name (`f.u.mate` inside `if let f`) is read, passed, stored, killed and
/// returned unchecked in today's checker; the elaborator refuses each, and
/// today's checker refuses the place form (`f.u.mate.hp = 1`). rv66b F1's
/// fix reached one field past the name only.
#[test]
fn rv67a_f1_field_past_a_plain_field_through_a_same_name_unwrap() {
    for stmt in [
        "n = f.u.mate.hp",
        "hurt(f.u.mate)",
        "var k: Ball = f.u.mate",
        "kill f.u.mate",
    ] {
        both(
            &with(
                F,
                &format!("proc a(f: F?) {{\n  if let f {{\n    {stmt}\n  }}\n}}\n"),
            ),
            &[F_U_MATE],
        );
    }
    both(
        &with(
            F,
            "fn g(f: F?, d: Ball) -> Ball {\n  if let f {\n    return f.u.mate\n  }\n  return d\n}\n",
        ),
        &[F_U_MATE],
    );
}

/// F2: `(b).mate` passed or stored where a plain reference is expected,
/// inside `if let b`: today's checker accepts it (optional_escapes.rs ▸
/// unwrapped_field_passed takes only a bare name as the base); `b.mate`
/// and the read `(b).mate.hp` are refused.
#[test]
fn rv67a_f2_parenthesized_base_through_a_same_name_unwrap() {
    let want = "D-OPTIONAL-UNCHECKED (b).mate may be none here (its type is Ball?) | bind it to a local first, since anything may write a field between statements: if let t = (b).mate { … }";
    both(
        &with(
            "",
            "proc a(b: Ball?) {\n  if let b {\n    hurt((b).mate)\n  }\n}\n",
        ),
        &[want],
    );
    both(
        &with(
            "",
            "proc a(b: Ball?) {\n  if let b {\n    var k: Ball = (b).mate\n  }\n}\n",
        ),
        &[want],
    );
}

/// F3: an `if` whose one value is `none`, passed where a plain reference
/// is expected: today's checker accepts it (optional_escapes.rs judges
/// each value, and `none` types Unknown there, so no value reports; then
/// mismatch() reads `Ball?` into `Ball` as no mismatch). The elaborator
/// refuses it. `n = (if t { c } else { none }).hp` is refused by both.
#[test]
#[ignore = "rv67a F3: hurt(if t { c } else { none }) is accepted by today's checker"]
fn rv67a_f3_if_of_a_reference_and_none_passed() {
    let want = "D-TYPE-MISMATCH expected Ball in argument b of hurt, found none (none) | write a value of Ball, or change the declaration";
    both(
        &with(
            "",
            "proc a(c: Ball, t: bool) {\n  hurt(if t { c } else { none })\n}\n",
        ),
        &[want],
    );
    // Stored, it is refused by both (write.rs judges `none` itself).
    both(
        &with(
            "",
            "proc a(c: Ball, t: bool) {\n  var k: Ball = if t { none } else { c }\n}\n",
        ),
        &[
            "D-TYPE-MISMATCH expected Ball in local k, found none (none) | write a value of Ball, or change the declaration",
        ],
    );
    let (today, elab) = both_say(&with(
        "",
        "fn f(c: Ball, t: bool) -> Ball {\n  return if t { c } else { none }\n}\n",
    ));
    assert_eq!(today, elab);
}

/// F4: an optional lent to a plain `inout` reference, and a plain one lent
/// to an optional `inout`: today's checker accepts both (literal_widen.rs
/// ▸ inout_mismatch asks mismatch(), which reads `Ball?` and `Ball` as no
/// mismatch either way); the elaborator refuses both. The second lets the
/// callee store `none` in a `Ball`, read after.
#[test]
#[ignore = "rv67a F4: &q of Ball? to inout Ball, and &k of Ball to inout Ball?, are accepted by today's checker"]
fn rv67a_f4_optional_and_plain_lent_across_inout() {
    both(
        &with(
            "",
            "proc bump(inout b: Ball) {\n  b.hp = 1\n}\nproc a(c: Ball?) {\n  var q: Ball? = c\n  bump(&q)\n}\n",
        ),
        &[
            "D-TYPE-MISMATCH expected Ball in argument b of bump, found Ball? (&q) | pass a place of type Ball: inout writes through it, so its type must be exactly the parameter's",
        ],
    );
    both(
        &with(
            "",
            "proc clear(inout b: Ball?) {\n  b = none\n}\nproc a(d: Ball) {\n  var k: Ball = d\n  clear(&k)\n  n = k.hp\n}\n",
        ),
        &[
            "D-TYPE-MISMATCH expected Ball? in argument b of clear, found Ball (&k) | pass a place of type Ball?: inout writes through it, so its type must be exactly the parameter's",
        ],
    );
}

/// F5: an optional field of another kind through a same-name unwrap
/// (`f.tgt`, an `Actor?`, where a `Ball` is expected): today's checker
/// types `f.tgt` Unknown inside `if let f` and accepts it; the elaborator
/// refuses it.
#[test]
#[ignore = "rv67a F5: hurt(f.tgt) (Actor? into Ball) inside `if let f` is accepted by today's checker"]
fn rv67a_f5_field_of_another_kind_through_a_same_name_unwrap() {
    // The root: a field read through the unwrapped name types Unknown in
    // today's checker (project/gotchas.md, 2026-11-11), so no mismatch.
    both(
        &with(
            "",
            "proc a(b: Ball?) {\n  if let b {\n    hurt(b.hp)\n  }\n}\n",
        ),
        &[
            "D-TYPE-MISMATCH expected Ball in argument b of hurt, found u8 (b.hp) | write a value of Ball, or change the declaration",
        ],
    );
    both(
        &with(
            F,
            "proc a(f: F?) {\n  if let f {\n    hurt(f.tgt)\n  }\n}\n",
        ),
        &[
            "D-TYPE-MISMATCH expected Ball in argument b of hurt, found Actor? (f.tgt) | write a value of Ball, or change the declaration",
        ],
    );
}

/// F6: an `Actor?` unwrapped stays unwrapped across a wait in both
/// checkers, though `Ball` (which conforms to `Actor`) can be killed:
/// outlives_waits asks whether any kind lists the protocol in its
/// `conforms`, and no kind lists the root `Actor` (optional_waits.rs ▸
/// outlives_waits; the commit copies the rule into elab/unchecked.rs ▸
/// outlives_waits). The same program with `c: Ball?` is refused.
#[test]
fn rv67a_f6_actor_unwrapped_across_a_wait() {
    let (today, _) = both_say(&with(
        F,
        "task a(c: Actor?) {\n  if let c {\n    wait 1\n    any(c)\n  }\n}\nproc z(x: Ball) {\n  kill x\n}\n",
    ));
    assert!(
        today.iter().any(
            |d| d.starts_with("D-OPTIONAL-UNCHECKED c may be none here (checked before wait 1")
        ),
        "{today:?}"
    );
}

/// F7: assigning a name unwrapped (D-LET-REASSIGNED) gets a second report
/// from the elaborator alone, its value judged against the binder's plain
/// type: `q = none` is also D-TYPE-MISMATCH (judge-owned, so shadow mode
/// reports it and the default build does not), `q = spawn Ball()` also
/// D-OPTIONAL-UNCHECKED.
#[test]
fn rv67a_f7_one_report_for_an_unwrapped_let_assigned() {
    let if_let = "D-LET-REASSIGNED q is a let constant; this assigns it | assign q outside the block, or bind a new name: if let t = q { … }";
    both(
        "proc a(c: Ball?) {\n  var q: Ball? = c\n  if let q {\n    q = none\n  }\n}\n",
        &[if_let],
    );
    both(
        "proc a(c: Ball?) {\n  var q: Ball? = c\n  if let q {\n    q = spawn Ball()\n  }\n}\n",
        &[if_let],
    );
    both(
        "proc a(c: Ball?) {\n  var q: Ball? = c\n  guard let q else { return }\n  q = none\n}\n",
        &[
            "D-LET-REASSIGNED q is a let constant; this assigns it | assign q before the guard, or bind a new name: guard let t = q else { … }",
        ],
    );
}

/// F8: a value typed from a name unwrapped is `Ball?` in today's checker
/// (which types the unwrapped name as the optional still) and `Ball` in the
/// elaborator. (a) New with this commit: `var k = c` inside `if let c`,
/// then `k = d` and `hurt(k)`, a correct program, is refused by today's
/// checker (the assignment ends `k`'s copied narrowing, and `k` is a named
/// `Ball?` passed where a `Ball` is expected), accepted by the elaborator.
/// (b) An `emit` of the unwrapped name types the payload `Ball?`, so the
/// handler's `b.hp = 1` is refused by today's checker alone. (c) `k = none`
/// after `var k = c` is accepted by today's checker and refused by the
/// elaborator (D-TYPE-MISMATCH is judge-owned, so the default build and
/// shadow mode differ); following the `guard let` remedy of an early exit
/// leads here.
#[test]
#[ignore = "rv67a F8: a local or payload typed from an unwrapped name is Ball? in today's checker, Ball in the elaborator"]
fn rv67a_f8_values_typed_from_an_unwrapped_name() {
    both(
        &with(
            "",
            "proc a(c: Ball?, d: Ball) {\n  if let c {\n    var k = c\n    k = d\n    hurt(k)\n  }\n}\n",
        ),
        &[],
    );
    both(
        "scene S {\n  on ping(b) {\n    b.hp = 1\n  }\n  loop { yield }\n}\nproc a(c: Ball?) {\n  if let c {\n    emit ping(c)\n  }\n}\n",
        &[],
    );
    let (today, elab) = both_say(&with(
        "",
        "proc a(c: Ball?) {\n  guard let c else { return }\n  hurt(c)\n  var k = c\n  k = none\n}\n",
    ));
    assert_eq!(today, elab);
}

/// F9 (low): the checkers word one site two ways: a pool's `first`
/// passed (today's checker words it as a field, the elaborator as a
/// subscript, as `kill bs.first` is worded in both), and a parenthesized
/// field passed (today's checker drops the parentheses, the elaborator
/// keeps them).
#[test]
fn rv67a_f9_one_wording_per_passed_site() {
    let (today, elab) = both_say(&with("", "proc a() {\n  hurt(bs.first)\n}\n"));
    assert_eq!(today, elab);
    let (today, elab) = both_say(&with(
        "",
        "proc a(b: Ball?) {\n  if let b {\n    hurt((b.mate))\n  }\n}\n",
    ));
    assert_eq!(today, elab);
}

/// F10 (low): a call written over several lines gets the remedy `if let c
/// { c }` (optional_judge.rs ▸ passed_line takes the access's own line as
/// the statement), which, followed, does not compile.
#[test]
fn rv67a_f10_multi_line_call_remedy() {
    both(
        &with("", "proc a(c: Ball?) {\n  hurt(\n    c\n  )\n}\n"),
        &[
            "D-OPTIONAL-UNCHECKED c may be none here (its type is Ball?) | unwrap it: if let c { … }, or guard let c else { … }",
        ],
    );
}

/// F11 (low): an owner field unwrapped under its own name (D-UNWRAP-NOT-
/// LOCAL in today's checker) and then passed: the elaborator reports
/// D-OPTIONAL-UNCHECKED at the pass and today's checker does not (it
/// narrows the field by the refused clause), nor does the elaborator
/// report D-UNWRAP-NOT-LOCAL; both refuse the program.
///
/// The fix (leaf iuAlQD) makes the elaborator read the refused clause as
/// today's checker does, so the program draws one report in both, the
/// clause's D-UNWRAP-NOT-LOCAL. That code is the resolver's in the core
/// pipeline (resolve/stmt.rs ▸ unwrap), so it is among the elaborated
/// program's `earlier` diagnostics, not its own: this probe first compared
/// today's list with the elaborator's own alone, which no fix could make
/// equal, since today's checker's list always holds the D-UNWRAP-NOT-LOCAL.
#[test]
fn rv67a_f11_field_unwrapped_by_name_then_passed() {
    let field =
        "D-UNWRAP-NOT-LOCAL let t unwraps a field, which anything may write between statements";
    let var = "D-UNWRAP-NOT-LOCAL let t unwraps a top-level var, which anything may write between statements";
    for (body, want) in [
        (
            "actor H 8x8 {\n  t: Ball? = none\n  on tick {\n    if let t {\n      hurt(t)\n    }\n  }\n}\n",
            field,
        ),
        (
            "actor H 8x8 {\n  t: Ball? = none\n  on tick {\n    if let t {\n      hurt(self.t)\n      n = t.hp\n      kill t\n    }\n  }\n}\n",
            field,
        ),
        (
            "var t: Ball? = none\nproc a() {\n  if let t {\n    hurt(t)\n    n = t.hp\n  }\n}\n",
            var,
        ),
        (
            "var t: Ball? = none\nproc a() {\n  guard let t else { return }\n  hurt(t)\n}\n",
            var,
        ),
    ] {
        let src = with("", body);
        let (today, elab) = both_say(&src);
        let today: Vec<&str> = today
            .iter()
            .map(|d| d.split(" | ").next().unwrap_or(d))
            .collect();
        assert_eq!(today, [want], "today's checker\n{src}");
        assert_eq!(elab, Vec::<String>::new(), "the elaborator\n{src}");
        let earlier = super::rv66b_fixes::earlier(&src);
        assert_eq!(earlier, [want], "the resolver\n{src}");
    }
}
