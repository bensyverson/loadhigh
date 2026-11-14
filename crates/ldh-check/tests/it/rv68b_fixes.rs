//! Review rv68b's findings fixed (leaf `k7k8QP`), beyond its probes
//! (rv68b_probes.rs): which kills in a callee taking `pool Actor` stay
//! attributed to the pools passed and which kill every kind (F1); a chain
//! through a subscript after an unwrapped name, in every position (F2);
//! and a long plain field chain checked in linear time.

use std::time::{Duration, Instant};

use super::rv66b_fixes::{both, both_say};

// ---- F1: only a kill of the pool's own member is the pool's ------------

const HERO: &str = "actor Hero 8x8 {\n  hp: u8 = 1\n}\nvar top: Actor? = none\n";

/// Today's checker's codes and messages for a callee `zap` with `body`,
/// passed `bs` (a pool of `Ball`), and a task holding a `Hero` across a
/// wait after it.
fn hero_after(body: &str) -> Vec<String> {
    let src = format!(
        "{HERO}proc zap(xs: pool Actor, ys: pool Ball, a: Actor, arr: Actor[2], i: u8) {{\n{body}\n}}\ntask t(h: Hero, a: Actor, arr: Actor[2]) {{\n  zap(bs, bs, a, arr, 0)\n  wait 1\n  n = h.hp\n}}\n"
    );
    let (today, _) = both_say(&src);
    today
}

fn hero_held(today: &[String]) -> bool {
    today
        .iter()
        .any(|d| d.starts_with("D-REF-ACROSS-WAIT h: Hero"))
}

/// A kill of a member of the `pool Actor` parameter (a `for` binder over
/// it, its `first` or a subscript, unwrapped or not, or a `let` of one)
/// kills only in the pools passed: `bs` holds `Ball`s, so the `Hero` is
/// never killed.
#[test]
fn a_kill_of_a_member_of_a_pool_of_actor_kills_only_the_pools_passed() {
    for body in [
        "  for b in xs {\n    kill b\n  }",
        "  for (j, b) in xs {\n    kill b\n  }",
        "  for b in (xs) {\n    kill (b)\n  }",
        "  if let m = xs.first {\n    kill m\n  }",
        "  if let m = xs[i] {\n    kill m\n  }",
        "  let m = xs[i] else { return }\n  kill m",
        "  for b in xs {\n    let c = b\n    kill c\n  }",
        "  kill xs.first",
        "  kill xs[i]",
    ] {
        let today = hero_after(body);
        assert!(!hero_held(&today), "{body}\n{today:#?}");
    }
}

/// A kill of any other `Actor` can kill a `Hero`: a parameter, a `var`
/// (whatever it was first given), an element of a plain array, a value
/// from a top-level `var`, a local bound to another parameter, a member
/// of a pool of another kind seen as an `Actor`, and a name that is a
/// member only where another binding of it does not stand.
#[test]
fn a_kill_of_any_other_actor_in_a_pool_of_actor_callee_kills_every_kind() {
    for body in [
        "  kill a",
        "  var m: Actor? = xs.first\n  if let m {\n    kill m\n  }",
        "  for b in arr {\n    kill b\n  }",
        "  if let m = top {\n    kill m\n  }",
        "  for b in xs {\n    let c = a\n    kill c\n  }",
        "  for b in ys {\n    let c: Actor = b\n    kill c\n  }",
        "  for b in xs {\n    n = 1\n  }\n  let b = a\n  kill b",
    ] {
        let today = hero_after(body);
        assert!(hero_held(&today), "{body}\n{today:#?}");
    }
}

/// A `Hero?` unwrapped is ended by a wait after a call whose callee kills
/// another `Actor` (today's checker only: the elaborator judges no wait,
/// 12 Revision 37); a callee that kills only the pool's members leaves it
/// unwrapped across the wait.
#[test]
fn an_unwrapped_optional_across_such_a_kill_is_unchecked() {
    let task = "task t(h: Hero?, a: Actor) {\n  if let h {\n    zap(bs, a)\n    wait 1\n    n = h.hp\n  }\n}\n";
    let other = format!("{HERO}proc zap(xs: pool Actor, a: Actor) {{\n  kill a\n}}\n{task}");
    let (today, _) = both_say(&other);
    assert!(
        today.len() == 1
            && today[0]
                .starts_with("D-OPTIONAL-UNCHECKED h may be none here (checked before wait 1"),
        "{today:#?}"
    );
    let member = format!(
        "{HERO}proc zap(xs: pool Actor, a: Actor) {{\n  for b in xs {{\n    kill b\n  }}\n}}\n{task}"
    );
    both(&member, &[]);
}

