//! Leaves iuAlQD, rCHcW0 and a4KK5Z: a field chain read through a name
//! unwrapped under its own name, in every position and however its base is
//! written (review rv67a F1, F2); a field read through a top-level optional
//! `var`; a `return` in a `finally` leaving only the `finally` (rulings ▸
//! Seventy-eighth round 4); an `Actor?` across a wait in the early-exit
//! remedy (rv67a F6); a call spread over lines (rv67a F10).

use super::rv66b_fixes::{both, both_say};

const HURT: &str = "proc hurt(b: Ball) {\n  b.hp -= 1\n}\n";

/// A kind with a plain reference field, and a callable taking any actor.
const F: &str = "actor F 8x8 {\n  u: Ball = Ball()\n}\nproc any(a: Actor) {\n  n = 1\n}\n";

/// D-OPTIONAL-UNCHECKED at `path` as both checkers word a field reached
/// through an unwrapped name, its remedy's binder `binder`.
fn at_path(path: &str, binder: &str) -> String {
    format!(
        "D-OPTIONAL-UNCHECKED {path} may be none here (its type is Ball?) | bind it to a local first, since anything may write a field between statements: if let {binder} = {path} {{ … }}"
    )
}

// ---- rv67a F1, F2: every position, every way of writing the base ----------

/// The ways a field chain ending in `mate` (a `Ball?`) through `f: F?` or
/// `b: Ball?`, each unwrapped by `if let`, can be written.
const PATHS: [&str; 7] = [
    "f.u.mate",
    "(f).u.mate",
    "((f)).u.mate",
    "(f.u).mate",
    "(b).mate",
    "((b)).mate",
    "((f).u).mate",
];

/// Each position a reference can stand where a plain one is expected, or
/// be read through: `X` is the chain.
const POSITIONS: [&str; 9] = [
    "n = X.hp",
    "n = abs(X.hp)",
    "var j: Ball = X",
    "k = X",
    "hurt(X)",
    "any(X)",
    "kill X",
    "hurt(if t { X } else { d })",
    "hurt(if t { d } else { (X) })",
];

#[test]
fn a_chain_through_an_unwrapped_name_is_unchecked_in_every_position() {
    for path in PATHS {
        for at in POSITIONS {
            let stmt = at.replace('X', path);
            let src = format!(
                "{HURT}{F}proc a(f: F?, b: Ball?, t: bool, d: Ball) {{\n  var k: Ball = d\n  if let f {{\n    if let b {{\n      {stmt}\n    }}\n  }}\n}}\n"
            );
            both(&src, &[&at_path(path, "t2")]);
        }
        let src = format!(
            "{HURT}{F}fn g(f: F?, b: Ball?, d: Ball) -> Ball {{\n  if let f {{\n    if let b {{\n      return {path}\n    }}\n  }}\n  return d\n}}\n"
        );
        both(&src, &[&at_path(path, "t")]);
    }
}

/// Not unwrapped, the chain is one report, at the name.
#[test]
fn a_chain_through_a_name_not_unwrapped_is_one_report_at_the_name() {
    let at_f = "D-OPTIONAL-UNCHECKED f may be none here (its type is F?) | unwrap it: if let f { … }, or guard let f else { … }";
    for stmt in ["n = f.u.mate.hp", "hurt(f.u.mate)", "kill (f).u.mate"] {
        both(
            &format!("{HURT}{F}proc a(f: F?) {{\n  {stmt}\n}}\n"),
            &[at_f],
        );
    }
}

/// A link that is itself optional draws its own report, and the chain past
/// it none (`(b.mate).mate` reads `mate` through `b.mate`, a member's base
/// worded with the parentheses written around it).
#[test]
fn a_chain_past_an_optional_link_is_one_report_at_that_link() {
    both(
        &format!("{HURT}proc a(b: Ball?) {{\n  if let b {{\n    hurt((b.mate).mate)\n  }}\n}}\n"),
        &[&at_path("(b.mate)", "t")],
    );
}

/// Through `self`, every link is typed, so the chain was judged before.
#[test]
fn a_chain_through_self_is_judged_as_a_field_path() {
    both(
        &format!(
            "{HURT}actor G 8x8 {{\n  u: Ball = Ball()\n  on tick {{\n    hurt(self.u.mate)\n    n = (self.u).mate.hp\n  }}\n}}\n"
        ),
        &[&at_path("self.u.mate", "t"), &at_path("(self.u).mate", "t")],
    );
}

// ---- rCHcW0: a field read through a top-level optional var ----------------

