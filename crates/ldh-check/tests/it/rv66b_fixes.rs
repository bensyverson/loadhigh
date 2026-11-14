//! Review rv66b's findings fixed (leaf `y2KD93`), beyond its probes
//! (rv66b.rs): what each fix must leave alone, and the forms it reaches
//! that the probes do not.

use ldh_check::core_lang::debug::elaborated;

const HEAD: &str =
    "actor Ball 8x8 {\n  hp: u8 = 1\n  mate: Ball? = none\n}\npool bs: Ball[4]\nvar n: u8 = 0\n";

fn parse(src: &str) -> ldh_syntax::Parse {
    let p = ldh_syntax::check("t.ldh", src);
    assert!(p.errors().is_empty(), "{:?}\n{src}", p.errors());
    p
}

/// What each checker says of `HEAD` and `body`, as `CODE message |
/// remedy`, today's checker's (in shadow mode, judge codes from the
/// elaborator) first, then the elaborator's own.
pub(super) fn both_say(body: &str) -> (Vec<String>, Vec<String>) {
    let s = format!("{HEAD}{body}");
    let parses = [parse(&s)];
    let today = ldh_check::check(&parses)
        .diagnostics
        .iter()
        // D-CHECKER-GAP stays filtered: opt67_fixes.rs's F (`u: Ball = Ball()`, a kind called,
        // which no design part makes a value) reaches these helpers, and the elaborator refuses
        // it (a form question 432 lists). These tests ask about the other codes.
        .filter(|d| d.code != ldh_diag::Code::CheckerGap)
        .map(|d| {
            format!(
                "{} {} | {}",
                d.code.name(),
                d.message,
                d.remedy.as_deref().unwrap_or("")
            )
        })
        .collect();
    let elab = elaborated(&[parse(&s)])
        .diags
        .iter()
        .map(|d| {
            // `CODE [span] message | remedy`, with any fix after.
            let d = d.split(" fix: ").next().unwrap_or(d);
            match (d.find(" ["), d.find("] ")) {
                (Some(a), Some(b)) if a < b => format!("{}{}", &d[..a], &d[b + 1..]),
                _ => d.to_owned(),
            }
        })
        .collect();
    (today, elab)
}

/// The desugarer's and resolver's diagnostics on `HEAD` and `body`, as
/// `CODE message`.
pub(super) fn earlier(body: &str) -> Vec<String> {
    elaborated(&[parse(&format!("{HEAD}{body}"))]).earlier
}

/// Both checkers say exactly `want` of `body`, in any order.
#[track_caller]
pub(super) fn both(body: &str, want: &[&str]) {
    let (mut today, mut elab) = both_say(body);
    let mut want: Vec<&str> = want.to_vec();
    want.sort_unstable();
    today.sort();
    elab.sort();
    assert_eq!(today, want, "today's checker\n{body}");
    assert_eq!(elab, want, "the elaborator\n{body}");
}

const UNCHECKED_B: &str = "D-OPTIONAL-UNCHECKED b may be none here (its type is Ball?) | unwrap it: if let b { … }, or guard let b else { … }";

// ---- F1: a field read through a name unwrapped under its own name ------

#[test]
fn f1_a_field_of_a_field_through_a_name_not_unwrapped_is_one_report_at_the_name() {
    both("proc a(b: Ball?) {\n  n = b.mate.hp\n}\n", &[UNCHECKED_B]);
    both("proc a(b: Ball?) {\n  kill b.mate\n}\n", &[UNCHECKED_B]);
    both(
        "proc a(b: Ball?) {\n  b.mate.hp = 3\n}\n",
        &[
            "D-OPTIONAL-UNCHECKED b may be none here (its type is Ball?) | chain it, skipped when none: b?.mate.hp = 3, or unwrap it: if let b { … }",
        ],
    );
}

#[test]
fn f1_the_unwrapped_forms_stay_clean() {
    both(
        "proc a(b: Ball?) {\n  if let b {\n    n = b.mate?.hp ?? 0\n  }\n}\n",
        &[],
    );
    both(
        "proc a(b: Ball?) {\n  if let b {\n    if let m = b.mate {\n      kill m\n      m.hp = 1\n    }\n  }\n}\n",
        &[],
    );
    both(
        "proc a(b: Ball?) {\n  guard let b else { return }\n  b.mate?.hp = 2\n}\n",
        &[],
    );
}

#[test]
fn f1_the_field_through_the_unwrapped_name_is_judged_as_any_field() {
    both(
        "proc a(b: Ball?) {\n  if let b {\n    n = b.mate.hp\n  }\n}\n",
        &[
            "D-OPTIONAL-UNCHECKED b.mate may be none here (its type is Ball?) | bind it to a local first, since anything may write a field between statements: if let t = b.mate { … }",
        ],
    );
}

/// After a wait that can kill a `Ball`, the unwrapped name may be none
/// again: today's flow walk reports the name, and the field through it is
/// no second report (the elaborator judges no wait: part 12 Revision 37).
#[test]
fn f1_after_a_wait_the_name_is_the_one_report() {
    let (today, _) = both_say(
        "task a(b: Ball?) {\n  if let b {\n    wait 1\n    n = b.mate.hp\n  }\n}\nproc z(x: Ball) {\n  kill x\n}\n",
    );
    assert_eq!(
        today,
        [
            "D-OPTIONAL-UNCHECKED b may be none here (checked before wait 1 (:9)) | check it again after the wait: if let b { … }, or guard let b else { … }"
        ]
    );
}