// ---- F2: a chain through a subscript after an unwrapped name -----------

const HURT: &str = "proc hurt(b: Ball) {\n  b.hp -= 1\n}\nproc any(a: Actor) {\n  n = 1\n}\n";

/// Kinds with arrays of plain references, at the chain's first link and
/// past a plain field and a subscript.
const F: &str = "actor W 8x8 {\n  us: Ball[2]\n}\nactor F 8x8 {\n  us: Ball[2]\n  ws: W[2]\n  w: W = W()\n  ms: Ball?[2]\n}\n";

fn at_path(path: &str, binder: &str) -> String {
    format!(
        "D-OPTIONAL-UNCHECKED {path} may be none here (its type is Ball?) | bind it to a local first, since anything may write a field between statements: if let {binder} = {path} {{ … }}"
    )
}

/// The ways a chain through `f: F?` unwrapped, with a subscript among its
/// links, can end in `mate` (a `Ball?`).
const PATHS: [&str; 7] = [
    "f.us[0].mate",
    "f.us[i].mate",
    "(f).us[0].mate",
    "(f.us[0]).mate",
    "(f.us)[0].mate",
    "f.ws[1].us[0].mate",
    "f.w.us[0].mate",
];

const POSITIONS: [&str; 10] = [
    "n = X.hp",
    "n = abs(X.hp)",
    "X.hp = 1",
    "var j: Ball = X",
    "k = X",
    "hurt(X)",
    "any(X)",
    "kill X",
    "hurt(if t { X } else { d })",
    "hurt(if t { d } else { (X) })",
];

#[test]
fn a_chain_through_a_subscript_after_an_unwrapped_name_is_unchecked_in_every_position() {
    for path in PATHS {
        // A statement cannot open with a parenthesis.
        let at_start = |at: &str| at.starts_with('X') && path.starts_with('(');
        for at in POSITIONS.into_iter().filter(|at| !at_start(at)) {
            let stmt = at.replace('X', path);
            let src = format!(
                "{HURT}{F}proc a(f: F?, t: bool, d: Ball, i: u8) {{\n  var k: Ball = d\n  if let f {{\n    {stmt}\n  }}\n}}\n"
            );
            both(&src, &[&at_path(path, "t2")]);
        }
        let src = format!(
            "{HURT}{F}fn g(f: F?, d: Ball, i: u8) -> Ball {{\n  if let f {{\n    return {path}\n  }}\n  return d\n}}\n"
        );
        both(&src, &[&at_path(path, "t")]);
    }
}

/// Not unwrapped, the chain is one report, at the name.
#[test]
fn a_chain_through_a_subscript_and_a_name_not_unwrapped_is_one_report_at_the_name() {
    let at_f = "D-OPTIONAL-UNCHECKED f may be none here (its type is F?) | unwrap it: if let f { … }, or guard let f else { … }";
    for stmt in [
        "n = f.us[0].mate.hp",
        "hurt(f.us[0].mate)",
        "kill (f).us[0].mate",
    ] {
        both(
            &format!("{HURT}{F}proc a(f: F?) {{\n  {stmt}\n}}\n"),
            &[at_f],
        );
    }
}

/// An element that is itself optional (`f.ms[0]`, a `Ball?`) is the
/// access, read, passed or killed, and the chain past it adds none, as
/// both checkers word a subscript.
#[test]
fn a_chain_through_an_optional_element_is_judged_at_the_element() {
    for stmt in [
        "n = f.ms[0].hp",
        "hurt(f.ms[0])",
        "kill f.ms[0]",
        "n = f.ms[0].mate.hp",
    ] {
        let src = format!("{HURT}{F}proc a(f: F?) {{\n  if let f {{\n    {stmt}\n  }}\n}}\n");
        let (today, elab) = both_say(&src);
        assert_eq!(elab.len(), 1, "the elaborator\n{src}\n{elab:#?}");
        assert!(
            elab[0].starts_with("D-OPTIONAL-UNCHECKED f.ms[0] may be none"),
            "{elab:#?}"
        );
        assert_eq!(today, elab, "today's checker\n{src}");
    }
}