#[test]
fn a_field_read_through_a_top_level_optional_var_is_unchecked() {
    let hero = |binder: &str| {
        format!(
            "D-OPTIONAL-UNCHECKED hero may be none here (its type is Ball?) | bind it to a local first, since anything may write a field between statements: if let {binder} = hero {{ … }}"
        )
    };
    for stmt in [
        "let k = hero.hp",
        "n = hero.hp",
        "n = (hero).hp",
        "n = abs(hero.hp)",
        "n = hero.mate.hp",
    ] {
        both(
            &format!("var hero: Ball? = none\nproc a() {{\n  {stmt}\n}}\n"),
            &[&hero("t")],
        );
    }
    // Read through a local first, it is checked once there.
    both(
        "var hero: Ball? = none\nproc a() {\n  if let h = hero {\n    n = h.hp\n  }\n}\n",
        &[],
    );
}

// ---- a4KK5Z: a `return` in a `finally` leaves only the `finally` ----------

const GAME: &str = "game T { target: dmg, edition: 1 }\nactor K 8x8 {\n  hp: u8 = 4\n  loop { yield }\n}\npool ks: K[2]\nvar m: u8 = 0\n";

fn scene(before: &str, finally: &str) -> String {
    format!(
        "{GAME}scene S {{\n  let c = spawn K in ks\n{before}  race {{ yield }} with {{ wait 9 }} finally {{\n{finally}  }}\n  c.hp = 3\n  loop {{ yield }}\n}}\nstart S\n"
    )
}

/// What both checkers say of `c.hp = 3` after the race, `c` never
/// unwrapped.
const C_SPAWNED: &str = "D-OPTIONAL-UNCHECKED c may be none here (spawn in ks can fail) | unwrap it: if let c { … }, or guard let c else { … }, or use spawn … else { }, or chain it, skipped when none: c?.hp = 3";

#[test]
fn a_return_in_a_finally_does_not_leave_the_statement() {
    for finally in [
        // The leaf's repro.
        "    m = 1\n    return\n",
        "    if m == 0 {\n      return\n    }\n    m = 2\n",
        "    guard let c else { return }\n    c.hp = 1\n",
        // A race inside the `finally` whose branch returns: that race's
        // own end, then the `finally` alone, is left.
        "    race {\n      return\n    } with {\n      m = 2\n    }\n",
    ] {
        let src = scene("", finally);
        let (today, elab) = both_say_full(&src);
        assert_eq!(today, [C_SPAWNED], "today's checker\n{src}");
        assert_eq!(elab, [C_SPAWNED], "the elaborator\n{src}");
    }
}

/// What a `guard let` before the race unwrapped stays unwrapped after it,
/// whether the `finally` returns or not (`K` is never killed, so the
/// waits keep it).
#[test]
fn a_return_in_a_finally_keeps_what_was_unwrapped_before_the_statement() {
    for finally in ["    m = 1\n    return\n", "    m = 1\n"] {
        let src = scene("  guard let c else { return }\n", finally);
        let (today, elab) = both_say_full(&src);
        assert_eq!(today, Vec::<String>::new(), "today's checker\n{src}");
        assert_eq!(elab, Vec::<String>::new(), "the elaborator\n{src}");
    }
}

/// `both_say` for a whole program, with no `HEAD`.
fn both_say_full(src: &str) -> (Vec<String>, Vec<String>) {
    let p = ldh_syntax::check("t.ldh", src);
    assert!(p.errors().is_empty(), "{:?}\n{src}", p.errors());
    let today = ldh_check::check(std::slice::from_ref(&p))
        .diagnostics
        .iter()
        // D-CHECKER-GAP stays filtered: F's `u: Ball = Ball()` calls a kind, which no design part
        // makes a value (today's walk passes it; the elaborator refuses it, a form question 432
        // lists). These tests ask about the other codes.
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
    let elab = ldh_check::core_lang::debug::elaborated(&[p])
        .diags
        .iter()
        .map(|d| {
            let d = d.split(" fix: ").next().unwrap_or(d);
            match (d.find(" ["), d.find("] ")) {
                (Some(a), Some(b)) if a < b => format!("{}{}", &d[..a], &d[b + 1..]),
                _ => d.to_owned(),
            }
        })
        .collect();
    (today, elab)
}

// ---- rv67a F6: an `Actor?` across a wait, in the early-exit remedy --------