// ---- F2: an `if` of a reference and `none` is the optional --------------

#[test]
fn f2_an_optional_if_unwrapped_or_chained_is_clean() {
    both(
        "proc a(c: Ball, t: bool) {\n  let d = if t { c } else { none }\n  if let d {\n    n = d.hp\n  }\n}\n",
        &[],
    );
    both(
        "proc a(c: Ball, t: bool) {\n  let d = if t { none } else { c }\n  n = d?.hp ?? 0\n}\n",
        &[],
    );
}

/// A read through a call, as through any value no flow narrows, was
/// judged by the elaborator alone.
#[test]
fn f2_a_read_through_a_call_of_an_optional_is_unchecked_in_both() {
    both(
        "fn pick() -> Ball? {\n  return none\n}\nproc a() {\n  n = pick().hp\n}\n",
        &[
            "D-OPTIONAL-UNCHECKED pick() may be none here (its type is Ball?) | unwrap it: if let b = pick() { … }, or give a default: pick()?.hp ?? 0",
        ],
    );
}

// ---- F3, F4: killing `none` ----------------------------------------------

const KILL_NONE: &str = "D-TYPE-MISMATCH expected an actor in kill, found none (none) | kill an actor here; none is no actor";

#[test]
fn f3_killing_none_is_a_mismatch_in_both() {
    both("proc a() {\n  kill none\n}\n", &[KILL_NONE]);
    both("proc a() {\n  kill (none)\n}\n", &[KILL_NONE]);
    both(
        "proc a(c: Ball, t: bool) {\n  kill if t { c } else { none }\n}\n",
        &[KILL_NONE],
    );
    both("proc a(c: Ball?) {\n  kill c ?? none\n}\n", &[KILL_NONE]);
}

#[test]
fn f3_the_other_value_of_a_killed_if_is_still_judged() {
    both(
        "proc a(c: Ball?, t: bool) {\n  kill if t { c } else { none }\n}\n",
        &[
            "D-OPTIONAL-UNCHECKED c may be none here (its type is Ball?) | unwrap it: if let c { … }, or guard let c else { … }",
            KILL_NONE,
        ],
    );
}

// ---- F5: a `guard let` remedy only where following it compiles ----------

const GUARD_B: &str = "D-OPTIONAL-UNCHECKED b may be none here (its type is Ball?) | unwrap it: guard let b else { return }, or give a default: b?.hp ?? 0";
const IF_LET_B: &str = "D-OPTIONAL-UNCHECKED b may be none here (its type is Ball?) | unwrap it: if let b { … }, or give a default: b?.hp ?? 0";

#[test]
fn f5_a_wait_after_the_use_leaves_the_guard_remedy() {
    let (today, elab) = both_say(
        "task a(b: Ball?) {\n  if b == none { return }\n  n = b.hp\n  wait 1\n}\nproc z(x: Ball) {\n  kill x\n}\n",
    );
    assert_eq!(today, [GUARD_B]);
    assert_eq!(elab, [GUARD_B]);
}

#[test]
fn f5_a_wait_in_a_loop_around_the_use_drops_the_guard_remedy() {
    let (today, elab) = both_say(
        "task a(b: Ball?) {\n  if b == none { return }\n  loop {\n    n = b.hp\n    wait 1\n  }\n}\nproc z(x: Ball) {\n  kill x\n}\n",
    );
    assert_eq!(today, [IF_LET_B]);
    assert_eq!(elab, [IF_LET_B]);
}

/// A kind no `kill` names stays unwrapped across a wait (question 282),
/// so the guard holds there.
#[test]
fn f5_a_wait_that_kills_nothing_of_the_kind_leaves_the_guard_remedy() {
    let (today, elab) =
        both_say("task a(b: Ball?) {\n  if b == none { return }\n  wait 1\n  n = b.hp\n}\n");
    assert_eq!(today, [GUARD_B]);
    assert_eq!(elab, [GUARD_B]);
}

/// The guard's name is a `let` to the end of its block (rulings ▸
/// Seventy-eighth round 1), so an assignment anywhere after the exit
/// drops the remedy, after the use too.
#[test]
fn f5_an_assignment_after_the_use_drops_the_guard_remedy() {
    both(
        "proc a(b: Ball?, c: Ball?) {\n  var d: Ball? = b\n  if d == none {\n    return\n  }\n  n = d.hp\n  d = c\n}\n",
        &[
            "D-OPTIONAL-UNCHECKED d may be none here (its type is Ball?) | unwrap it: if let d { … }, or give a default: d?.hp ?? 0",
        ],
    );
}

#[test]
fn f5_a_script_without_a_block_keeps_the_guard_remedy() {
    both(
        "scene Two {\n  let b = spawn Ball()\n  if b == none { goto Two }\n  b.hp = 2\n  yield\n}\n",
        &[
            "D-OPTIONAL-UNCHECKED b may be none here (spawn in bs can fail) | unwrap it: guard let b else { goto Two }, or use spawn … else { }, or chain it, skipped when none: b?.hp = 2",
        ],
    );
}