/// A field written through an optional element is judged at the element,
/// as a read is, wherever the place starts: an unwrapped name, a plain
/// parameter, an owner's bare field, a local array (optional_place.rs ▸
/// through_fields stopped at a subscript, so each write went unjudged).
#[test]
fn a_write_through_an_optional_element_is_judged_at_the_element() {
    let set = |path: &str| {
        format!(
            "D-OPTIONAL-UNCHECKED {path} may be none here (its type is Ball?) | chain it, skipped when none: {path}?.hp = 1, or unwrap it: if let b = {path} {{ … }}"
        )
    };
    for (body, path) in [
        (
            "proc a(f: F?) {\n  if let f {\n    f.ms[0].hp = 1\n  }\n}\n",
            "f.ms[0]",
        ),
        ("proc a(g: F) {\n  g.ms[1].hp = 1\n}\n", "g.ms[1]"),
        (
            "proc a(g: F, i: u8) {\n  g.w.ms[i].hp = 1\n}\n",
            "g.w.ms[i]",
        ),
        (
            "actor G 8x8 {\n  ms: Ball?[2]\n  on tick {\n    ms[0].hp = 1\n  }\n}\n",
            "ms[0]",
        ),
        (
            "proc a(g: F, i: u8) {\n  var arr: Ball?[2] = g.ms\n  arr[i].hp = 1\n}\n",
            "arr[i]",
        ),
    ] {
        let f = F.replace(
            "  us: Ball[2]\n}\nactor F",
            "  us: Ball[2]\n  ms: Ball?[2]\n}\nactor F",
        );
        both(&format!("{HURT}{f}{body}"), &[&set(path)]);
    }
    let unwrapped =
        format!("{HURT}{F}proc a(f: F?) {{\n  if let f {{\n    f.ms[0].mate.hp = 1\n  }}\n}}\n");
    both(
        &unwrapped,
        &[
            "D-OPTIONAL-UNCHECKED f.ms[0] may be none here (its type is Ball?) | chain it, skipped when none: f.ms[0]?.mate.hp = 1, or unwrap it: if let b = f.ms[0] { … }",
        ],
    );
}

/// A subscript of a plain element through an unwrapped name reads no
/// optional: each of these is clean in both checkers.
#[test]
fn a_plain_element_through_an_unwrapped_name_is_clean() {
    for stmt in ["n = f.us[0].hp", "hurt(f.us[1])", "kill f.ws[0].us[1]"] {
        both(
            &format!("{HURT}{F}proc a(f: F?) {{\n  if let f {{\n    {stmt}\n  }}\n}}\n"),
            &[],
        );
    }
}

// ---- Low: a long plain field chain is checked in linear time ------------

/// A plain field chain `b.u.u.…` of `links` links.
fn chain(links: usize) -> String {
    let mut s =
        String::from("actor U 8x8 {\n  hp: u8 = 1\n  u: U = U()\n}\nproc p(b: U) {\n  n = b");
    for _ in 0..links {
        s.push_str(".u");
    }
    s.push_str(".hp\n}\nvar n: u8 = 0\n");
    s
}

fn time(src: &str) -> Duration {
    let parses = [ldh_syntax::check("t.ldh", src)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    (0..3)
        .map(|_| {
            let t = Instant::now();
            let _ = ldh_check::check(&parses);
            t.elapsed()
        })
        .min()
        .expect("three runs")
}

/// optional_judge.rs ▸ unwrapped_chain walked a chain's whole base at each
/// link (review rv68b, Low), and so did optional_chain.rs ▸ chain_member
/// and optional_judge.rs ▸ of_field_expr, asking whether the base stands
/// in a `?.` chain: O(k²) in the chain's length. A chain eight times as
/// long must take within twice linear growth, far below the 64x a
/// quadratic pass would take (22x before the fix at these lengths).
#[test]
#[ignore = "pre-release: a timing bound, which needs a quiet core"]
fn prerelease_a_long_field_chain_is_linear() {
    let (a, b) = (time(&chain(125)), time(&chain(1000)));
    let a = a.max(Duration::from_millis(1));
    eprintln!("small {a:?} large {b:?}");
    assert!(
        b.as_secs_f64() <= a.as_secs_f64() * 16.0,
        "{a:?} then {b:?}"
    );
}