/// The early-exit remedy offers `guard let c` only where a wait between
/// the exit and the access cannot end the unwrapping; an `Actor` can be
/// any kind, so a wait ends it wherever some kind can be killed.
#[test]
fn an_actor_after_an_early_exit_and_a_wait_is_offered_no_guard_let() {
    let src = |kill: &str| {
        format!(
            "{F}task a(c: Actor?) {{\n  if c == none {{\n    return\n  }}\n  wait 1\n  any(c)\n}}\n{kill}"
        )
    };
    both(
        &src("proc z(x: Ball) {\n  kill x\n}\n"),
        &[
            "D-OPTIONAL-UNCHECKED c may be none here (its type is Actor?) | unwrap it: if let c { any(c) }",
        ],
    );
    // Nothing can be killed: the wait keeps it.
    both(
        &src(""),
        &[
            "D-OPTIONAL-UNCHECKED c may be none here (its type is Actor?) | unwrap it: guard let c else { return }, or if let c { any(c) }",
        ],
    );
}

// ---- rv67a F10: a call spread over lines ----------------------------------

#[test]
fn a_call_over_several_lines_gets_the_plain_remedy() {
    let plain = "D-OPTIONAL-UNCHECKED c may be none here (its type is Ball?) | unwrap it: if let c { … }, or guard let c else { … }";
    for call in [
        "hurt(\n    c\n  )",
        "hurt(c\n  )",
        "pair(d,\n    c)",
        "pair(\n    d, c)",
    ] {
        both(
            &format!(
                "{HURT}proc pair(x: Ball, y: Ball) {{\n  n = 1\n}}\nproc a(c: Ball?, d: Ball) {{\n  {call}\n}}\n"
            ),
            &[plain],
        );
    }
    // On one line, the remedy wraps the statement.
    let (today, _) = both_say(&format!(
        "{HURT}proc pair(x: Ball, y: Ball) {{\n  n = 1\n}}\nproc a(c: Ball?, d: Ball) {{\n  pair(d, c)\n}}\n"
    ));
    assert_eq!(
        today,
        [
            "D-OPTIONAL-UNCHECKED c may be none here (its type is Ball?) | unwrap it: if let c { pair(d, c) }"
        ]
    );
}

// ---- a kill of the root `Actor` kills every kind ---------------------------

/// Today's checker's codes and messages for `F`, `body` and a proc that
/// kills an `Actor`, remedies dropped.
fn with_actor_kill(body: &str) -> Vec<String> {
    let (today, _) = both_say(&format!("{F}{body}proc z(x: Actor) {{\n  kill x\n}}\n"));
    today
        .iter()
        .map(|d| d.split(" | ").next().unwrap_or(d).to_owned())
        .collect()
}

/// `kill x` with `x: Actor` can kill an actor of any kind, since every kind
/// conforms to the root `Actor` though none lists it (effects/refwait.rs ▸
/// killable read the `conforms` lists alone, so that kill made no kind
/// killable): a `Ball` held across a wait is D-REF-ACROSS-WAIT, and so is
/// an `Actor`; an `Actor?` unwrapped is ended by the wait (rv67a F6).
#[test]
fn a_kill_of_an_actor_makes_every_kind_killable() {
    let held = with_actor_kill("task b(d: Ball) {\n  wait 1\n  n = d.hp\n}\n");
    assert!(
        held.len() == 1 && held[0].starts_with("D-REF-ACROSS-WAIT"),
        "{held:?}"
    );
    let any = with_actor_kill("task b(d: Actor) {\n  wait 1\n  any(d)\n}\n");
    assert!(
        any.len() == 1 && any[0].starts_with("D-REF-ACROSS-WAIT"),
        "{any:?}"
    );
    let unwrapped =
        with_actor_kill("task a(c: Actor?) {\n  if let c {\n    wait 1\n    any(c)\n  }\n}\n");
    assert!(
        unwrapped.len() == 1
            && unwrapped[0]
                .starts_with("D-OPTIONAL-UNCHECKED c may be none here (checked before wait 1"),
        "{unwrapped:?}"
    );
}

/// With no kill at all, nothing is killable: each of those is clean.
#[test]
fn with_no_kill_an_actor_outlives_a_wait() {
    for body in [
        "task b(d: Ball) {\n  wait 1\n  n = d.hp\n}\n",
        "task b(d: Actor) {\n  wait 1\n  any(d)\n}\n",
        "task a(c: Actor?) {\n  if let c {\n    wait 1\n    any(c)\n  }\n}\n",
    ] {
        both(&format!("{F}{body}"), &[]);
    }
}
